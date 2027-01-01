use super::*;
use crate::optional;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Document {
    Manuscript,
    Outline,
}

impl Document {
    fn name(self) -> &'static str {
        match self {
            Self::Manuscript => "Manuscript.json",
            Self::Outline => "Outline.json",
        }
    }
    // Reserved streams keep structural checkpoints separate from UUIDv4 draft IDs.
    fn stream(self) -> Uuid {
        match self {
            Self::Manuscript => Uuid::nil(),
            Self::Outline => Uuid::max(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StructureReview {
    document: Document,
    disk: Option<String>,
    heads: Vec<Uuid>,
    pending: Vec<Uuid>,
    choices: [Value; 2],
    pub waiting: bool,
}

impl StructureReview {
    pub(crate) fn blocks_manifest(&self) -> bool {
        self.document == Document::Manuscript
    }

    pub fn filename(&self) -> &'static str {
        self.document.name()
    }
    pub fn description(&self, project: &Project, other: bool) -> String {
        let value = &self.choices[usize::from(other)];
        if self.document == Document::Outline {
            let mut entries = Vec::new();
            if let Some(premise) = value["premise"].as_str() {
                entries.push(format!("Premise\n{premise}"));
            }
            for chapter in project.chapters() {
                let first = &chapter[0];
                let key = crate::OutlineTarget::Chapter.key(first);
                if let Some(text) = value[&key].as_str() {
                    entries.push(format!("{}\n{text}", first.chapter));
                }
                for d in chapter {
                    let key = crate::OutlineTarget::Sheet.key(d);
                    if let Some(text) = value[&key].as_str() {
                        entries.push(format!("{} · {}\n{text}", d.chapter, d.title));
                    }
                }
            }
            return entries.join("\n\n");
        }
        let mut lines = vec![value["title"].as_str().unwrap_or_default().to_owned()];
        let goal = |node: &Value| {
            let g = &node["writingGoal"];
            if g.is_null() {
                return String::new();
            }
            let goal = crate::Goal(Some(g.clone()));
            let mut label = goal
                .words()
                .map(|n| format!(" · {n} words"))
                .unwrap_or_else(|| format!(" · {g}"));
            if let Some(date) = goal.deadline() {
                label.push_str(&format!(" · Due {date}"));
            }
            label
        };
        lines[0].push_str(&goal(value));
        for (i, c) in value["chapters"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            lines.push(format!(
                "\n{}. {}",
                i + 1,
                c["title"].as_str().unwrap_or_default()
            ));
            for sheet in c["sheets"].as_array().into_iter().flatten() {
                let title = sheet["title"].as_str().unwrap_or_default();
                let status = sheet["status"]
                    .as_str()
                    .map(|s| format!(" · {s}"))
                    .unwrap_or_default();
                lines.push(format!("    • {title}{status}{}", goal(sheet)));
                if sheet["publishHeading"] == true {
                    lines.push("      Publish heading".into());
                }
                if let Some(note) = sheet["shotNotes"].as_str() {
                    lines.push(format!("      Shot notes · {note}"));
                }
                for image in sheet["visuals"].as_array().into_iter().flatten() {
                    lines.push(format!(
                        "      Image · {}",
                        image["name"].as_str().unwrap_or_default()
                    ));
                }
            }
        }
        for source in value["sources"].as_array().into_iter().flatten() {
            let fields = ["author", "title", "locator", "url", "excerpt"]
                .into_iter()
                .filter_map(|key| source[key].as_str())
                .filter(|v| !v.is_empty())
                .collect::<Vec<_>>();
            lines.push(format!("\nSource · {}", fields.join(" · ")));
            for usage in source["uses"].as_array().into_iter().flatten() {
                let chapter = value["chapters"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .find(|c| c["id"] == usage["chapter"])
                    .and_then(|c| c["title"].as_str())
                    .unwrap_or("Chapter");
                lines.push(format!(
                    "    {chapter} · {}",
                    usage["takeaway"].as_str().unwrap_or_default()
                ));
            }
        }
        lines.join("\n")
    }
}

fn changed() -> io::Error {
    invalid("Project structure changed. Review the latest versions before saving.")
}

impl History {
    fn versions_for(&self, doc: Document, disk: &Value) -> io::Result<Vec<Revision>> {
        let key = doc.stream();
        self.import(key)?;
        let mut records = self.records(key)?;
        // A sync provider may keep the displaced version beside the original.
        let stem = doc.name().trim_end_matches(".json");
        for entry in fs::read_dir(self.shared.parent().unwrap())? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.starts_with(stem)
                || name == doc.name()
                || !name.ends_with(".json")
                || !entry.file_type()?.is_file()
            {
                continue;
            }
            let suffix = &name[stem.len()..];
            if !suffix.starts_with([' ', '-', '_', '(']) {
                continue;
            }
            let Ok(copy) = serde_json::from_slice::<Value>(&fs::read(entry.path())?) else {
                continue;
            };
            if doc == Document::Manuscript {
                if copy["id"] != disk["id"]
                    || copy["version"] != disk["version"]
                    || copy["projectKind"] != disk["projectKind"]
                    || serde_json::from_value::<crate::Manifest>(copy.clone()).is_err()
                {
                    continue;
                }
            } else if !copy.as_object().is_some_and(|obj| {
                obj.iter().all(|(k, v)| {
                    v.is_string()
                        && (k == "premise" || k.starts_with("chapter-") || k.starts_with("sheet-"))
                })
            }) {
                continue;
            }
            let text = copy.to_string();
            let digest = hash(&text);
            if !records.iter().any(|r| r.hash == digest) {
                records.push(self.snapshot(key, &text, vec![], "Conflict copy")?);
            }
        }
        let text = disk.to_string();
        let digest = hash(&text);
        if !records.iter().any(|r| r.hash == digest) {
            records.push(self.snapshot(key, &text, vec![], doc.name())?);
        }
        Ok(records)
    }

    fn common_base(
        &self,
        records: &[Revision],
        disk: &str,
        other: &Revision,
    ) -> io::Result<Option<Value>> {
        let by_id: HashMap<_, _> = records.iter().map(|r| (r.id, r)).collect();
        let Some(current) = records.iter().find(|r| r.hash == disk) else {
            return Ok(None);
        };
        let mut ancestors = HashSet::new();
        let mut stack = current.parents.clone();
        while let Some(id) = stack.pop() {
            if ancestors.insert(id)
                && let Some(parent) = by_id.get(&id)
            {
                stack.extend(&parent.parents);
            }
        }
        let mut visited = HashSet::new();
        let mut queue = std::collections::VecDeque::from(other.parents.clone());
        while let Some(id) = queue.pop_front() {
            if visited.insert(id)
                && let Some(parent) = by_id.get(&id)
            {
                if ancestors.contains(&id) {
                    return self
                        .body(parent)?
                        .map(|s| serde_json::from_str(&s).map_err(Into::into))
                        .transpose();
                }
                queue.extend(&parent.parents);
            }
        }
        Ok(None)
    }

    fn compare(&self, doc: Document, disk: Option<String>) -> io::Result<Option<StructureReview>> {
        let current: Value = serde_json::from_str(disk.as_deref().unwrap_or("{}"))?;
        let records = self.versions_for(doc, &current)?;
        let digest = hash(&current.to_string());
        let tips = tips(&records);
        let Some(other) = tips.iter().find(|r| r.hash != digest) else {
            return Ok(None);
        };
        let Some(body) = self.body(other)? else {
            return Ok(Some(StructureReview {
                document: doc,
                disk,
                heads: vec![],
                pending: vec![],
                choices: [Value::Null, Value::Null],
                waiting: true,
            }));
        };
        let alternate: Value = serde_json::from_str(&body)?;
        if !alternate.is_object()
            || (doc == Document::Manuscript
                && (alternate["id"] != current["id"]
                    || alternate["version"] != current["version"]
                    || alternate["projectKind"] != current["projectKind"]))
        {
            return Err(changed());
        }
        let mut heads: Vec<_> = tips
            .iter()
            .filter(|r| r.hash == digest || r.hash == other.hash)
            .map(|r| r.id)
            .collect();
        heads.sort();
        let mut pending = tips
            .iter()
            .map(|r| r.id)
            .filter(|id| !heads.contains(id))
            .collect::<Vec<_>>();
        pending.sort();
        let mut left = current.clone();
        let mut right = alternate.clone();
        let base = self.common_base(&records, &digest, other)?;
        if let Some(base) = &base {
            merge_fields(&mut left, &alternate, base);
            merge_fields(&mut right, &current, base);
        }
        if doc == Document::Outline {
            for (key, value) in current.as_object().ok_or_else(changed)? {
                if right.get(key).is_none() {
                    right[key] = value.clone();
                }
            }
            for (key, value) in alternate.as_object().ok_or_else(changed)? {
                if left.get(key).is_none() {
                    left[key] = value.clone();
                }
            }
        } else {
            include_additions(&mut left, &alternate, base.as_ref())?;
            include_additions(&mut right, &current, base.as_ref())?;
        }
        Ok(Some(StructureReview {
            document: doc,
            disk,
            heads,
            pending,
            choices: [left, right],
            waiting: false,
        }))
    }
}

// Merge independent field changes. Array order and disputed values follow the selected version.
fn merge_fields(chosen: &mut Value, other: &Value, base: &Value) {
    if chosen == base
        && !chosen.is_array()
        && chosen.get("sheets").is_none()
        && chosen.get("chapters").is_none()
    {
        *chosen = other.clone();
        return;
    }
    if other == base || chosen == other {
        return;
    }
    match (chosen, other, base) {
        (Value::Object(a), Value::Object(b), Value::Object(old)) => {
            for (key, v) in b {
                if key == "file" || key == "id" || key == "sheets" {
                    continue;
                }
                match (a.get_mut(key), old.get(key)) {
                    (Some(left), Some(previous)) => merge_fields(left, v, previous),
                    (None, None) => {
                        a.insert(key.clone(), v.clone());
                    }
                    _ => {}
                }
            }
            a.retain(|k, v| b.contains_key(k) || old.get(k) != Some(v));
        }
        (Value::Array(a), Value::Array(b), Value::Array(old)) => {
            for item in a {
                if let Some(id) = item.get("id")
                    && let Some(right) = b.iter().find(|v| v.get("id") == Some(id))
                    && let Some(previous) = old.iter().find(|v| v.get("id") == Some(id))
                {
                    merge_fields(item, right, previous);
                }
            }
        }
        _ => {}
    }
}

// Sheet identity survives a chapter move. Keep placement from the selected version.
fn include_additions(chosen: &mut Value, other: &Value, base: Option<&Value>) -> io::Result<()> {
    let mut originals = HashMap::new();
    if let Some(base) = base {
        for chapter in base["chapters"].as_array().ok_or_else(changed)? {
            for sheet in chapter["sheets"].as_array().ok_or_else(changed)? {
                originals.insert(sheet["id"].to_string(), sheet);
            }
        }
    }
    let chapters = chosen["chapters"].as_array_mut().ok_or_else(changed)?;
    let mut sheets = HashMap::new();
    for (i, c) in chapters.iter().enumerate() {
        for (j, s) in c["sheets"]
            .as_array()
            .ok_or_else(changed)?
            .iter()
            .enumerate()
        {
            sheets.insert(s["id"].to_string(), (i, j));
        }
    }
    for chapter in other["chapters"].as_array().ok_or_else(changed)? {
        let mut extra = Vec::new();
        for sheet in chapter["sheets"].as_array().ok_or_else(changed)? {
            let id = sheet["id"].to_string();
            let original = originals.get(&id);
            if let Some(&(i, j)) = sheets.get(&id) {
                let selected = &mut chapters[i]["sheets"][j];
                if selected["file"] != sheet["file"] {
                    return Err(changed());
                }
                if let Some(previous) = original {
                    merge_fields(selected, sheet, previous)
                }
            } else if original.is_none() {
                extra.push(sheet.clone());
            }
        }
        if extra.is_empty() {
            continue;
        }
        if let Some(c) = chapters.iter_mut().find(|c| c["id"] == chapter["id"]) {
            c["sheets"]
                .as_array_mut()
                .ok_or_else(changed)?
                .extend(extra);
        } else {
            let mut c = chapter.clone();
            c["sheets"] = Value::Array(extra);
            chapters.push(c);
        }
    }
    if let Some(sources) = other["sources"].as_array() {
        if chosen["sources"].is_null() {
            chosen["sources"] = Value::Array(vec![]);
        }
        let list = chosen["sources"].as_array_mut().ok_or_else(changed)?;
        for source in sources {
            if !list.iter().any(|s| s["id"] == source["id"]) {
                list.push(source.clone());
            }
        }
    }
    Ok(())
}

impl Project {
    pub fn structure_review(&self) -> Option<&StructureReview> {
        self.history.as_ref()?.structure.as_ref()
    }

    pub(super) fn inspect_structure(&self) -> io::Result<Option<StructureReview>> {
        let h = self.history()?;
        for doc in [Document::Manuscript, Document::Outline] {
            if self.drafts.iter().any(|d| d.id == doc.stream()) {
                return Err(invalid("Reserved sheet ID."));
            }
            let path = self.root.join(doc.name());
            if path.symlink_metadata().is_ok_and(|m| !m.is_file()) {
                return Err(invalid("Expected a regular project file."));
            }
            let disk = optional(&path)?;
            if doc == Document::Manuscript {
                let m: crate::Manifest =
                    serde_json::from_str(disk.as_deref().ok_or_else(changed)?)?;
                if m.id != self.id {
                    return Err(changed());
                }
            }
            if let Some(review) = h.compare(doc, disk)? {
                return Ok(Some(review));
            }
        }
        Ok(None)
    }

    pub(crate) fn write_structure(
        &self,
        doc: Document,
        expected: Option<&str>,
        value: &Value,
        review: Option<&StructureReview>,
    ) -> io::Result<()> {
        let path = self.root.join(doc.name());
        let mut pending = NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer_pretty(&mut pending, value)?;
        pending.as_file().sync_all()?;
        let verify = || {
            if expected.is_some() && !path.symlink_metadata()?.is_file()
                || optional(&path)?.as_deref() != expected
            {
                return Err(changed());
            }
            Ok(())
        };
        verify()?;
        if let Some(h) = &self.history {
            let parents = if let Some(review) = review {
                if self.inspect_structure()?.as_ref() != Some(review) {
                    return Err(changed());
                }
                review.heads.clone()
            } else {
                let current: Value = serde_json::from_str(expected.unwrap_or("{}"))?;
                let records = h.versions_for(doc, &current)?;
                let digest = hash(&current.to_string());
                let heads = tips(&records);
                if heads.iter().any(|r| r.hash != digest) {
                    return Err(changed());
                }
                heads.iter().map(|r| r.id).collect()
            };
            h.snapshot(doc.stream(), &value.to_string(), parents, doc.name())?;
            verify()?;
        }
        if expected.is_some() {
            pending.persist(path)?;
        } else {
            pending.persist_noclobber(path)?;
        }
        Ok(())
    }

    pub fn resolve_structure(&mut self, review: &StructureReview, other: bool) -> io::Result<()> {
        let guard = self.lock()?;
        self.history()?;
        if review.waiting {
            return Err(invalid("Wait for sync to finish."));
        }
        let value = &review.choices[usize::from(other)];
        if review.document == Document::Manuscript {
            let candidate = Self::from_manifest(self.root.clone(), None, &value.to_string())?;
            if candidate.id != self.id || candidate.kind != self.kind {
                return Err(changed());
            }
        } else {
            serde_json::from_value::<HashMap<String, String>>(value.clone())?;
        }
        self.write_structure(review.document, review.disk.as_deref(), value, Some(review))?;
        let mut reopened = Self::open(&self.root)?;
        reopened.history = self.history.take();
        *self = reopened;
        drop(guard);
        self.scan(None)
    }
}

#[test]
fn deleted_sheets_stay_deleted_but_new_sheets_survive() {
    use serde_json::json;
    let base = json!({"chapters":[{"id":"one","sheets":[{"id":"keep"},{"id":"removed"}]}]});
    let mut chosen = base.clone();
    chosen["chapters"][0]["sheets"]
        .as_array_mut()
        .unwrap()
        .pop();
    let mut other = base.clone();
    other["chapters"][0]["sheets"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":"new"}));
    include_additions(&mut chosen, &other, Some(&base)).unwrap();
    assert_eq!(
        chosen["chapters"][0]["sheets"],
        json!([{"id":"keep"},{"id":"new"}])
    );
}

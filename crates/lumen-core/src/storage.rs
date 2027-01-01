use super::{Kind, Manifest, Project, invalid, json, read};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;
mod comments;
mod manuscript;
pub use manuscript::OutlineTarget;
pub(crate) mod research;

#[derive(Clone, Copy)]
pub enum DraftEdit<'a> {
    Rename(&'a str),
    RenameSheet(&'a str),
    Headline(&'a str),
    MoveSheet(usize),
    MoveTo(usize),
    Status(Option<&'a str>),
    MoveUp,
    MoveDown,
    ToggleHeading,
    ShotNotes(&'a str),
}

// Some sync providers omit hidden files.
const MARKER: &str = "Lumen.project";
const LEGACY_MARKER: &str = ".lumen-desktop";

fn id() -> String {
    Uuid::new_v4().to_string().to_uppercase()
}

pub(crate) fn pending_json(
    dir: &Path,
    value: &(impl serde::Serialize + ?Sized),
) -> io::Result<NamedTempFile> {
    let mut file = NamedTempFile::new_in(dir)?;
    {
        let mut writer = io::BufWriter::new(&mut file);
        serde_json::to_writer_pretty(&mut writer, value)?;
        writer.flush()?;
    }
    file.as_file().sync_all()?;
    Ok(file)
}

fn create_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(super) fn desktop_marker(root: &Path, project: Uuid) -> Option<PathBuf> {
    let marker = root.join(MARKER);
    let marker = match marker.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => root.join(LEGACY_MARKER),
        _ => marker,
    };
    (marker.symlink_metadata().is_ok_and(|m| m.is_file())
        && read(&marker).is_ok_and(|s| s == project.to_string()))
    .then_some(marker)
}

fn sheet_entry(title: &str, sheet: Uuid, file: Uuid) -> Value {
    json!({
        "title": title,
        "id": sheet.to_string().to_uppercase(),
        "file": file.to_string().to_uppercase()
    })
}

fn chapter(title: &str, chapter_id: Uuid, sheet: Uuid, file: Uuid) -> Value {
    json!({
        "id": chapter_id.to_string().to_uppercase(),
        "title": title,
        "sheets": [sheet_entry("Opening", sheet, file)]
    })
}

fn stale() -> io::Error {
    invalid("Project changed on disk. Reopen it before editing the manuscript.")
}

fn matches_id(v: &Value, id: Uuid) -> bool {
    v["id"].as_str().and_then(|s| Uuid::parse_str(s).ok()) == Some(id)
}

fn sheet_mut(book: &mut Value, id: Uuid) -> io::Result<&mut Value> {
    book["chapters"]
        .as_array_mut()
        .ok_or_else(stale)?
        .iter_mut()
        .filter_map(|c| c["sheets"].as_array_mut())
        .flatten()
        .find(|s| matches_id(s, id))
        .ok_or_else(stale)
}

fn validate_goal(target: Option<i64>) -> io::Result<()> {
    if target.is_some_and(|n| n <= 0) {
        return Err(invalid("Enter a word goal greater than zero."));
    }
    Ok(())
}

impl Project {
    fn replace_manifest(&self, original: &str, book: &Value) -> io::Result<()> {
        self.write_structure(
            crate::history::Document::Manuscript,
            Some(original),
            book,
            None,
        )
    }

    pub fn writable(&self) -> bool {
        self.marker.is_some()
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn create(
        parent: &Path,
        name: &str,
        kind: Kind,
        outline: &str,
        target: Option<i64>,
    ) -> io::Result<Self> {
        validate_goal(target)?;
        let name = name.trim();
        if name.is_empty()
            || name.starts_with('.')
            || name.ends_with('.')
            || name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
            || name.contains(char::is_control)
        {
            return Err(invalid(
                "Enter a project name that can be used as a folder name.",
            ));
        }
        if !parent.is_absolute() || !parent.is_dir() {
            return Err(invalid("Choose an existing folder for your project."));
        }
        let pending_root = tempfile::Builder::new()
            .prefix(name)
            .rand_bytes(0)
            .tempdir_in(parent)
            .map_err(|e| {
                if e.kind() == io::ErrorKind::AlreadyExists {
                    invalid("A file or folder with this name already exists. Choose another name.")
                } else {
                    e
                }
            })?;
        let root = pending_root.path();
        let mut titles: Vec<_> = outline
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if titles.is_empty() {
            titles.push(match kind {
                Kind::Book => "Chapter One",
                Kind::BlogPost => "Introduction",
                Kind::YoutubeScript => "Opening shot",
            });
        }
        let project = Uuid::new_v4();
        let mut manifest =
            json!({"id":project.to_string().to_uppercase(),"version":1,"title":name});
        if let Some(words) = target {
            manifest["writingGoal"] = json!({"words": words});
        }
        let mut chapters = Vec::new();
        let mut sheets = Vec::new();
        let folder = root.join("Sheets");
        fs::create_dir(&folder)?;
        for title in titles {
            let file = Uuid::new_v4();
            let name = file.to_string().to_uppercase();
            create_file(&folder.join(format!("{name}.md")), b"")?;
            if kind == Kind::Book {
                chapters.push(chapter(title, Uuid::new_v4(), Uuid::new_v4(), file));
            } else {
                sheets.push(sheet_entry(title, Uuid::new_v4(), file));
            }
        }
        if kind != Kind::Book {
            manifest["version"] = 2.into();
            manifest["projectKind"] = if kind == Kind::BlogPost {
                "blogPost"
            } else {
                "youtubeScript"
            }
            .into();
            chapters.push(json!({"id":id(),"title":name,"sheets":sheets}));
        }
        manifest["chapters"] = chapters.into();
        // Only projects created here opt in to editing. Swift ignores the marker.
        create_file(&root.join(MARKER), project.to_string().as_bytes())?;
        let pending = pending_json(root, &manifest)?;
        pending.persist_noclobber(root.join("Manuscript.json"))?;
        let project = Self::open(root)?;
        let _ = pending_root.keep();
        Ok(project)
    }

    pub(super) fn lock(&self) -> io::Result<File> {
        let marker = self
            .marker
            .as_ref()
            .ok_or_else(|| invalid("This project is read only."))?;
        if desktop_marker(&self.root, self.id).as_ref() != Some(marker) {
            return Err(invalid("This project is read only."));
        }
        let mut options = File::options();
        options.read(true).write(true);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // Windows byte-range locks also block marker reads during backup and reopen.
            const FILE_SHARE_READ: u32 = 1;
            options.share_mode(FILE_SHARE_READ);
        }
        let guard = options.open(marker)?;
        #[cfg(not(windows))]
        guard
            .try_lock()
            .map_err(|_| invalid("Another save is in progress. Try saving again."))?;
        Ok(guard)
    }

    fn current_manifest(&self) -> io::Result<(String, Value)> {
        let path = self.root.join("Manuscript.json");
        if !path.symlink_metadata()?.is_file() {
            return Err(stale());
        }
        let original = read(&path)?;
        let book: Value = json(&original, "Manuscript.json")?;
        if !matches_id(&book, self.id)
            || book["version"] != if self.kind == Kind::Book { 1 } else { 2 }
        {
            return Err(stale());
        }
        Ok((original, book))
    }

    fn valid_title<'a>(&self, title: &'a str) -> io::Result<&'a str> {
        let title = title.trim();
        if title.is_empty() || title.contains(char::is_control) {
            return Err(invalid(match self.kind {
                Kind::Book => "Enter a chapter title.",
                Kind::BlogPost => "Enter a section title.",
                Kind::YoutubeScript => "Enter a beat title.",
            }));
        }
        Ok(title)
    }

    pub(super) fn checked_outline(&self) -> io::Result<(String, Value)> {
        if self.structure_review().is_some_and(|r| r.blocks_manifest()) {
            return Err(invalid(
                "Review the project structure before making this change.",
            ));
        }
        let (original, book) = self.current_manifest()?;
        if (self.kind == Kind::BlogPost && book["projectKind"] != "blogPost")
            || (self.kind == Kind::YoutubeScript && book["projectKind"] != "youtubeScript")
        {
            return Err(stale());
        }
        let chapters = book["chapters"].as_array().ok_or_else(stale)?;
        if self.kind != Kind::Book && chapters.len() != 1 {
            return Err(stale());
        }
        let mut drafts = self.drafts.iter();
        for item in chapters.iter() {
            let sheets = item["sheets"]
                .as_array()
                .filter(|s| !s.is_empty())
                .ok_or_else(stale)?;
            for sheet in sheets {
                let draft = drafts.next().ok_or_else(stale)?;
                if !matches_id(sheet, draft.id)
                    || sheet["file"].as_str().and_then(|s| Uuid::parse_str(s).ok())
                        != Some(draft.file)
                    || !matches_id(item, draft.chapter_id)
                    || item["title"] != draft.chapter
                    || sheet["title"] != draft.title
                {
                    return Err(stale());
                }
            }
        }
        if drafts.next().is_some() {
            return Err(stale());
        }
        Ok((original, book))
    }

    pub fn edit_draft(&mut self, index: usize, edit: DraftEdit<'_>) -> io::Result<usize> {
        let _guard = self.lock()?;
        let (original, mut book) = self.checked_outline()?;
        let draft = self.drafts.get(index).ok_or_else(stale)?;
        let is_book = self.kind == Kind::Book;
        match edit {
            DraftEdit::Status(status) => {
                let sheet = sheet_mut(&mut book, draft.id)?;
                if sheet["status"] != json!(draft.status) {
                    return Err(stale());
                }
                sheet["status"] = json!(status);
                self.replace_manifest(&original, &book)?;
                self.drafts[index].status = status.map(str::to_owned);
                return Ok(index);
            }
            DraftEdit::MoveTo(to) => {
                let target = self.drafts.get(to).ok_or_else(stale)?;
                if draft.chapter_id == target.chapter_id {
                    let items = book["chapters"]
                        .as_array_mut()
                        .ok_or_else(stale)?
                        .iter_mut()
                        .find(|c| matches_id(c, draft.chapter_id))
                        .ok_or_else(stale)?["sheets"]
                        .as_array_mut()
                        .ok_or_else(stale)?;
                    let start = self
                        .drafts
                        .iter()
                        .position(|d| d.chapter_id == draft.chapter_id)
                        .ok_or_else(stale)?;
                    let item = items.remove(index - start);
                    items.insert(to - start, item);
                    self.replace_manifest(&original, &book)?;
                    let moved = self.drafts.remove(index);
                    self.drafts.insert(to, moved);
                    return Ok(to);
                }
                let chapters = book["chapters"].as_array_mut().ok_or_else(stale)?;
                let at = chapters
                    .iter()
                    .position(|c| matches_id(c, draft.chapter_id))
                    .ok_or_else(stale)?;
                let dest = chapters
                    .iter()
                    .position(|c| matches_id(c, target.chapter_id))
                    .ok_or_else(stale)?;
                let start = self
                    .drafts
                    .iter()
                    .position(|d| d.chapter_id == draft.chapter_id)
                    .ok_or_else(stale)?;
                let len = chapters[at]["sheets"].as_array().ok_or_else(stale)?.len();
                let item = chapters.remove(at);
                chapters.insert(dest, item);
                let new_start = chapters[..dest]
                    .iter()
                    .map(|c| c["sheets"].as_array().unwrap().len())
                    .sum::<usize>();
                self.replace_manifest(&original, &book)?;
                let moved = self.drafts.drain(start..start + len).collect::<Vec<_>>();
                self.drafts.splice(new_start..new_start, moved);
                return Ok(new_start + index - start);
            }
            DraftEdit::Headline(title) if self.kind == Kind::BlogPost => {
                if book["title"] != self.title {
                    return Err(stale());
                }
                let title = self.valid_title(title)?;
                book["title"] = json!(title);
                self.replace_manifest(&original, &book)?;
                self.title = title.into();
                return Ok(index);
            }
            DraftEdit::RenameSheet(title) if is_book => {
                let title = self.valid_title(title)?;
                sheet_mut(&mut book, draft.id)?["title"] = json!(title);
                self.replace_manifest(&original, &book)?;
                self.drafts[index].title = title.into();
                return Ok(index);
            }
            DraftEdit::MoveSheet(to) if is_book => {
                return self.move_sheet(index, to, &original, book);
            }
            _ => {}
        }
        let (items, at) = if is_book {
            let chapters = book["chapters"].as_array_mut().ok_or_else(stale)?;
            let at = chapters
                .iter()
                .position(|c| matches_id(c, draft.chapter_id))
                .ok_or_else(stale)?;
            (chapters, at)
        } else {
            (
                book["chapters"][0]["sheets"]
                    .as_array_mut()
                    .ok_or_else(stale)?,
                index,
            )
        };
        let item = items.get_mut(at).ok_or_else(stale)?;
        match edit {
            DraftEdit::Rename(title) => {
                let title = self.valid_title(title)?;
                item["title"] = json!(title);
                self.replace_manifest(&original, &book)?;
                if is_book {
                    let id = draft.chapter_id;
                    for d in self.drafts.iter_mut().filter(|d| d.chapter_id == id) {
                        d.chapter = title.into();
                    }
                } else {
                    self.drafts[index].title = title.into();
                }
            }
            DraftEdit::MoveUp | DraftEdit::MoveDown => {
                let up = matches!(edit, DraftEdit::MoveUp);
                let to = if up {
                    at.checked_sub(1).ok_or_else(stale)?
                } else {
                    at + 1
                };
                let neighbor = items.get(to).ok_or_else(stale)?;
                let size = |item: &Value| {
                    if is_book {
                        item["sheets"].as_array().map_or(0, Vec::len)
                    } else {
                        1
                    }
                };
                let distance = size(neighbor);
                let count = size(&items[at]);
                let start = if is_book {
                    self.drafts
                        .iter()
                        .position(|d| d.chapter_id == draft.chapter_id)
                        .ok_or_else(stale)?
                } else {
                    index
                };
                items.swap(at, to);
                self.replace_manifest(&original, &book)?;
                if up {
                    self.drafts[start - distance..start + count].rotate_right(count);
                    return Ok(index - distance);
                }
                self.drafts[start..start + count + distance].rotate_left(count);
                return Ok(index + distance);
            }
            DraftEdit::ToggleHeading if self.kind == Kind::BlogPost => {
                if item["publishHeading"].as_bool().unwrap_or_default() != draft.publish_heading {
                    return Err(stale());
                }
                item["publishHeading"] = json!(!draft.publish_heading);
                self.replace_manifest(&original, &book)?;
                self.drafts[index].publish_heading = !draft.publish_heading;
            }
            DraftEdit::ShotNotes(notes) if self.kind == Kind::YoutubeScript => {
                if item["shotNotes"] != json!(draft.shot_notes) {
                    return Err(stale());
                }
                item["shotNotes"] = json!(notes);
                self.replace_manifest(&original, &book)?;
                self.drafts[index].shot_notes = Some(notes.into());
            }
            _ => return Err(invalid("This action is unavailable for this project.")),
        }
        Ok(index)
    }

    pub fn add_draft(&mut self, title: &str) -> io::Result<usize> {
        self.import_draft(title, "")
    }

    pub fn import_draft(&mut self, title: &str, text: &str) -> io::Result<usize> {
        let title = self.valid_title(title)?;
        let _guard = self.lock()?;
        let (original, mut book) = self.checked_outline()?;
        let chapters = book["chapters"].as_array_mut().ok_or_else(stale)?;
        let folder = self.root.join("Sheets");
        if !folder.symlink_metadata()?.is_dir() {
            return Err(stale());
        }
        let sheet = Uuid::new_v4();
        let file = Uuid::new_v4();
        let (chapter_id, chapter_title, sheet_title) = match self.kind {
            Kind::Book => {
                let chapter_id = Uuid::new_v4();
                chapters.push(chapter(title, chapter_id, sheet, file));
                (chapter_id, title, "Opening")
            }
            Kind::BlogPost | Kind::YoutubeScript => {
                let [chapter] = chapters.as_mut_slice() else {
                    return Err(stale());
                };
                let first = self.drafts.first().ok_or_else(stale)?;
                chapter["sheets"]
                    .as_array_mut()
                    .ok_or_else(stale)?
                    .push(sheet_entry(title, sheet, file));
                (first.chapter_id, first.chapter.as_str(), title)
            }
        };
        // Publish the sheet first so a crash can only leave an unreferenced file.
        let path = folder.join(format!("{}.md", file.to_string().to_uppercase()));
        create_file(&path, text.as_bytes())?;
        self.replace_manifest(&original, &book)?;
        self.drafts.push(super::Draft {
            path,
            visuals: Vec::new(),
            chapter_id,
            id: sheet,
            file,
            chapter: chapter_title.into(),
            title: sheet_title.into(),
            text: text.into(),
            words: text.split_whitespace().count(),
            goal: Default::default(),
            shot_notes: None,
            status: None,
            publish_heading: false,
        });
        Ok(self.drafts.len() - 1)
    }

    pub fn set_word_goal(&mut self, index: Option<usize>, target: Option<i64>) -> io::Result<()> {
        self.update_goal(index, target, None)
    }

    pub fn update_goal(
        &mut self,
        index: Option<usize>,
        target: Option<i64>,
        deadline: Option<&str>,
    ) -> io::Result<()> {
        validate_goal(target)?;
        let date = match deadline.map(str::trim) {
            Some(s) if !s.is_empty() => {
                if target.is_none() {
                    return Err(invalid("Enter a word goal or clear the deadline."));
                }
                let d = s
                    .parse::<jiff::civil::Date>()
                    .ok()
                    .filter(|d| d.year() > 0 && d.to_string() == s)
                    .ok_or_else(|| invalid("Enter a valid date as YYYY-MM-DD."))?;
                Some(json!({"year":d.year(),"month":d.month(),"day":d.day()}))
            }
            _ => None,
        };
        let _guard = self.lock()?;
        let (original, mut book) = self.current_manifest()?;
        let (goal, node) = if let Some(index) = index {
            let draft = self.drafts.get(index).ok_or_else(stale)?;
            let sheet = sheet_mut(&mut book, draft.id)?;
            (&draft.goal, sheet)
        } else {
            (&self.goal, &mut book)
        };
        if !goal.editable() || node.get("writingGoal").filter(|v| !v.is_null()) != goal.0.as_ref() {
            return Err(stale());
        }
        if let Some(words) = target {
            node["writingGoal"]["words"] = words.into();
            if let Some(date) = date {
                node["writingGoal"]["deadline"] = date;
            } else if deadline.is_some() {
                node["writingGoal"]
                    .as_object_mut()
                    .ok_or_else(stale)?
                    .remove("deadline");
            }
        } else {
            node.as_object_mut()
                .ok_or_else(stale)?
                .remove("writingGoal");
        }
        let next = node.get("writingGoal").cloned();
        self.replace_manifest(&original, &book)?;
        if let Some(i) = index {
            self.drafts[i].goal.0 = next;
        } else {
            self.goal.0 = next;
        }
        Ok(())
    }

    /// Returns the recovery path when another writer changed this draft.
    pub(super) fn persist_text(
        &mut self,
        index: usize,
        text: &str,
        missing: bool,
    ) -> io::Result<Option<PathBuf>> {
        let root = &self.root;
        let draft = self
            .drafts
            .get_mut(index)
            .ok_or_else(|| invalid("Missing draft"))?;

        let folder = root.join("Sheets");
        if !folder.symlink_metadata()?.is_dir() {
            return Err(invalid("The Sheets folder was replaced."));
        }
        let path = &draft.path;
        let mut pending = NamedTempFile::new_in(&folder)?;
        pending.write_all(text.as_bytes())?;
        pending.as_file().sync_all()?;
        let manifest: Manifest = json(&read(&root.join("Manuscript.json"))?, "Manuscript.json")?;
        let current = manifest.id == self.id
            && manifest
                .chapters
                .iter()
                .flat_map(|c| &c.sheets)
                .any(|s| s.id == draft.id && s.file == draft.file);
        if current && missing {
            pending.persist_noclobber(path)?;
        } else if !current
            || !path.symlink_metadata().is_ok_and(|m| m.is_file())
            || read(path)? != draft.text
        {
            let recovery: PathBuf = root.join(format!("Recovered draft - {}.md", id()));
            pending.persist_noclobber(&recovery)?;
            if self.history.is_none() {
                self.marker = None;
            }
            return Ok(Some(recovery));
        } else {
            pending.persist(path)?;
        }
        draft.words = text.split_whitespace().count();
        draft.text = text.into();
        Ok(None)
    }
}

fn validate_points(points: u8) -> io::Result<()> {
    if !matches!(points, 10 | 11 | 12 | 14 | 16 | 18) {
        return Err(invalid("Unsupported type size in Compile.json."));
    }
    Ok(())
}

impl Project {
    pub fn compile_settings(&self) -> io::Result<crate::compile::Settings> {
        let path = self.root.join("Compile.json");
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Default::default()),
            Err(e) => Err(e),
            Ok(m) if !m.is_file() => Err(invalid("Invalid Compile.json file.")),
            _ => {
                let settings: crate::compile::Settings = json(&read(&path)?, "Compile.json")?;
                validate_points(settings.points)?;
                Ok(settings)
            }
        }
    }

    pub fn save_compile_settings(
        &self,
        expected: &crate::compile::Settings,
        next: &crate::compile::Settings,
    ) -> io::Result<()> {
        let _guard = self.lock()?;
        validate_points(next.points)?;
        self.current_manifest()?;
        if self.compile_settings()? != *expected {
            return Err(invalid(
                "Compile settings changed on disk. Reopen Preview before saving.",
            ));
        }
        let pending = pending_json(&self.root, next)?;
        pending.persist(self.root.join("Compile.json"))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chapter_moves_preserve_sheets_and_reject_stale_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p =
            Project::create(tmp.path(), "Book", Kind::Book, "One\nTwo\nThree", None).unwrap();
        let (original, mut book) = p.current_manifest().unwrap();
        let mut last = book["chapters"].as_array_mut().unwrap().pop().unwrap();
        book["chapters"][1]["sheets"]
            .as_array_mut()
            .unwrap()
            .push(last["sheets"][0].take());
        p.replace_manifest(&original, &book).unwrap();
        p = Project::open(p.root()).unwrap();
        let mut stale = Project::open(p.root()).unwrap();
        let id = p.drafts[2].id;
        assert!(p.edit_draft(0, DraftEdit::MoveUp).is_err());
        assert!(p.edit_draft(1, DraftEdit::Rename(" ")).is_err());
        p.edit_draft(2, DraftEdit::Rename("Last")).unwrap();
        assert_eq!(p.edit_draft(2, DraftEdit::MoveUp).unwrap(), 1);
        assert!(stale.edit_draft(0, DraftEdit::MoveDown).is_err());
        let mut again = Project::open(p.root()).unwrap();
        assert_eq!(again.drafts[0].chapter, "Last");
        assert_eq!(again.drafts[1].id, id);
        assert_eq!(again.edit_draft(1, DraftEdit::MoveDown).unwrap(), 2);
        assert_eq!(again.drafts[2].id, id);
        assert_eq!(again.edit_draft(2, DraftEdit::MoveTo(1)).unwrap(), 1);
        assert_eq!(again.edit_draft(1, DraftEdit::MoveTo(0)).unwrap(), 0);
        let moved = Project::open(again.root()).unwrap();
        assert_eq!(moved.drafts[0].id, id);
        assert_eq!(moved.drafts[1].chapter, "Last");
        assert_eq!(moved.drafts[2].chapter, "One");
    }

    #[test]
    fn create_save_and_reopen_all_formats() {
        let tmp = tempfile::tempdir().unwrap();
        for kind in [Kind::Book, Kind::BlogPost, Kind::YoutubeScript] {
            let title = format!("Café {kind:?}");
            let mut p =
                Project::create(tmp.path(), &title, kind, " One\r\n\n Two ", Some(1200)).unwrap();
            assert!(p.writable());
            assert_eq!(p.drafts.len(), 2);
            assert_eq!(p.kind, kind);
            p.save_draft(1, "🌊 **two**").unwrap();
            assert!(Project::create(tmp.path(), &title, kind, "", None).is_err());
            let again = Project::open(p.root()).unwrap();
            assert_eq!(again.goal.words(), Some(1200));
            assert!(again.drafts[0].text.is_empty());
            assert_eq!(again.drafts[1].text, "🌊 **two**");
            assert_eq!(again.drafts[1].id, p.drafts[1].id);
        }
    }

    #[test]
    fn renamed_sheet_is_saved_in_place_and_conflicts_are_recovered() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Project::create(tmp.path(), "Draft", Kind::Book, "", None).unwrap();
        let original = &p.drafts[0].path;
        let renamed = original.with_file_name(format!(
            "Opening - {}",
            original.file_name().unwrap().to_string_lossy()
        ));
        fs::rename(original, &renamed).unwrap();
        let mut reopened = Project::open(p.root()).unwrap();
        assert!(matches!(
            reopened.save_draft(0, "first").unwrap(),
            crate::history::SaveOutcome::Saved
        ));
        assert_eq!(read(&renamed).unwrap(), "first");
        assert!(!original.exists());
        fs::write(&renamed, "external").unwrap();
        let crate::history::SaveOutcome::Recovered(recovery) =
            reopened.save_draft(0, "mine").unwrap()
        else {
            panic!("expected recovery")
        };
        assert_eq!(read(&renamed).unwrap(), "external");
        assert_eq!(read(&recovery).unwrap(), "mine");
    }

    #[test]
    fn goals_preserve_deadlines_and_reject_stale_or_different_goals() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(Project::create(tmp.path(), "Draft", Kind::Book, "", Some(0)).is_err());
        let p = Project::create(tmp.path(), "Draft", Kind::Book, "A\nB", Some(100)).unwrap();
        let path = p.root().join("Manuscript.json");
        let mut book: serde_json::Value = serde_json::from_str(&read(&path).unwrap()).unwrap();
        let date = json!({"year":2027,"month":5,"day":7});
        book["writingGoal"]["deadline"] = date.clone();
        book["chapters"][1]["sheets"][0]["writingGoal"] = json!({"characters":500});
        fs::write(&path, book.to_string()).unwrap();
        let mut a = Project::open(p.root()).unwrap();
        let mut b = Project::open(p.root()).unwrap();
        a.set_word_goal(None, Some(400)).unwrap();
        assert!(b.set_word_goal(None, Some(200)).is_err());
        b.set_word_goal(Some(0), Some(30)).unwrap();
        assert!(b.set_word_goal(Some(1), Some(40)).is_err());
        let mut current = Project::open(p.root()).unwrap();
        assert_eq!(current.goal.words(), Some(400));
        assert_eq!(current.goal.0.as_ref().unwrap()["deadline"], date);
        assert_eq!(current.drafts[0].goal.words(), Some(30));
        assert_eq!(current.drafts[1].goal.0, Some(json!({"characters":500})));
        current.set_word_goal(Some(0), None).unwrap();
        assert!(
            Project::open(p.root()).unwrap().drafts[0]
                .goal
                .words()
                .is_none()
        );
    }

    #[test]
    fn synced_folder_without_hidden_files_or_empty_directories_is_editable() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Original", Kind::Book, "", None).unwrap();
        p.save_draft(0, "On the first device").unwrap();
        let copy = tmp.path().join("Copy");
        fs::create_dir(&copy).unwrap();
        fs::create_dir(copy.join("Sheets")).unwrap();
        for file in ["Manuscript.json", "Lumen.project"] {
            fs::copy(p.root().join(file), copy.join(file)).unwrap();
        }
        let sheet = &p.drafts[0].path;
        fs::copy(sheet, copy.join("Sheets").join(sheet.file_name().unwrap())).unwrap();
        let mut other = Project::open(&copy).unwrap();
        assert_eq!(other.drafts[0].text, "On the first device");
        other.save_note(0, "New note").unwrap();
        other.save_draft(0, "On the second device").unwrap();
        let reopened = Project::open(&copy).unwrap();
        assert_eq!(reopened.notes[&p.drafts[0].chapter_id], "New note");
        assert_eq!(reopened.drafts[0].text, "On the second device");
    }

    #[test]
    fn project_lock_allows_marker_reads_but_excludes_other_writers() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Project::create(tmp.path(), "Draft", Kind::Book, "", None).unwrap();
        let guard = p.lock().unwrap();
        let other = Project::open(p.root()).unwrap();
        assert!(other.writable());
        assert!(other.lock().is_err());
        drop(guard);
        assert!(other.lock().is_ok());
    }

    #[test]
    fn legacy_marker_still_locks_and_validates_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        let p = Project::create(tmp.path(), "Old", Kind::Book, "", None).unwrap();
        let marker = p.root().join(LEGACY_MARKER);
        fs::rename(p.root().join(MARKER), &marker).unwrap();
        let mut old = Project::open(p.root()).unwrap();
        old.save_draft(0, "Legacy").unwrap();
        fs::write(marker, "different project").unwrap();
        assert!(old.save_draft(0, "Wrong").is_err());
        assert!(!Project::open(p.root()).unwrap().writable());
    }

    #[test]
    fn stale_save_recovers_and_preserves_the_disk_copy() {
        let tmp = tempfile::tempdir().unwrap();
        for bad in ["", " .. ", "../bad", "a/b", "a\\b"] {
            assert!(Project::create(tmp.path(), bad, Kind::Book, "", None).is_err());
        }
        let mut a = Project::create(tmp.path(), "Draft", Kind::Book, "", None).unwrap();
        let mut b = Project::open(a.root()).unwrap();
        a.save_draft(0, "new version").unwrap();
        let crate::history::SaveOutcome::Recovered(recovery) =
            b.save_draft(0, "other version").unwrap()
        else {
            panic!("expected recovery")
        };
        assert_eq!(read(&recovery).unwrap(), "other version");
        assert!(!b.writable());
        assert_eq!(
            Project::open(a.root()).unwrap().drafts[0].text,
            "new version"
        );
        fs::remove_file(a.root().join(MARKER)).unwrap();
        assert!(a.save_draft(0, "never").is_err());
        assert!(!Project::open(a.root()).unwrap().writable());
    }
}

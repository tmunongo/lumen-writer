//! Per-device journal and immutable checkpoints shared through the project folder.
use super::{Draft, Project, invalid, read};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

mod structure;
mod writing;
pub(crate) use structure::Document;
pub use structure::StructureReview;

const DAY: i64 = 86400;

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn hash(text: &str) -> String {
    use base64::{Engine, engine::general_purpose::STANDARD};
    STANDARD.encode(Sha256::digest(text.as_bytes()))
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Revision {
    pub id: Uuid,
    project: Uuid,
    sheet: Uuid,
    pub device: Uuid,
    pub time: i64,
    pub reason: String,
    parents: Vec<Uuid>,
    hash: String,
    pub words: usize,
}

#[derive(Clone, Debug)]
pub struct Review {
    pub current: String,
    pub other: String,
    pub result: String,
    pub revision: Revision,
    pub conflict: bool,
    missing: bool,
    base: Uuid,
    heads: Vec<Uuid>,
}

#[derive(Debug)]
pub enum SaveOutcome {
    Saved,
    Conflict,
    Recovered(PathBuf),
}

#[derive(Default)]
pub(super) struct State {
    base: Option<Uuid>,
    alternatives: Vec<Uuid>,
    missing: bool,
    waiting: bool,
    last: i64,
}

pub(super) struct History {
    db: Connection,
    shared: PathBuf,
    device: Uuid,
    project: Uuid,
    states: HashMap<Uuid, State>,
    structure: Option<StructureReview>,
}

fn sql<T>(result: rusqlite::Result<T>) -> io::Result<T> {
    result.map_err(io::Error::other)
}

fn directory(path: &Path) -> io::Result<()> {
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && path.symlink_metadata()?.is_dir() => {
            Ok(())
        }
        Err(e) => Err(e),
    }
}

fn publish(path: &Path, data: &[u8]) -> io::Result<()> {
    if path.try_exists()? {
        if path.symlink_metadata()?.is_file() && fs::read(path)? == data {
            return Ok(());
        }
        return Err(invalid(
            "A checkpoint file changed. Keep both copies and retry.",
        ));
    }
    let mut file = NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    file.persist_noclobber(path)?;
    Ok(())
}

impl History {
    pub(super) fn open(local: &Path, root: &Path, project: Uuid) -> io::Result<Self> {
        fs::create_dir_all(local)?;
        if local.canonicalize()?.starts_with(root) {
            return Err(invalid(
                "Keep revision history outside the manuscript folder.",
            ));
        }
        let device_file = local.join("device");
        if !device_file.try_exists()? {
            publish(&device_file, Uuid::new_v4().to_string().as_bytes())?;
        }
        let device = Uuid::parse_str(&read(&device_file)?).map_err(io::Error::other)?;
        let dir = local.join(project.to_string());
        directory(&dir)?;
        let db = sql(Connection::open(dir.join("history.sqlite")))?;
        sql(db.execute_batch("
            PRAGMA synchronous=FULL;
            CREATE TABLE IF NOT EXISTS bodies(hash TEXT PRIMARY KEY, text TEXT NOT NULL);
            CREATE TABLE IF NOT EXISTS revisions(id TEXT PRIMARY KEY, sheet TEXT, meta TEXT, hash TEXT, saved INTEGER, pinned INTEGER DEFAULT 0);
            CREATE INDEX IF NOT EXISTS by_sheet ON revisions(sheet, saved DESC);
            CREATE TABLE IF NOT EXISTS pending(sheet TEXT PRIMARY KEY, parent TEXT, text TEXT);
            CREATE TABLE IF NOT EXISTS branches(sheet TEXT, name TEXT, text TEXT NOT NULL, active INTEGER NOT NULL, PRIMARY KEY(sheet,name));
            CREATE TABLE IF NOT EXISTS writing(day TEXT PRIMARY KEY, words INTEGER NOT NULL);
            CREATE TABLE IF NOT EXISTS reviews(sheet TEXT, base TEXT, other TEXT, text TEXT, PRIMARY KEY(sheet,base,other));
        "))?;
        Ok(Self {
            db,
            device,
            project,
            shared: root.join("Revisions"),
            states: HashMap::new(),
            structure: None,
        })
    }

    fn records(&self, sheet: Uuid) -> io::Result<Vec<Revision>> {
        let mut query = sql(self
            .db
            .prepare("SELECT meta FROM revisions WHERE sheet=? ORDER BY saved DESC,rowid DESC"))?;
        let rows = sql(query.query_map([sheet.to_string()], |row| row.get::<_, String>(0)))?;
        rows.map(|row| Ok(serde_json::from_str(&sql(row)?)?))
            .collect()
    }

    fn body(&self, r: &Revision) -> io::Result<Option<String>> {
        sql(self
            .db
            .query_row("SELECT text FROM bodies WHERE hash=?", [&r.hash], |row| {
                row.get(0)
            })
            .optional())
    }

    fn body_size(&self, r: &Revision) -> io::Result<Option<i64>> {
        sql(self
            .db
            .query_row(
                "SELECT length(CAST(text AS BLOB)) FROM bodies WHERE hash=?",
                [&r.hash],
                |row| row.get(0),
            )
            .optional())
    }

    fn store(&self, r: &Revision, text: Option<&str>) -> io::Result<()> {
        let tx = sql(self.db.unchecked_transaction())?;
        if let Some(text) = text {
            if hash(text) != r.hash {
                return Err(invalid("Incomplete checkpoint. Wait for sync and retry."));
            }
            sql(tx.execute(
                "INSERT OR IGNORE INTO bodies VALUES(?,?)",
                params![r.hash, text],
            ))?;
        }
        sql(tx.execute(
            "INSERT OR IGNORE INTO revisions(id,sheet,meta,hash,saved) VALUES(?,?,?,?,?)",
            params![
                r.id.to_string(),
                r.sheet.to_string(),
                serde_json::to_string(r)?,
                r.hash,
                r.time
            ],
        ))?;
        sql(tx.commit())
    }

    fn snapshot(
        &self,
        sheet: Uuid,
        text: &str,
        parents: Vec<Uuid>,
        reason: &str,
    ) -> io::Result<Revision> {
        let r = Revision {
            id: Uuid::new_v4(),
            project: self.project,
            sheet,
            device: self.device,
            time: now(),
            reason: reason.into(),
            parents,
            hash: hash(text),
            words: text.split_whitespace().count(),
        };
        self.store(&r, Some(text))?;
        self.share(&r, text)?;
        Ok(r)
    }

    fn share(&self, r: &Revision, text: &str) -> io::Result<()> {
        directory(&self.shared)?;
        let dir = self.shared.join(r.sheet.to_string());
        directory(&dir)?;
        publish(&dir.join(format!("{}.txt", r.id)), text.as_bytes())?;
        publish(&dir.join(format!("{}.json", r.id)), &serde_json::to_vec(r)?)?;
        Ok(())
    }

    fn import(&self, sheet: Uuid) -> io::Result<()> {
        let dir = self.shared.join(sheet.to_string());
        if !self.shared.try_exists()? {
            return Ok(());
        }
        if !self.shared.symlink_metadata()?.is_dir() {
            return Err(invalid("Invalid Revisions folder."));
        }
        if !dir.try_exists()? {
            return Ok(());
        }
        if !dir.symlink_metadata()?.is_dir() {
            return Err(invalid("Invalid checkpoint folder."));
        }
        let records = self.records(sheet)?;
        let mut known = records.iter().map(|r| r.id).collect::<HashSet<_>>();
        for head in tips(&records) {
            if self.body_size(head)?.is_none() {
                known.remove(&head.id);
            }
        }
        for entry in fs::read_dir(&dir)? {
            let file = entry?;
            let path = file.path();
            if path.extension().is_none_or(|s| s != "json") || !file.file_type()?.is_file() {
                continue;
            }
            let Some(id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            if known.contains(&id) {
                continue;
            }
            let r: Revision = serde_json::from_str(&read(&path)?)?;
            if r.project != self.project
                || r.sheet != sheet
                || r.id != id
                || r.parents.contains(&id)
            {
                return Err(invalid(
                    "Checkpoint belongs to a different draft or is invalid.",
                ));
            }
            let body = dir.join(format!("{id}.txt"));
            if body.symlink_metadata().is_ok_and(|m| m.is_file()) {
                self.store(&r, Some(&read(&body)?))?;
            } else {
                // Metadata can arrive before its body. Never treat a missing body as blank text.
                self.store(&r, None)?;
            }
        }
        Ok(())
    }

    fn journal(&self, sheet: Uuid, parent: Uuid, text: &str) -> io::Result<()> {
        sql(self.db.execute(
            "INSERT OR REPLACE INTO pending VALUES(?,?,?)",
            params![sheet.to_string(), parent.to_string(), text],
        ))?;
        Ok(())
    }

    fn seal(&self, sheet: Uuid, reason: &str) -> io::Result<Option<Revision>> {
        let Some((parent, text)) = sql(self
            .db
            .query_row(
                "SELECT parent,text FROM pending WHERE sheet=?",
                [sheet.to_string()],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional())?
        else {
            return Ok(None);
        };
        let parent = Uuid::parse_str(&parent).map_err(io::Error::other)?;
        let r = self.snapshot(sheet, &text, vec![parent], reason)?;
        sql(self.db.execute(
            "DELETE FROM pending WHERE sheet=? AND parent=? AND text=?",
            params![sheet.to_string(), parent.to_string(), text],
        ))?;
        Ok(Some(r))
    }

    pub(super) fn recover(&self, sheet: Uuid) -> io::Result<String> {
        self.seal(sheet, "Recovered")?;
        self.import(sheet)?;
        for r in self.records(sheet)? {
            if let Some(text) = self.body(&r)? {
                return Ok(text);
            }
        }
        Err(invalid(
            "Draft unavailable. Download the complete project before opening it.",
        ))
    }
}

fn tips(records: &[Revision]) -> Vec<&Revision> {
    let parents: HashSet<_> = records.iter().flat_map(|r| r.parents.iter()).collect();
    records
        .iter()
        .filter(|r| !parents.contains(&r.id))
        .collect()
}

impl History {
    fn inspect(&mut self, draft: &mut Draft) -> io::Result<()> {
        let sheet = draft.id;
        if !draft.path.parent().unwrap().symlink_metadata()?.is_dir() {
            return Err(invalid("The Sheets folder was replaced."));
        }
        let disk = match draft.path.symlink_metadata() {
            Ok(m) if m.is_file() => Some(read(&draft.path)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            _ => return Err(invalid("Draft unavailable. Check the project folder.")),
        };
        self.import(sheet)?;
        let mut records = self.records(sheet)?;
        let state = self.states.get(&sheet);
        let old = state.and_then(|s| s.base);
        let changed = disk.as_ref() != Some(&draft.text);
        if !changed
            && state.is_some_and(|s| !s.missing && !s.waiting && s.alternatives.is_empty())
            && tips(&records).iter().all(|r| Some(r.id) == old)
        {
            return Ok(());
        }
        if let Some(r) = self.seal(sheet, "Recovered edits")? {
            records.insert(0, r);
        }
        if let Some(text) = disk.as_ref() {
            let digest = hash(text);
            if let Some(r) = records.iter().find(|r| r.hash == digest) {
                if self.body_size(r)?.is_none() {
                    self.store(r, Some(text))?;
                }
            } else {
                let reason = if records.is_empty() {
                    "First version"
                } else {
                    "External edit"
                };
                let r = self.snapshot(sheet, text, vec![], reason)?;
                records.insert(0, r);
            }
            draft.text.clone_from(text);
            draft.words = text.split_whitespace().count();
        }
        let heads = tips(&records);
        let digest = hash(&draft.text);
        let base = heads
            .iter()
            .copied()
            .chain(records.iter())
            .find(|r| r.hash == digest)
            .ok_or_else(|| invalid("No recoverable version for this draft."))?;
        let mut alternatives = Vec::new();
        let mut waiting = false;
        for head in &heads {
            if head.hash != digest {
                if self.body_size(head)?.is_none() {
                    waiting = true;
                    continue;
                }
                alternatives.push(head.id);
            }
        }
        // Equal tips have identical prose but may have arrived through different devices.
        let base = if !waiting && alternatives.is_empty() && heads.len() > 1 {
            self.snapshot(
                sheet,
                &draft.text,
                heads.iter().map(|r| r.id).collect(),
                "Identical edits",
            )?
            .id
        } else {
            base.id
        };
        self.states.insert(
            sheet,
            State {
                base: Some(base),
                alternatives,
                missing: disk.is_none(),
                waiting,
                last: now(),
            },
        );
        Ok(())
    }

    fn prune(&self, time: i64, budget: i64) -> io::Result<()> {
        let mut query = sql(self
            .db
            .prepare("SELECT meta,pinned FROM revisions ORDER BY saved DESC,rowid DESC"))?;
        let rows = sql(query.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
        }))?;
        let mut records = Vec::new();
        let mut keep = HashSet::new();
        let mut pinned = HashSet::new();
        for row in rows {
            let (json, pin) = sql(row)?;
            let r: Revision = serde_json::from_str(&json)?;
            if pin {
                pinned.insert(r.id);
            }
            records.push(r);
        }
        let mut latest = HashSet::new();
        let mut buckets = HashSet::new();
        let mut used = 0i64;
        let mut protected: HashSet<_> = tips(&records).iter().map(|r| r.id).collect();
        let mut stack: Vec<_> = self
            .states
            .values()
            .filter(|s| s.waiting || s.missing || !s.alternatives.is_empty())
            .flat_map(|s| s.alternatives.iter().copied().chain(s.base))
            .collect();
        let by_id: HashMap<_, _> = records.iter().map(|r| (r.id, r)).collect();
        let mut seen = HashSet::new();
        while let Some(id) = stack.pop() {
            if seen.insert(id)
                && let Some(r) = by_id.get(&id)
            {
                protected.insert(id);
                stack.extend(&r.parents);
            }
        }
        for r in &records {
            let age = time.saturating_sub(r.time);
            let local = r.device == self.device;
            let required = local && latest.insert(r.sheet)
                || protected.contains(&r.id)
                || pinned.contains(&r.id);
            let period = if age < 7 * DAY {
                3600
            } else if age < 30 * DAY {
                DAY
            } else {
                7 * DAY
            };
            let retain = required
                || age < DAY
                || (buckets.insert((r.sheet, r.time / period, period))
                    && (age < 30 * DAY || used < budget));
            if retain
                && !keep.contains(&r.hash)
                && let Some(bytes) = self.body_size(r)?
                && (required || age < 30 * DAY || bytes <= budget.saturating_sub(used))
            {
                keep.insert(&r.hash);
                used += bytes;
            }
            if local && age > 30 * DAY && !protected.contains(&r.id) {
                let dir = self.shared.join(r.sheet.to_string());
                let path = dir.join(format!("{}.txt", r.id));
                if self.shared.symlink_metadata().is_ok_and(|m| m.is_dir())
                    && dir.symlink_metadata().is_ok_and(|m| m.is_dir())
                    && path.symlink_metadata().is_ok_and(|m| m.is_file())
                    && hash(&read(&path)?) == r.hash
                {
                    fs::remove_file(path)?;
                }
            }
        }
        let tx = sql(self.db.unchecked_transaction())?;
        for r in &records {
            if !keep.contains(&r.hash) {
                sql(tx.execute("DELETE FROM bodies WHERE hash=?", [&r.hash]))?;
            }
        }
        sql(tx.commit())
    }
}

impl Project {
    pub fn enable_history(&mut self, local: &Path) -> io::Result<()> {
        if self.writable() && self.history.is_none() {
            self.history = Some(History::open(local, &self.root, self.id)?);
            self.initialize_history()?;
        }
        Ok(())
    }

    pub(super) fn initialize_history(&mut self) -> io::Result<()> {
        if self.history.is_none() {
            return Ok(());
        }
        self.scan(None)?;
        self.history()?.prune(now(), 500 * 1024 * 1024)
    }

    pub fn scan(&mut self, skip: Option<usize>) -> io::Result<()> {
        if self.history.is_none() {
            return Ok(());
        }
        let _guard = self.lock()?;
        let review = self.inspect_structure()?;
        let h = self.history.as_mut().unwrap();
        h.structure = review;
        let sheets = self.root.join("Sheets");
        if !sheets.symlink_metadata()?.is_dir() {
            return Err(invalid("Invalid Sheets folder."));
        }
        let by_file: HashMap<_, _> = self.drafts.iter().map(|d| (d.file, d)).collect();
        for item in fs::read_dir(sheets)? {
            let item = item?;
            let path = item.path();
            if path.extension().is_none_or(|s| s != "md") || !item.file_type()?.is_file() {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let mut ids = stem
                .split(|c: char| !c.is_ascii_hexdigit() && c != '-')
                .filter_map(|s| Uuid::parse_str(s).ok());
            let Some(d) = ids.next().and_then(|id| by_file.get(&id)) else {
                continue;
            };
            if ids.next().is_some() || d.path == path {
                continue;
            }
            let text = read(&path)?;
            let digest = hash(&text);
            if text != d.text && !h.records(d.id)?.iter().any(|r| r.hash == digest) {
                h.snapshot(d.id, &text, vec![], "Conflict copy")?;
            }
        }
        for (i, d) in self.drafts.iter_mut().enumerate() {
            if Some(i) != skip {
                h.inspect(d)?;
            }
        }
        Ok(())
    }

    pub fn check_draft(&mut self, index: usize) -> io::Result<()> {
        if self.history.is_none() {
            return Ok(());
        }
        let _guard = self.lock()?;
        self.history
            .as_mut()
            .unwrap()
            .inspect(&mut self.drafts[index])
    }

    pub fn review_message(&self, index: usize) -> Option<&'static str> {
        let state = self.history.as_ref()?.states.get(&self.drafts[index].id)?;
        if state.waiting {
            Some("A version is still downloading. Check your sync app.")
        } else if state.missing {
            Some("Draft missing. Check sync before restoring a copy.")
        } else if !state.alternatives.is_empty() {
            Some("Multiple versions saved. Review the differences.")
        } else {
            None
        }
    }

    pub fn needs_review(&self, index: usize) -> bool {
        self.review_message(index).is_some()
    }

    pub fn checkpoint(&mut self, index: usize, reason: &str) -> io::Result<()> {
        let sheet = self.drafts[index].id;
        if let Some(h) = &mut self.history
            && let Some(r) = h.seal(sheet, reason)?
        {
            let state = h.states.entry(sheet).or_default();
            state.base = Some(r.id);
            state.last = now();
        }
        Ok(())
    }

    pub fn save_draft(&mut self, index: usize, text: &str) -> io::Result<SaveOutcome> {
        let _guard = self.lock()?;
        self.save_locked(index, text)
    }

    pub(super) fn save_locked(&mut self, index: usize, text: &str) -> io::Result<SaveOutcome> {
        let draft = self
            .drafts
            .get_mut(index)
            .ok_or_else(|| invalid("Missing draft"))?;
        if draft.text == text {
            return Ok(SaveOutcome::Saved);
        }
        let sheet = draft.id;
        if let Some(h) = &mut self.history {
            if !h.states.contains_key(&sheet) {
                // A newly appended sheet may have changed remotely before the first keystroke.
                let base = h.snapshot(sheet, &draft.text, vec![], "First version")?;
                h.states.insert(
                    sheet,
                    State {
                        base: Some(base.id),
                        last: now(),
                        ..State::default()
                    },
                );
            }
            let state = &h.states[&sheet];
            if state.waiting || state.missing || !state.alternatives.is_empty() {
                return Err(invalid("Review this draft before editing."));
            }
            h.journal(sheet, state.base.unwrap(), text)?;
            // A sync client can deliver the remote checkpoint before replacing the Markdown.
            h.import(sheet)?;
            if tips(&h.records(sheet)?)
                .iter()
                .any(|r| Some(r.id) != state.base)
            {
                h.seal(sheet, "Concurrent edits")?;
                h.inspect(draft)?;
                return Ok(SaveOutcome::Conflict);
            }
        }
        if let Some(path) = self.persist_text(index, text, false)? {
            if let Some(h) = &mut self.history {
                h.seal(sheet, "Conflict")?;
                h.inspect(&mut self.drafts[index])?;
                return Ok(SaveOutcome::Conflict);
            }
            return Ok(SaveOutcome::Recovered(path));
        }
        if self
            .history
            .as_ref()
            .is_some_and(|h| now() - h.states[&sheet].last >= 300)
        {
            self.checkpoint(index, "Automatic checkpoint")?;
        }
        Ok(SaveOutcome::Saved)
    }

    pub fn is_local_version(&self, r: &Revision) -> bool {
        self.history.as_ref().is_some_and(|h| h.device == r.device)
    }

    fn history(&self) -> io::Result<&History> {
        self.history
            .as_ref()
            .ok_or_else(|| invalid("History is unavailable for this project."))
    }

    pub fn versions(&self, index: usize) -> io::Result<Vec<Revision>> {
        let h = self.history()?;
        let sheet = self.drafts[index].id;
        let mut records = h.records(sheet)?;
        let state = h
            .states
            .get(&sheet)
            .ok_or_else(|| invalid("Draft not loaded."))?;
        let mut versions = Vec::new();
        records.sort_by_key(|r| !state.alternatives.contains(&r.id));
        for r in records {
            if (Some(r.id) != state.base || state.missing) && h.body_size(&r)?.is_some() {
                versions.push(r);
            }
        }
        Ok(versions)
    }

    pub fn review(&self, index: usize, revision: &Revision) -> io::Result<Review> {
        let h = self.history()?;
        let draft = &self.drafts[index];
        let state = h
            .states
            .get(&draft.id)
            .ok_or_else(|| invalid("Draft not loaded."))?;
        if revision.sheet != draft.id {
            return Err(invalid("Wrong draft."));
        }
        let base = state.base.unwrap();
        let other = h
            .body(revision)?
            .ok_or_else(|| invalid("Version unavailable."))?;
        let result = sql(h
            .db
            .query_row(
                "SELECT text FROM reviews WHERE sheet=? AND base=? AND other=?",
                params![
                    draft.id.to_string(),
                    base.to_string(),
                    revision.id.to_string()
                ],
                |r| r.get(0),
            )
            .optional())?
        .unwrap_or_else(|| draft.text.clone());
        Ok(Review {
            current: draft.text.clone(),
            other,
            result,
            revision: revision.clone(),
            missing: state.missing,
            conflict: state.missing || state.alternatives.contains(&revision.id),
            base,
            heads: state.alternatives.clone(),
        })
    }

    pub fn remember_review(&self, review: &Review, text: &str) -> io::Result<()> {
        sql(self.history()?.db.execute(
            "INSERT OR REPLACE INTO reviews VALUES(?,?,?,?)",
            params![
                review.revision.sheet.to_string(),
                review.base.to_string(),
                review.revision.id.to_string(),
                text
            ],
        ))?;
        Ok(())
    }

    pub fn resolve(
        &mut self,
        index: usize,
        review: &Review,
        text: &str,
        keep_both: bool,
    ) -> io::Result<()> {
        let _guard = self.lock()?;
        let sheet = self.drafts[index].id;
        if sheet != review.revision.sheet {
            return Err(invalid("Wrong draft."));
        }
        let h = self
            .history
            .as_mut()
            .ok_or_else(|| invalid("No history."))?;
        h.inspect(&mut self.drafts[index])?;
        let state = &h.states[&sheet];
        if state.waiting {
            return Err(invalid("Wait for the rest of this draft to download."));
        }
        if state.base != Some(review.base)
            || state.missing != review.missing
            || state.alternatives != review.heads
            || self.drafts[index].text != review.current
        {
            h.snapshot(sheet, text, vec![review.base], "Interrupted resolution")?;
            return Err(invalid(
                "Draft changed during review. Your result was saved. Reopen history to compare.",
            ));
        }
        if !review.conflict && !state.alternatives.is_empty() {
            return Err(invalid("Resolve competing versions first."));
        }
        let mut parents = vec![review.base];
        if review.result != review.current && review.result != review.other && review.result != text
        {
            let edited = h.snapshot(sheet, &review.result, vec![review.base], "Review result")?;
            parents.push(edited.id);
        }
        if review.revision.id != review.base {
            parents.push(review.revision.id);
        }
        if keep_both {
            publish(
                &self
                    .root
                    .join(format!("Recovered draft - {}.md", review.revision.id)),
                review.other.as_bytes(),
            )?;
            sql(h.db.execute(
                "UPDATE revisions SET pinned=1 WHERE id IN (?,?)",
                params![review.base.to_string(), review.revision.id.to_string()],
            ))?;
        }
        h.journal(sheet, review.base, text)?;
        if self.persist_text(index, text, review.missing)?.is_some() {
            return Err(invalid(
                "The draft changed again. Reopen history to compare.",
            ));
        }
        let h = self.history.as_mut().unwrap();
        h.snapshot(
            sheet,
            text,
            parents,
            if review.conflict {
                "Resolution"
            } else {
                "Restored"
            },
        )?;
        sql(h
            .db
            .execute("DELETE FROM pending WHERE sheet=?", [sheet.to_string()]))?;
        sql(h.db.execute(
            "DELETE FROM reviews WHERE sheet=? AND base=? AND other=?",
            params![
                sheet.to_string(),
                review.base.to_string(),
                review.revision.id.to_string()
            ],
        ))?;
        h.inspect(&mut self.drafts[index])
    }
}

#[cfg(test)]
mod tests;

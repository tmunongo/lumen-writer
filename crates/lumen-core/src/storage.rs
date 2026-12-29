use super::{Kind, Manifest, Project, invalid, json, read};
use serde_json::json;
use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
use uuid::Uuid;

const MARKER: &str = ".lumen-desktop";

fn id() -> String {
    Uuid::new_v4().to_string().to_uppercase()
}

fn create_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::create_new(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub(super) fn is_desktop_project(root: &Path, project: Uuid) -> bool {
    let marker = root.join(MARKER);
    marker.symlink_metadata().is_ok_and(|m| m.is_file())
        && read(&marker).is_ok_and(|s| s == project.to_string())
}

impl Project {
    pub fn writable(&self) -> bool {
        self.writable
    }
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn create(parent: &Path, name: &str, kind: Kind, outline: &str) -> io::Result<Self> {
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
        let root = parent.join(name);
        fs::create_dir(&root).map_err(|e| {
            if e.kind() == io::ErrorKind::AlreadyExists {
                invalid("A file or folder with this name already exists. Choose another name.")
            } else {
                e
            }
        })?;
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
        let mut chapters = Vec::new();
        let mut sheets = Vec::new();
        let folder = root.join("Sheets");
        fs::create_dir(&folder)?;
        fs::create_dir(root.join("Notes"))?;
        for title in titles {
            let file = id();
            create_file(&folder.join(format!("{file}.md")), b"")?;
            let sheet = |label: &str| json!({"title":label,"id":id(),"file":file});
            if kind == Kind::Book {
                chapters.push(json!({"id":id(),"title":title,"sheets":[sheet("Opening")]}));
            } else {
                sheets.push(sheet(title));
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
        let mut pending = NamedTempFile::new_in(&root)?;
        serde_json::to_writer_pretty(&mut pending, &manifest)?;
        pending.as_file().sync_all()?;
        pending.persist_noclobber(root.join("Manuscript.json"))?;
        Self::open(&root)
    }

    /// Returns the recovery path when another writer changed this draft.
    pub fn save_draft(&mut self, index: usize, text: &str) -> io::Result<Option<PathBuf>> {
        let root = &self.root;
        if !self.writable || !is_desktop_project(root, self.id) {
            return Err(invalid("This project is read only."));
        }
        let draft = self
            .drafts
            .get_mut(index)
            .ok_or_else(|| invalid("Missing draft"))?;
        if text == draft.text {
            return Ok(None);
        }
        let guard = File::options()
            .read(true)
            .write(true)
            .open(root.join(MARKER))?;
        guard
            .try_lock()
            .map_err(|_| invalid("Another save is in progress. Try saving again."))?;
        let folder = root.join("Sheets");
        if !folder.symlink_metadata()?.is_dir() {
            return Err(invalid("The Sheets folder was replaced."));
        }
        let path = folder.join(format!("{}.md", draft.file.to_string().to_uppercase()));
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
        if !current
            || !path.symlink_metadata().is_ok_and(|m| m.is_file())
            || read(&path)? != draft.text
        {
            let recovery: PathBuf = root.join(format!("Recovered draft - {}.md", id()));
            pending.persist_noclobber(&recovery)?;
            self.writable = false;
            return Ok(Some(recovery));
        }
        pending.persist(&path)?;
        draft.text = text.into();
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn create_save_and_reopen_all_formats() {
        let tmp = tempfile::tempdir().unwrap();
        for kind in [Kind::Book, Kind::BlogPost, Kind::YoutubeScript] {
            let title = format!("Café {kind:?}");
            let mut p = Project::create(tmp.path(), &title, kind, " One\r\n\n Two ").unwrap();
            assert!(p.writable());
            assert_eq!(p.drafts.len(), 2);
            assert_eq!(p.kind, kind);
            p.save_draft(1, "🌊 **two**").unwrap();
            assert!(Project::create(tmp.path(), &title, kind, "").is_err());
            let again = Project::open(p.root()).unwrap();
            assert!(again.drafts[0].text.is_empty());
            assert_eq!(again.drafts[1].text, "🌊 **two**");
            assert_eq!(again.drafts[1].id, p.drafts[1].id);
        }
    }

    #[test]
    fn stale_save_recovers_and_preserves_the_disk_copy() {
        let tmp = tempfile::tempdir().unwrap();
        for bad in ["", " .. ", "../bad", "a/b", "a\\b"] {
            assert!(Project::create(tmp.path(), bad, Kind::Book, "").is_err());
        }
        let mut a = Project::create(tmp.path(), "Draft", Kind::Book, "").unwrap();
        let mut b = Project::open(a.root()).unwrap();
        a.save_draft(0, "new version").unwrap();
        let recovery = b.save_draft(0, "other version").unwrap().unwrap();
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

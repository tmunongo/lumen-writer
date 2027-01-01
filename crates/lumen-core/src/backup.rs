use super::{Project, invalid};
use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};
use zip::{ZipWriter, write::SimpleFileOptions};

type Inventory = BTreeMap<PathBuf, (bool, u64, SystemTime)>;

fn inventory(dir: &Path) -> io::Result<Inventory> {
    let mut files = Inventory::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let meta = entry.metadata()?;
        if meta.is_dir() {
            files.append(&mut inventory(&path)?);
        } else if !meta.is_file() {
            return Err(invalid(format!(
                "Cannot back up link or special file {}",
                path.display()
            )));
        }
        files.insert(path, (meta.is_dir(), meta.len(), meta.modified()?));
    }
    Ok(files)
}

fn archive(root: &Path, files: &Inventory, zip: &mut ZipWriter<&mut fs::File>) -> io::Result<()> {
    for (path, &(directory, len, modified)) in files {
        let relative = path.strip_prefix(root).unwrap();
        let name = relative
            .to_str()
            .filter(|s| !s.contains(['\\', ':']) || cfg!(windows) && !s.contains(':'))
            .ok_or_else(|| invalid("Unsupported backup filename"))?
            .replace('\\', "/");
        if directory {
            zip.add_directory(name, SimpleFileOptions::default())?;
        } else {
            let meta = path.symlink_metadata()?;
            if !meta.is_file() || meta.len() != len || meta.modified()? != modified {
                return Err(invalid("Project changed during backup."));
            }
            let mut input = fs::File::open(path)?;
            zip.start_file(
                name,
                SimpleFileOptions::default().large_file(len >= u32::MAX as u64),
            )?;
            if io::copy(&mut input, zip)? != len {
                return Err(invalid("Project changed during backup."));
            }
        }
    }
    Ok(())
}

impl Project {
    pub fn backup(&self, base: &Path) -> io::Result<()> {
        let _lock = self.lock()?;
        let dir = base.join(self.id.to_string());
        fs::create_dir_all(&dir)?;
        if dir.canonicalize()?.starts_with(self.root().canonicalize()?) {
            return Err(invalid("Keep backups outside the project."));
        }
        let mut pending = tempfile::NamedTempFile::new_in(&dir)?;
        let mut zip = ZipWriter::new(pending.as_file_mut());
        // A sync client can replace earlier entries without taking the project lock.
        let before = inventory(self.root())?;
        archive(self.root(), &before, &mut zip)?;
        zip.finish()?.sync_all()?;
        self.publish_backup(&dir, pending, before)
    }

    fn publish_backup(
        &self,
        dir: &Path,
        pending: tempfile::NamedTempFile,
        before: Inventory,
    ) -> io::Result<()> {
        if inventory(self.root())? != before || Self::open(self.root())?.id != self.id {
            return Err(invalid("Project changed during backup."));
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        pending
            .persist_noclobber(dir.join(format!("lumen-{stamp}.zip")))
            .map_err(|e| e.error)?;
        let mut copies = Vec::new();
        for item in fs::read_dir(dir)? {
            let path = item?.path();
            if let Some(stamp) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix("lumen-"))
                .and_then(|s| s.strip_suffix(".zip"))
                .and_then(|s| s.parse::<u128>().ok())
            {
                copies.push((stamp, path));
            }
        }
        copies.sort_unstable();
        for (_, path) in copies.into_iter().rev().skip(7) {
            fs::remove_file(path)?
        }
        Ok(())
    }
}

#[test]
fn rolling_backups_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("backups");
    let p = Project::create(tmp.path(), "Draft", crate::Kind::Book, "One", None).unwrap();
    fs::write(p.root().join("notes.txt"), "private").unwrap();
    for _ in 0..8 {
        p.backup(&base).unwrap()
    }
    let copies = fs::read_dir(base.join(p.id.to_string()))
        .unwrap()
        .collect::<Vec<_>>();
    assert_eq!(copies.len(), 7);
    let restored = tmp.path().join("restored");
    zip::ZipArchive::new(fs::File::open(copies[0].as_ref().unwrap().path()).unwrap())
        .unwrap()
        .extract(&restored)
        .unwrap();
    let mut reopened = Project::open(&restored).unwrap();
    assert_eq!(reopened.id, p.id);
    assert!(reopened.writable());
    assert!(matches!(
        reopened.save_draft(0, "Restored text").unwrap(),
        crate::history::SaveOutcome::Saved
    ));
    assert_eq!(
        Project::open(&restored).unwrap().drafts[0].text,
        "Restored text"
    );
    assert_eq!(
        fs::read_to_string(restored.join("notes.txt")).unwrap(),
        "private"
    );
}

#[test]
fn sync_during_archive_preserves_previous_backups() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().join("backups");
    let p = Project::create(tmp.path(), "Draft", crate::Kind::Book, "One", None).unwrap();
    for _ in 0..7 {
        p.backup(&base).unwrap()
    }
    let dir = base.join(p.id.to_string());
    let before = inventory(&dir).unwrap();
    let _lock = p.lock().unwrap();
    let root = p.root();
    let snapshot = inventory(root).unwrap();
    let mut pending = tempfile::NamedTempFile::new_in(&dir).unwrap();
    let mut zip = ZipWriter::new(pending.as_file_mut());
    // Pause after copying the manifest. The sync client replaces it and the sheet.
    let file = root.join("Manuscript.json");
    let first = Inventory::from([(file.clone(), snapshot[&file])]);
    archive(root, &first, &mut zip).unwrap();
    let mut manifest: serde_json::Value =
        serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let id = uuid::Uuid::new_v4();
    manifest["chapters"][0]["sheets"][0]["file"] = id.to_string().into();
    fs::rename(
        &p.drafts[0].path,
        root.join("Sheets").join(format!("{id}.md")),
    )
    .unwrap();
    fs::write(&file, manifest.to_string()).unwrap();
    let mut remaining = inventory(root).unwrap();
    remaining.remove(&file);
    archive(root, &remaining, &mut zip).unwrap();
    zip.finish().unwrap();
    assert!(p.publish_backup(&dir, pending, snapshot).is_err());
    assert!(Project::open(p.root()).is_ok());
    assert_eq!(inventory(&dir).unwrap(), before);
}

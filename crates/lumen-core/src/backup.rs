use super::{Project, invalid};
use std::{fs, io, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

fn archive(root: &Path, dir: &Path, zip: &mut ZipWriter<&mut fs::File>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        let relative = path.strip_prefix(root).unwrap();
        let name = relative
            .to_str()
            .filter(|s| !s.contains(['\\', ':']) || cfg!(windows) && !s.contains(':'))
            .ok_or_else(|| invalid("Unsupported backup filename"))?
            .replace('\\', "/");
        if kind.is_dir() {
            zip.add_directory(name, SimpleFileOptions::default())?;
            archive(root, &path, zip)?;
        } else if kind.is_file() {
            let mut input = fs::File::open(&path)?;
            let before = input.metadata()?;
            zip.start_file(
                name,
                SimpleFileOptions::default().large_file(before.len() >= u32::MAX as u64),
            )?;
            if io::copy(&mut input, zip)? != before.len()
                || fs::metadata(&path)?.modified()? != before.modified()?
            {
                return Err(invalid("Project changed during backup."));
            }
        } else {
            return Err(invalid(format!(
                "Cannot back up link or special file {}",
                path.display()
            )));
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
        archive(self.root(), self.root(), &mut zip)?;
        zip.finish()?.sync_all()?;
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
    assert_eq!(Project::open(&restored).unwrap().id, p.id);
    assert_eq!(
        fs::read_to_string(restored.join("notes.txt")).unwrap(),
        "private"
    );
}

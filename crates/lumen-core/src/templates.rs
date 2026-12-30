use crate::{Kind, invalid, json, optional};
use serde::{Deserialize, Serialize};
use std::{fs, io, path::Path};
use tempfile::NamedTempFile;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub name: String,
    pub kind: Kind,
    pub outline: String,
    pub goal: Option<i64>,
}

pub fn load(dir: &Path) -> io::Result<Vec<Template>> {
    let text = optional(&dir.join("Templates.json"))?;
    json(text.as_deref().unwrap_or("[]"), "Templates.json")
}

pub fn save(dir: &Path, previous: &[Template], next: &[Template]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let guard = fs::File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("Templates.lock"))?;
    guard
        .try_lock()
        .map_err(|_| invalid("Another window is saving templates. Try again."))?;
    if load(dir)? != previous {
        return Err(invalid(
            "Templates changed on disk. Reopen New Project to refresh the list.",
        ));
    }
    let mut file = NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, next)?;
    file.as_file().sync_all()?;
    file.persist(dir.join("Templates.json"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_windows_cannot_erase_new_templates() {
        let dir = tempfile::tempdir().unwrap();
        let list = [Template {
            name: "Essay".into(),
            kind: Kind::BlogPost,
            outline: "Start\nConclusion".into(),
            goal: Some(500),
        }];
        save(dir.path(), &[], &list).unwrap();
        assert!(save(dir.path(), &[], &[]).is_err());
        assert!(load(dir.path()).unwrap() == list);
        save(dir.path(), &list, &[]).unwrap();
        assert!(load(dir.path()).unwrap().is_empty());
    }
}

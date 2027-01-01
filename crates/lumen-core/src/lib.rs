mod backup;
pub mod compile;
pub mod export;
pub mod format;
pub mod history;
pub mod prose;
mod publication;
pub mod revision;
mod storage;
pub mod templates;
pub use storage::research::{Source, SourceDetails};
pub use storage::{DraftEdit, OutlineTarget};

use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::Path,
};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    #[default]
    Book,
    BlogPost,
    YoutubeScript,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    sources: Option<Vec<Source>>,
    version: u32,
    id: Uuid,
    project_kind: Option<Kind>,
    #[serde(default)]
    writing_goal: Goal,
    title: String,
    chapters: Vec<Chapter>,
}

#[derive(Deserialize)]
struct Chapter {
    id: Uuid,
    title: String,
    sheets: Vec<Sheet>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sheet {
    id: Uuid,
    title: String,
    file: Uuid,
    #[serde(default)]
    writing_goal: Goal,
    status: Option<String>,
    publish_heading: Option<bool>,
    shot_notes: Option<String>,
    visuals: Option<Vec<Visual>>,
}

#[derive(Deserialize)]
struct Visual {
    #[serde(default)]
    name: String,
    id: Uuid,
    format: String,
}

impl Visual {
    fn path(&self, root: &Path) -> io::Result<std::path::PathBuf> {
        if !matches!(self.format.as_str(), "jpeg" | "png") {
            return Err(invalid("Unsupported reference image format"));
        }
        let folder = root.join("Visuals");
        let path = folder.join(format!(
            "{}.{}",
            self.id.to_string().to_uppercase(),
            self.format
        ));
        if !folder.symlink_metadata().is_ok_and(|m| m.is_dir())
            || !path.symlink_metadata().is_ok_and(|m| m.is_file())
        {
            return Err(invalid(format!(
                "Missing or invalid reference image: {}",
                path.display()
            )));
        }
        Ok(path)
    }
}

#[derive(Deserialize, PartialEq)]
pub struct Comment {
    #[serde(default)]
    pub highlighted: bool,
    #[serde(flatten)]
    metadata: serde_json::Map<String, serde_json::Value>,
    pub comment: String,
    pub anchor: Anchor,
}

#[derive(Deserialize, PartialEq)]
pub struct Anchor {
    #[serde(default, rename = "repeatedAtCapture")]
    repeated: bool,
    #[serde(flatten)]
    metadata: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "sheetID")]
    pub sheet_id: Uuid,
    pub before: String,
    pub quote: String,
    pub after: String,
}

impl Anchor {
    pub fn locate(&self, text: &str) -> Option<std::ops::Range<usize>> {
        let first = self.quote.chars().next()?;
        let mut offset = 0;
        let mut best = None;
        let mut high = 0;
        let mut tied = false;
        while let Some(relative) = text[offset..].find(&self.quote) {
            let start = offset + relative;
            // Overlapping quotations also count when deciding whether a match is unique.
            offset = start + first.len_utf8();
            let end = start + self.quote.len();
            let score = self
                .before
                .chars()
                .rev()
                .zip(text[..start].chars().rev())
                .take_while(|(a, b)| a == b)
                .count()
                + self
                    .after
                    .chars()
                    .zip(text[end..].chars())
                    .take_while(|(a, b)| a == b)
                    .count();
            if best.is_none() || score > high {
                best = Some(start..end);
                high = score;
                tied = false;
            } else if score == high {
                tied = true;
            }
        }
        let threshold = (self.before.chars().count() + self.after.chars().count()).min(6);
        best.filter(|_| !tied && (!self.repeated || high >= threshold))
    }
}

#[derive(Default, Deserialize)]
#[serde(transparent)]
pub struct Goal(Option<serde_json::Value>);

impl Goal {
    pub fn words(&self) -> Option<i64> {
        self.0.as_ref()?.get("words")?.as_i64().filter(|n| *n > 0)
    }

    pub fn deadline(&self) -> Option<String> {
        let d = &self.0.as_ref()?["deadline"];
        if d.is_null() {
            return None;
        }
        Some(format!(
            "{:04}-{:02}-{:02}",
            d["year"].as_i64()?,
            d["month"].as_i64()?,
            d["day"].as_i64()?
        ))
    }

    pub fn editable(&self) -> bool {
        self.0.is_none() || self.words().is_some()
    }
}

pub struct Draft {
    path: std::path::PathBuf,
    visuals: Vec<Visual>,
    pub chapter_id: Uuid,
    pub goal: Goal,
    pub words: usize,
    pub id: Uuid,
    pub file: Uuid,
    pub chapter: String,
    pub title: String,
    pub text: String,
    pub shot_notes: Option<String>,
    pub status: Option<String>,
    pub publish_heading: bool,
}

pub struct Project {
    pub sources: Vec<Source>,
    pub goal: Goal,
    root: std::path::PathBuf,
    marker: Option<std::path::PathBuf>,
    history: Option<history::History>,
    pub id: Uuid,
    pub title: String,
    pub kind: Kind,
    pub drafts: Vec<Draft>,
    pub comments: Vec<Comment>,
    pub outline: HashMap<String, String>,
    pub notes: HashMap<Uuid, String>,
}

fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn read(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", path.display())))
}

fn optional(path: &Path) -> io::Result<Option<String>> {
    match read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        result => result.map(Some),
    }
}

fn json<T: serde::de::DeserializeOwned>(text: &str, name: &str) -> io::Result<T> {
    serde_json::from_str(text).map_err(|e| invalid(format!("{name}: {e}")))
}

impl Project {
    pub fn open(root: &Path) -> io::Result<Self> {
        Self::open_inner(root, None)
    }

    pub fn open_with_history(root: &Path, local: &Path) -> io::Result<Self> {
        Self::open_inner(root, Some(local))
    }

    fn open_inner(root: &Path, local: Option<&Path>) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let text = read(&root.join("Manuscript.json"))?;
        Self::from_manifest(root, local, &text)
    }

    fn from_manifest(
        root: std::path::PathBuf,
        local: Option<&Path>,
        text: &str,
    ) -> io::Result<Self> {
        let manifest: Manifest = json(text, "Manuscript.json")?;
        let kind = manifest.project_kind.unwrap_or_default();
        let valid = match kind {
            Kind::Book => manifest.version == 1 && !manifest.chapters.is_empty(),
            _ => manifest.version == 2 && manifest.chapters.len() == 1,
        };
        if !valid {
            return Err(invalid("Unsupported project version or chapter structure"));
        }

        // UUID suffixes also work with legacy filenames and decomposed Unicode on macOS.
        if !root.join("Sheets").symlink_metadata()?.is_dir() {
            return Err(invalid("Invalid Sheets directory."));
        }
        let mut files = HashMap::new();
        for entry in fs::read_dir(root.join("Sheets"))? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".md")) else {
                continue;
            };
            let Ok(id) = Uuid::parse_str(stem.rsplit(" - ").next().unwrap()) else {
                continue;
            };
            if !entry.file_type()?.is_file() || files.insert(id, entry.path()).is_some() {
                return Err(invalid(format!("Invalid or duplicate sheet file {id}")));
            }
        }

        let marker = storage::desktop_marker(&root, manifest.id);
        let history = local
            .filter(|_| marker.is_some())
            .map(|path| history::History::open(path, &root, manifest.id))
            .transpose()?;
        let mut chapters = HashSet::new();
        let mut ids = HashSet::new();
        let mut used_files = HashSet::new();
        let mut drafts = Vec::new();
        let mut notes = HashMap::new();
        for chapter in manifest.chapters {
            if !chapters.insert(chapter.id) || chapter.sheets.is_empty() {
                return Err(invalid(format!(
                    "Duplicate or empty chapter {}",
                    chapter.title
                )));
            }
            let note = format!("Notes/{}.md", chapter.id.to_string().to_uppercase());
            if let Some(value) = optional(&root.join(note))? {
                notes.insert(chapter.id, value);
            }
            for item in chapter.sheets {
                if !ids.insert(item.id) {
                    return Err(invalid(format!("Duplicate sheet ID {}", item.id)));
                }
                if !used_files.insert(item.file) {
                    return Err(invalid("Reused backing file in manuscript."));
                }
                let path = files
                    .remove(&item.file)
                    .or_else(|| {
                        history.as_ref().map(|_| {
                            root.join("Sheets")
                                .join(format!("{}.md", item.file.to_string().to_uppercase()))
                        })
                    })
                    .ok_or_else(|| {
                        invalid(format!(
                            "Missing or reused sheet file for {} ({})",
                            item.title, item.file
                        ))
                    })?;
                let visuals = item.visuals.unwrap_or_default();
                for visual in &visuals {
                    visual.path(&root)?;
                }
                let text = match read(&path) {
                    Err(e) if e.kind() == io::ErrorKind::NotFound && history.is_some() => {
                        history.as_ref().unwrap().recover(item.id)?
                    }
                    result => result?,
                };
                drafts.push(Draft {
                    path,
                    visuals,
                    chapter_id: chapter.id,
                    goal: item.writing_goal,
                    words: text.split_whitespace().count(),
                    id: item.id,
                    file: item.file,
                    chapter: chapter.title.clone(),
                    title: item.title,
                    text,
                    shot_notes: item.shot_notes,
                    status: item.status,
                    publish_heading: item.publish_heading.unwrap_or_default(),
                });
            }
        }
        let outline = optional(&root.join("Outline.json"))?;
        let comments = optional(&root.join("Revision Notes.json"))?;
        let sources = manifest.sources.unwrap_or_default();
        let mut source_ids = HashSet::new();
        if sources.iter().any(|s| !source_ids.insert(s.id)) {
            return Err(invalid("Duplicate source ID"));
        }
        let mut project = Self {
            history,
            sources,
            root,
            marker,
            id: manifest.id,
            goal: manifest.writing_goal,
            title: manifest.title,
            kind,
            drafts,
            notes,
            outline: json(outline.as_deref().unwrap_or("{}"), "Outline.json")?,
            comments: json(comments.as_deref().unwrap_or("[]"), "Revision Notes.json")?,
        };
        project.initialize_history()?;
        Ok(project)
    }

    pub fn article(&self) -> Option<String> {
        if self.kind != Kind::BlogPost {
            return None;
        }
        let mut blocks = vec![format!("# {}", self.title)];
        for draft in &self.drafts {
            let body = prose::SOURCE.replace_all(&draft.text, "");
            if body.trim().is_empty() {
                continue;
            }
            if draft.publish_heading {
                blocks.push(format!("## {}", draft.title));
            }
            blocks.push(body.into_owned());
        }
        Some(blocks.join("\n\n") + "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(name: &str) -> Project {
        Project::open(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures")
                .join(name),
        )
        .unwrap()
    }

    #[test]
    fn reject_incomplete_projects_without_creating_files() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let manifest = root.join("Manuscript.json");
        let sheets = root.join("Sheets");
        fs::create_dir(&sheets).unwrap();
        let mut book: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/Book/Manuscript.json")).unwrap();
        for chapter in book["chapters"].as_array().unwrap() {
            let id = chapter["sheets"][0]["file"].as_str().unwrap();
            fs::write(sheets.join(format!("{id}.md")), "draft").unwrap();
        }
        let write = |value: &serde_json::Value| fs::write(&manifest, value.to_string()).unwrap();
        write(&book);
        let opened = Project::open(root).unwrap();
        assert!(opened.notes.is_empty() && opened.comments.is_empty() && opened.outline.is_empty());
        assert_eq!(fs::read_dir(root).unwrap().count(), 2);
        let mut bad = book.clone();
        bad["version"] = 99.into();
        write(&bad);
        assert!(Project::open(root).is_err());
        for key in ["file", "id"] {
            let mut bad = book.clone();
            bad["chapters"][1]["sheets"][0][key] = book["chapters"][0]["sheets"][0][key].clone();
            write(&bad);
            assert!(Project::open(root).is_err());
        }
        book["chapters"][0]["sheets"][0]["file"] = Uuid::nil().to_string().into();
        write(&book);
        assert!(Project::open(root).is_err());
        assert_eq!(fs::read_dir(&sheets).unwrap().count(), 2);
        assert_eq!(fs::read_to_string(&manifest).unwrap(), book.to_string());
        fs::write(&manifest, "{").unwrap();
        assert!(Project::open(root).is_err());
    }

    #[test]
    fn swift_samples() {
        let book = sample("Book");
        assert_eq!(book.kind, Kind::Book);
        assert_eq!(book.drafts[1].chapter, "Café by the quay");
        assert_eq!(book.outline["premise"], "A record in salt.");
        assert_eq!(book.notes.len(), 1);
        assert_eq!(book.comments[0].anchor.sheet_id, book.drafts[0].id);
        let anchor = &book.comments[0].anchor;
        let text = &book.drafts[0].text;
        let range = anchor.locate(text).unwrap();
        assert_eq!(range.start, text.rfind(&anchor.quote).unwrap());
        assert!(anchor.locate(&text.repeat(2)).is_none());
        let post = sample("Post");
        assert_eq!(
            post.article().unwrap(),
            include_str!("../../../fixtures/Post.md")
        );
        let script = sample("Script");
        assert_eq!(script.kind, Kind::YoutubeScript);
        assert!(script.drafts[1].text.is_empty());
        assert!(
            script.drafts[1]
                .shot_notes
                .as_ref()
                .unwrap()
                .contains("<close>")
        );
    }
}

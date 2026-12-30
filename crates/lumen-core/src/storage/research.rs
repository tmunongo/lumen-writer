use super::*;
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Deserialize, Serialize, PartialEq)]
pub struct SourceDetails {
    pub title: String,
    pub author: String,
    pub locator: String,
    pub url: String,
    pub excerpt: String,
}

#[derive(Deserialize, PartialEq)]
pub struct Source {
    pub id: Uuid,
    #[serde(flatten)]
    pub details: SourceDetails,
    uses: Vec<ChapterUse>,
}

#[derive(Deserialize, PartialEq)]
struct ChapterUse {
    chapter: Uuid,
    takeaway: String,
}

impl Source {
    pub fn takeaway(&self, chapter: Uuid) -> Option<&str> {
        self.uses
            .iter()
            .find(|u| u.chapter == chapter)
            .map(|u| u.takeaway.as_str())
    }

    pub fn attribution(&self) -> String {
        let d = &self.details;
        [&d.author, &d.title, &d.locator, &d.url]
            .into_iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

impl Project {
    fn research_chapter(&self, book: &Value, index: usize) -> io::Result<Uuid> {
        let draft = self.drafts.get(index).ok_or_else(stale)?;
        if self.kind != Kind::Book
            || !book["chapters"].as_array().is_some_and(|chapters| {
                chapters.iter().any(|c| {
                    matches_id(c, draft.chapter_id)
                        && c["sheets"]
                            .as_array()
                            .is_some_and(|s| s.iter().any(|v| matches_id(v, draft.id)))
                })
            })
        {
            return Err(stale());
        }
        Ok(draft.chapter_id)
    }

    pub fn save_note(&mut self, index: usize, text: &str) -> io::Result<()> {
        let _guard = self.lock()?;
        let (_, book) = self.current_manifest()?;
        let chapter = self.research_chapter(&book, index)?;
        let folder = self.root.join("Notes");
        if !folder.try_exists()? && self.notes.is_empty() {
            fs::create_dir(&folder)?;
        }
        if !folder.symlink_metadata()?.is_dir() {
            return Err(stale());
        }
        let path = folder.join(format!("{}.md", chapter.to_string().to_uppercase()));
        let mut pending = NamedTempFile::new_in(&folder)?;
        pending.write_all(text.as_bytes())?;
        pending.as_file().sync_all()?;
        if let Some(old) = self.notes.get(&chapter) {
            if !path.symlink_metadata()?.is_file() || read(&path)? != *old {
                return Err(invalid(
                    "Chapter notes changed on disk. Copy your edits before reopening.",
                ));
            }
            pending.persist(&path)?;
        } else {
            pending.persist_noclobber(&path)?;
        }
        self.notes.insert(chapter, text.into());
        Ok(())
    }

    pub fn source_for_marker(&self, marker: &str) -> Option<usize> {
        let captures = crate::prose::SOURCE.captures(marker)?;
        let id = Uuid::parse_str(&captures[2]).ok()?;
        self.sources.iter().position(|source| source.id == id)
    }

    pub fn source_marker(&self, source: usize) -> Option<String> {
        let id = self.sources.get(source)?.id;
        Some(format!(
            "[^{}-src-{}]",
            source + 1,
            id.to_string().to_uppercase()
        ))
    }

    pub fn keep_source(
        &mut self,
        draft: usize,
        source: Option<usize>,
        details: SourceDetails,
        takeaway: &str,
    ) -> io::Result<()> {
        if details.title.trim().is_empty()
            || (details.excerpt.trim().is_empty() && takeaway.trim().is_empty())
        {
            return Err(invalid(
                "Enter a title and either an excerpt or a takeaway.",
            ));
        }
        if !details.url.is_empty()
            && !url::Url::parse(&details.url)
                .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
        {
            return Err(invalid("Use an http or https address, or leave it blank."));
        }
        self.change_source(draft, source, Some((details, takeaway)))
    }

    pub fn detach_source(&mut self, draft: usize, source: usize) -> io::Result<()> {
        self.change_source(draft, Some(source), None)
    }

    fn change_source(
        &mut self,
        draft: usize,
        source: Option<usize>,
        edit: Option<(SourceDetails, &str)>,
    ) -> io::Result<()> {
        let _guard = self.lock()?;
        let (original, mut book) = self.current_manifest()?;
        let chapter = self.research_chapter(&book, draft)?;
        if book["sources"].is_null() {
            book["sources"] = json!([]);
        }
        let sources: Vec<Source> = serde_json::from_value(book["sources"].clone())?;
        if sources != self.sources {
            return Err(invalid(
                "Sources changed on disk. Copy your edits before reopening.",
            ));
        }
        let records = book["sources"].as_array_mut().ok_or_else(stale)?;
        let i = source.unwrap_or(records.len());
        if source.is_none() {
            records.push(json!({"id":id(),"uses":[]}));
        }
        let record = records.get_mut(i).ok_or_else(stale)?;
        let usage = sources
            .get(i)
            .and_then(|s| s.uses.iter().position(|u| u.chapter == chapter));
        // Keep unrelated Swift metadata and stable source numbers, even after detaching.
        if let Some((details, takeaway)) = edit {
            let Value::Object(fields) = serde_json::to_value(details)? else {
                return Err(stale());
            };
            record.as_object_mut().ok_or_else(stale)?.extend(fields);
            if let Some(j) = usage {
                record["uses"][j]["takeaway"] = takeaway.into();
            } else {
                record["uses"].as_array_mut().ok_or_else(stale)?.push(
                    json!({"chapter":chapter.to_string().to_uppercase(),"takeaway":takeaway}),
                );
            }
        } else {
            record["uses"]
                .as_array_mut()
                .ok_or_else(stale)?
                .remove(usage.ok_or_else(stale)?);
        }
        let sources = serde_json::from_value(book["sources"].clone())?;
        replace_manifest(&self.root, &original, &book)?;
        self.sources = sources;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn research_tracks_chapter_identity_and_ignores_stale_writes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Book", Kind::Book, "Coast", Some(100)).unwrap();
        let second = p.add_draft("Coast").unwrap();
        let a = p.drafts[0].chapter_id;
        let b = p.drafts[second].chapter_id;
        let mut stale = Project::open(p.root()).unwrap();
        p.save_note(0, "Private 🌊").unwrap();
        assert!(stale.save_note(0, "Do not replace").is_err());
        assert!(
            p.keep_source(0, None, SourceDetails::default(), "")
                .is_err()
        );
        let mut info = SourceDetails {
            title: "Atlas".into(),
            excerpt: "North wind".into(),
            url: "file:///local".into(),
            ..Default::default()
        };
        assert!(p.keep_source(0, None, info.clone(), "").is_err());
        info.url = "https://example.org/atlas".into();
        p.keep_source(0, None, info.clone(), "First").unwrap();
        assert!(stale.keep_source(0, None, info.clone(), "Lost").is_err());
        let marker = p.source_marker(0).unwrap();
        p.save_draft(0, &marker).unwrap();
        p.keep_source(second, Some(0), info, "Second").unwrap();
        let mut reopened = Project::open(p.root()).unwrap();
        assert_eq!(reopened.sources.len(), 1);
        assert_eq!(reopened.sources[0].takeaway(a), Some("First"));
        assert_eq!(reopened.sources[0].takeaway(b), Some("Second"));
        assert_eq!(reopened.notes[&a], "Private 🌊");
        assert!(!reopened.notes.contains_key(&b));
        reopened.detach_source(0, 0).unwrap();
        let p = Project::open(p.root()).unwrap();
        assert_eq!(p.sources[0].takeaway(a), None);
        assert_eq!(p.sources[0].takeaway(b), Some("Second"));
        assert_eq!(p.source_marker(0).unwrap(), marker);
        assert_eq!(p.drafts[0].text, marker);
        assert_eq!(p.goal.words(), Some(100));
    }
}

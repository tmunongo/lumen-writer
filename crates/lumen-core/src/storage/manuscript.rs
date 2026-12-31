use super::*;
use crate::{Draft, history::SaveOutcome, optional};

#[derive(Clone, Copy)]
pub enum OutlineTarget {
    Premise,
    Chapter,
    Sheet,
}

impl OutlineTarget {
    pub fn key(self, d: &Draft) -> String {
        match self {
            Self::Premise => "premise".into(),
            Self::Chapter => format!("chapter-{}", d.chapter_id.to_string().to_uppercase()),
            Self::Sheet => format!("sheet-{}", d.id.to_string().to_uppercase()),
        }
    }
}

impl Project {
    pub fn save_outline(
        &mut self,
        index: usize,
        target: OutlineTarget,
        text: &str,
    ) -> io::Result<()> {
        let _guard = self.lock()?;
        self.checked_outline()?;
        if self.kind != Kind::Book {
            return Err(stale());
        }
        let key = target.key(self.drafts.get(index).ok_or_else(stale)?);
        let path = self.root.join("Outline.json");
        let original = optional(&path)?;
        let mut notes: std::collections::HashMap<String, String> =
            json(original.as_deref().unwrap_or("{}"), "Outline.json")?;
        if notes.get(&key) != self.outline.get(&key) {
            return Err(invalid(
                "This outline entry changed elsewhere. Copy your edit before reopening.",
            ));
        }
        notes.insert(key.clone(), text.into());
        let mut pending = NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer_pretty(&mut pending, &notes)?;
        pending.as_file().sync_all()?;
        if let Some(old) = original {
            if !path.symlink_metadata()?.is_file() || read(&path)? != old {
                return Err(stale());
            }
            pending.persist(path)?;
        } else {
            pending.persist_noclobber(path)?;
        }
        self.outline.insert(key, text.into());
        Ok(())
    }

    pub fn split_sheet(&mut self, index: usize, offset: usize, title: &str) -> io::Result<usize> {
        let _guard = self.lock()?;
        let (original, mut book) = self.checked_outline()?;
        let d = self.drafts.get(index).ok_or_else(stale)?;
        if self.kind != Kind::Book || self.needs_review(index) || read(&d.path)? != d.text {
            return Err(stale());
        }
        let title = self.valid_title(title)?;
        let (head, tail) = d
            .text
            .split_at_checked(offset)
            .filter(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty())
            .ok_or_else(|| invalid("Place the caret between two passages."))?;
        if crate::prose::SOURCE
            .find_iter(&d.text)
            .any(|m| m.start() < offset && offset < m.end())
        {
            return Err(invalid("Place the caret outside the citation."));
        }
        let mut moved = Vec::new();
        for (i, note) in self.comments.iter().enumerate() {
            if note.anchor.sheet_id == d.id
                && let Some(range) = note.anchor.locate(&d.text)
            {
                if range.start >= offset {
                    moved.push(i);
                } else if range.end > offset {
                    return Err(invalid("Place the caret outside the commented passage."));
                }
            }
        }
        let sheets = book["chapters"]
            .as_array_mut()
            .ok_or_else(stale)?
            .iter_mut()
            .find(|c| matches_id(c, d.chapter_id))
            .ok_or_else(stale)?["sheets"]
            .as_array_mut()
            .ok_or_else(stale)?;
        let at = sheets
            .iter()
            .position(|s| matches_id(s, d.id))
            .ok_or_else(stale)?;
        let file = Uuid::new_v4();
        let sheet = Uuid::new_v4();
        sheets.insert(at + 1, sheet_entry(title, sheet, file));
        let path = self
            .root
            .join("Sheets")
            .join(format!("{}.md", file.to_string().to_uppercase()));
        if !path.parent().unwrap().symlink_metadata()?.is_dir() {
            return Err(stale());
        }
        // Publish the tail first. A crash can duplicate text but never discard the ending.
        create_file(&path, tail.as_bytes())?;
        replace_manifest(&self.root, &original, &book)?;
        let head = head.to_owned();
        self.drafts.insert(
            index + 1,
            Draft {
                path,
                visuals: Vec::new(),
                chapter_id: d.chapter_id,
                id: sheet,
                file,
                chapter: d.chapter.clone(),
                title: title.into(),
                text: tail.into(),
                words: tail.split_whitespace().count(),
                goal: Default::default(),
                shot_notes: None,
                publish_heading: false,
            },
        );
        match self.save_locked(index, &head) {
            Ok(SaveOutcome::Saved) => {
                if !moved.is_empty() {
                    self.change_comments_locked(|_, records| {
                        for i in moved {
                            records[i]["anchor"]["sheetID"] = json!(sheet);
                            records[i]["anchor"]["backingID"] = json!(file);
                        }
                        Ok(())
                    })
                    .map_err(|e| {
                        invalid(format!(
                            "Sheet split saved. Review comments before continuing. {e}"
                        ))
                    })?;
                }
                Ok(index + 1)
            }
            _ => Err(invalid(
                "The new sheet was saved. Reopen the project and review both sheets before splitting again.",
            )),
        }
    }

    pub(super) fn move_sheet(
        &mut self,
        index: usize,
        to: usize,
        original: &str,
        mut book: Value,
    ) -> io::Result<usize> {
        let d = &self.drafts[index];
        let target = self.drafts.get(to).ok_or_else(stale)?;
        let chapters = book["chapters"].as_array_mut().ok_or_else(stale)?;
        let source = chapters
            .iter_mut()
            .find(|c| matches_id(c, d.chapter_id))
            .ok_or_else(stale)?["sheets"]
            .as_array_mut()
            .ok_or_else(stale)?;
        if source.len() == 1 || d.chapter_id == target.chapter_id {
            return Err(invalid("Keep at least one sheet in each chapter."));
        }
        let at = source
            .iter()
            .position(|s| matches_id(s, d.id))
            .ok_or_else(stale)?;
        let item = source.remove(at);
        chapters
            .iter_mut()
            .find(|c| matches_id(c, target.chapter_id))
            .ok_or_else(stale)?["sheets"]
            .as_array_mut()
            .ok_or_else(stale)?
            .push(item);
        let (id, title) = (target.chapter_id, target.chapter.clone());
        replace_manifest(&self.root, original, &book)?;
        let mut moved = self.drafts.remove(index);
        moved.chapter_id = id;
        moved.chapter = title;
        let at = self
            .drafts
            .iter()
            .rposition(|d| d.chapter_id == id)
            .unwrap()
            + 1;
        self.drafts.insert(at, moved);
        Ok(at)
    }
}

impl Draft {
    pub fn image_names(&self) -> impl Iterator<Item = &str> {
        self.visuals.iter().map(|v| v.name.as_str())
    }
}

impl Project {
    pub fn attach_image(&mut self, index: usize, path: &Path) -> io::Result<()> {
        let _guard = self.lock()?;
        let (original, mut book) = self.checked_outline()?;
        let d = self.drafts.get(index).ok_or_else(stale)?;
        if self.kind != Kind::YoutubeScript {
            return Err(stale());
        }
        let bytes = fs::read(path)?;
        let format = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            "png"
        } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            "jpeg"
        } else {
            return Err(invalid("Choose a PNG or JPEG image."));
        };
        let name = path
            .file_name()
            .ok_or_else(stale)?
            .to_string_lossy()
            .into_owned();
        let id = Uuid::new_v4();
        let sheet = sheet_mut(&mut book, d.id)?;
        if sheet["visuals"].is_null() {
            sheet["visuals"] = json!([]);
        }
        let list = sheet["visuals"].as_array_mut().ok_or_else(stale)?;
        if list.len() != d.visuals.len()
            || list
                .iter()
                .zip(&d.visuals)
                .any(|(a, b)| !matches_id(a, b.id))
        {
            return Err(stale());
        }
        list.push(json!({"id":id,"format":format,"name":name}));
        let folder = self.root.join("Visuals");
        if !folder.try_exists()? {
            fs::create_dir(&folder)?;
        }
        if !folder.symlink_metadata()?.is_dir() {
            return Err(stale());
        }
        create_file(
            &folder.join(format!("{}.{format}", id.to_string().to_uppercase())),
            &bytes,
        )?;
        replace_manifest(&self.root, &original, &book)?;
        self.drafts[index].visuals.push(crate::Visual {
            name,
            id,
            format: format.into(),
        });
        Ok(())
    }

    pub fn detach_image(&mut self, index: usize, image: usize) -> io::Result<()> {
        let _guard = self.lock()?;
        let (original, mut book) = self.checked_outline()?;
        let d = self.drafts.get(index).ok_or_else(stale)?;
        let list = sheet_mut(&mut book, d.id)?["visuals"]
            .as_array_mut()
            .ok_or_else(stale)?;
        if self.kind != Kind::YoutubeScript
            || !matches_id(
                list.get(image).ok_or_else(stale)?,
                d.visuals.get(image).ok_or_else(stale)?.id,
            )
        {
            return Err(stale());
        }
        list.remove(image);
        replace_manifest(&self.root, &original, &book)?;
        self.drafts[index].visuals.remove(image);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn split_then_move_keeps_the_text_comments_outline_and_history() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Tide", Kind::Book, "A\nB", None).unwrap();
        let local = tmp.path().join("local");
        p.enable_history(&local).unwrap();
        let text = "🌊 First.\nSecond.";
        p.save_draft(0, text).unwrap();
        p.checkpoint(0, "Session").unwrap();
        let at = text.find("Second").unwrap();
        p.add_comment(0, at..text.len(), "Check").unwrap();
        assert!(p.split_sheet(0, 2, "Invalid").is_err());
        assert!(p.split_sheet(0, at + 1, "Invalid").is_err());
        assert_eq!(p.split_sheet(0, at, "Next").unwrap(), 1);
        assert_eq!(p.drafts[0].text.clone() + &p.drafts[1].text, text);
        p.save_outline(1, OutlineTarget::Sheet, "Keep").unwrap();
        p.edit_draft(1, DraftEdit::RenameSheet("End")).unwrap();
        assert_eq!(p.edit_draft(1, DraftEdit::MoveSheet(2)).unwrap(), 2);
        assert!(p.edit_draft(0, DraftEdit::MoveSheet(2)).is_err());
        let p = Project::open_with_history(p.root(), &local).unwrap();
        assert!(!p.needs_review(0));
        assert_eq!(p.drafts[2].chapter, "B");
        assert_eq!(p.drafts[2].title, "End");
        assert_eq!(p.comments[0].anchor.sheet_id, p.drafts[2].id);
        assert_eq!(p.outline[&OutlineTarget::Sheet.key(&p.drafts[2])], "Keep");
        assert_eq!(p.drafts[2].text, "Second.");
    }
    #[test]
    fn outline_edits_preserve_unrelated_entries_and_reject_competing_changes() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Tide", Kind::Book, "A", None).unwrap();
        let mut other = Project::open(p.root()).unwrap();
        p.save_outline(0, OutlineTarget::Premise, "Private")
            .unwrap();
        other
            .save_outline(0, OutlineTarget::Chapter, "Plan")
            .unwrap();
        assert!(
            other
                .save_outline(0, OutlineTarget::Premise, "Overwrite")
                .is_err()
        );
        let p = Project::open(p.root()).unwrap();
        assert_eq!(p.outline["premise"], "Private");
        assert_eq!(p.outline.len(), 2);
        assert!(!p.publication(None).unwrap().contains("Private"));
    }
    #[test]
    fn headline_markdown_and_script_images_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Post", Kind::BlogPost, "A", None).unwrap();
        p.import_draft("Body", "**Hello**").unwrap();
        p.edit_draft(0, DraftEdit::Headline("New headline"))
            .unwrap();
        assert_eq!(
            Project::open(p.root()).unwrap().article().unwrap(),
            "# New headline\n\n**Hello**\n"
        );
        let mut p = Project::create(tmp.path(), "Video", Kind::YoutubeScript, "A", None).unwrap();
        let image = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/lumen-icon.png");
        assert!(
            p.attach_image(0, &p.root().join("Manuscript.json"))
                .is_err()
        );
        p.attach_image(0, &image).unwrap();
        let mut p = Project::open(p.root()).unwrap();
        assert!(p.shooting_copy().unwrap().contains("data:image/png"));
        assert!(p.publication(None).unwrap().is_empty());
        p.detach_image(0, 0).unwrap();
        assert!(
            !Project::open(p.root())
                .unwrap()
                .shooting_copy()
                .unwrap()
                .contains("data:image/png")
        );
    }
}

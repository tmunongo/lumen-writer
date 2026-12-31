use super::*;
use crate::{Comment, optional};
use std::ops::Range;

impl Project {
    pub fn annotation_at(&self, index: usize, text: &str, range: Range<usize>) -> Option<usize> {
        let sheet = self.drafts.get(index)?.id;
        let quote = text.get(range.clone())?;
        self.comments.iter().position(|n| {
            n.anchor.sheet_id == sheet
                && n.anchor.quote == quote
                && n.anchor.locate(text).as_ref() == Some(&range)
        })
    }

    pub fn add_comment(
        &mut self,
        index: usize,
        range: Range<usize>,
        message: &str,
    ) -> io::Result<()> {
        self.annotate(index, range, Some(comment_text(message)?))
    }

    pub fn toggle_highlight(&mut self, index: usize, range: Range<usize>) -> io::Result<()> {
        self.annotate(index, range, None)
    }

    fn annotate(
        &mut self,
        index: usize,
        range: Range<usize>,
        message: Option<&str>,
    ) -> io::Result<()> {
        self.change_comments(|project, records| {
            let draft = project.drafts.get(index).ok_or_else(stale)?;
            let text = &draft.text;
            let quote = text.get(range.clone()).filter(|s| !s.trim().is_empty())
                .ok_or_else(|| invalid("Select a passage first."))?;
            if project.needs_review(index) || read(&draft.path)? != *text {
                return Err(stale());
            }
            if let Some(i) = project.annotation_at(index, text, range.clone()) {
                let note = &project.comments[i];
                if let Some(message) = message {
                    if !note.comment.is_empty() {
                        return Err(invalid("Edit the existing comment on this passage."));
                    }
                    records[i]["comment"] = message.into();
                } else if note.highlighted && note.comment.is_empty() {
                    records.remove(i);
                } else {
                    records[i]["highlighted"] = (!note.highlighted).into();
                }
                return Ok(());
            }
            let before = &text[..range.start];
            let start = before.char_indices().rev().nth(47).map_or(0, |(i,_)|i);
            records.push(json!({
                "id": id(), "comment": message.unwrap_or_default(), "highlighted":message.is_none(), "originalChapter": draft.chapter,
                "anchor": {
                    "sheetID":draft.id, "backingID":draft.file, "quote":quote,
                    "before": &before[start..], "after":text[range.end..].chars().take(48).collect::<String>(),
                    "repeatedAtCapture":text.find(quote) != text.rfind(quote)
                }
            }));
            Ok(())
        })
    }

    pub fn edit_comment(&mut self, index: usize, message: Option<&str>) -> io::Result<()> {
        self.change_comments(|project, records| {
            let record = records.get_mut(index).ok_or_else(stale)?;
            if let Some(text) = message {
                record["comment"] = comment_text(text)?.into();
            } else if project.comments[index].highlighted
                && !project.comments[index].comment.is_empty()
            {
                record["comment"] = "".into();
            } else {
                records.remove(index);
            }
            Ok(())
        })
    }

    fn change_comments(
        &mut self,
        edit: impl FnOnce(&Self, &mut Vec<Value>) -> io::Result<()>,
    ) -> io::Result<()> {
        let _guard = self.lock()?;
        self.checked_outline()?;
        self.change_comments_locked(edit)
    }

    pub(super) fn change_comments_locked(
        &mut self,
        edit: impl FnOnce(&Self, &mut Vec<Value>) -> io::Result<()>,
    ) -> io::Result<()> {
        let path = self.root.join("Revision Notes.json");
        let original = optional(&path)?;
        let mut records: Value = serde_json::from_str(original.as_deref().unwrap_or("[]"))?;
        if serde_json::from_value::<Vec<Comment>>(records.clone())? != self.comments {
            return Err(invalid(
                "Comments changed on disk. Copy your edits before reopening.",
            ));
        }
        edit(self, records.as_array_mut().ok_or_else(stale)?)?;
        let mut pending = NamedTempFile::new_in(&self.root)?;
        serde_json::to_writer_pretty(&mut pending, &records)?;
        pending.as_file().sync_all()?;
        let comments = serde_json::from_value(records)?;
        if let Some(original) = original {
            if !path.symlink_metadata()?.is_file() || read(&path)? != original {
                return Err(stale());
            }
            pending.persist(&path)?;
        } else {
            pending.persist_noclobber(&path)?;
        }
        self.comments = comments;
        Ok(())
    }
}

fn comment_text(text: &str) -> io::Result<&str> {
    if text.trim().is_empty() {
        return Err(invalid("Enter a comment."));
    }
    Ok(text.trim())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn comments_follow_passages_and_refuse_stale_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Book", Kind::Book, "Start", None).unwrap();
        let text = "🌊 dawn at sea, dusk at sea";
        p.save_draft(0, text).unwrap();
        assert!(p.add_comment(0, 1..3, "bad").is_err());
        let start = text.rfind("sea").unwrap();
        p.add_comment(0, start..text.len(), "Why?").unwrap();
        let mut other = Project::open(p.root()).unwrap();
        let anchor = &other.comments[0].anchor;
        assert_eq!(anchor.locate(text), Some(start..text.len()));
        assert_eq!(anchor.locate("dusk at sea!"), Some(8..11));
        assert_eq!(anchor.locate("sea"), None);
        p.edit_comment(0, Some("When?")).unwrap();
        assert!(other.edit_comment(0, None).is_err());
        assert_eq!(
            Project::open(p.root()).unwrap().comments[0].comment,
            "When?"
        );
        p.edit_comment(0, None).unwrap();
        assert!(Project::open(p.root()).unwrap().comments.is_empty());
    }

    #[test]
    fn short_form_research_is_shared_across_drafts_and_private() {
        for kind in [Kind::BlogPost, Kind::YoutubeScript] {
            let tmp = tempfile::tempdir().unwrap();
            let mut p = Project::create(tmp.path(), "Short", kind, "A\nB", None).unwrap();
            p.save_note(0, "Secret").unwrap();
            p.keep_source(
                0,
                None,
                crate::SourceDetails {
                    title: "Atlas".into(),
                    ..Default::default()
                },
                "Secret",
            )
            .unwrap();
            let marker = p.source_marker(0).unwrap();
            p.save_draft(0, &format!("Sea{marker}")).unwrap();
            p.save_draft(1, &marker).unwrap();
            p.add_comment(0, 0..3, "Secret").unwrap();
            let p = Project::open(p.root()).unwrap();
            let chapter = p.drafts[1].chapter_id;
            assert_eq!(p.notes[&chapter], "Secret");
            assert_eq!(p.sources[0].takeaway(chapter), Some("Secret"));
            assert_eq!(p.comments.len(), 1);
            if kind == Kind::YoutubeScript {
                let copy = p.shooting_copy().unwrap();
                assert!(
                    !copy.contains("Secret") && !copy.contains(&marker) && !copy.contains("Atlas")
                );
            }
            assert_eq!(
                p.references(&p.drafts[0].text).next(),
                Some((0, 3..3 + marker.len()))
            );
            assert_eq!(
                p.publication(None).unwrap(),
                if kind == Kind::BlogPost {
                    "# Short\n\nSea\n"
                } else {
                    "Sea"
                }
            );
        }
    }
}

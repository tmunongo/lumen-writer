use super::{Kind, Project, Source, invalid, io, prose::SOURCE};
use uuid::Uuid;

pub(crate) fn spoken(text: &str) -> String {
    SOURCE
        .replace_all(text, "")
        .split('\n')
        .map(|line| {
            markdown::to_mdast(line, &markdown::ParseOptions::default())
                .map_or_else(|_| line.to_owned(), |node| node.to_string())
        })
        .collect::<Vec<_>>()
        .join("\n")
}

impl Project {
    /// Produce the public text in manuscript order. A draft index limits a book to its chapter.
    pub fn publication(&self, chapter: Option<usize>) -> io::Result<String> {
        if let Some(article) = self.article() {
            return Ok(article);
        }
        if self.kind == Kind::YoutubeScript {
            return Ok(self
                .drafts
                .iter()
                .map(|d| spoken(&d.text))
                .filter(|s| !s.trim().is_empty())
                .collect::<Vec<_>>()
                .join("\n\n"));
        }
        let mut blocks = Vec::new();
        let selected = match chapter {
            Some(index) => Some(
                self.drafts
                    .get(index)
                    .ok_or_else(|| invalid("No such chapter"))?
                    .chapter_id,
            ),
            None => {
                blocks.push(format!("# {}", self.title));
                None
            }
        };
        let mut cited: Vec<&Source> = Vec::new();
        let heading = if selected.is_some() { "#" } else { "##" };
        for drafts in self.drafts.chunk_by(|a, b| a.chapter_id == b.chapter_id) {
            let first = &drafts[0];
            if selected.is_some_and(|id| id != first.chapter_id) {
                continue;
            }
            blocks.push(format!("{heading} {}", first.chapter));
            for draft in drafts {
                if drafts.len() > 1 {
                    blocks.push(format!("{heading}# {}", draft.title));
                }
                let mut body = String::new();
                let mut start = 0;
                for marker in SOURCE.captures_iter(&draft.text) {
                    let full = marker.get(0).unwrap();
                    let source = Uuid::parse_str(&marker[2])
                        .ok()
                        .and_then(|id| self.sources.iter().find(|s| s.id == id))
                        .ok_or_else(|| {
                            invalid(format!(
                                "Missing source in “{}”. Restore it or remove the citation.",
                                draft.chapter
                            ))
                        })?;
                    let number = cited
                        .iter()
                        .position(|s| s.id == source.id)
                        .map(|i| i + 1)
                        .unwrap_or_else(|| {
                            cited.push(source);
                            cited.len()
                        });
                    body.push_str(&draft.text[start..full.start()]);
                    body.push_str(&format!("[^lumen-{number}]"));
                    start = full.end();
                }
                body.push_str(&draft.text[start..]);
                blocks.push(body);
            }
        }
        for (i, source) in cited.iter().enumerate() {
            let credit = source.attribution().replace(['\r', '\n'], " ");
            blocks.push(format!("[^lumen-{}]: {credit}", i + 1));
        }
        Ok(blocks.join("\n\n") + "\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn publications_match_swift_and_keep_private_material_out() {
        for (kind, expected) in [
            ("Book", include_str!("../../../fixtures/Book.md")),
            ("Post", include_str!("../../../fixtures/Post.md")),
            ("Script", include_str!("../../../fixtures/Script.txt")),
        ] {
            let mut project = Project::open(
                &Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures")
                    .join(kind),
            )
            .unwrap();
            assert_eq!(project.publication(None).unwrap(), expected);
            if project.kind == Kind::Book {
                let chapter = project.publication(Some(1)).unwrap();
                assert!(chapter.starts_with("# Café by the quay\n\nAcross"));
                assert!(!chapter.contains("seawall"));
                assert!(chapter.contains("[^lumen-1]: A. Bell"));
                project.sources.clear();
                assert!(project.publication(None).is_err());
            }
        }
    }
}

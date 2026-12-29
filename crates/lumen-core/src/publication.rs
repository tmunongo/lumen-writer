use super::{Kind, Project, io, prose::SOURCE};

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
        Ok(self.compile(&Default::default(), chapter)?.markdown)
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

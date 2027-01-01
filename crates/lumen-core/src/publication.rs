use super::{Kind, Project, io, prose::SOURCE};

pub(crate) fn spoken(text: &str) -> String {
    use markdown::mdast::Node;

    fn append(node: &Node, output: &mut String) {
        if let Some(children) = node.children() {
            // Markdown drops blank lines between blocks but retains their source positions.
            let root = matches!(node, Node::Root(_));
            let mut previous = root.then_some(1);
            for child in children {
                if let Some(pos) = child.position() {
                    if let Some(end) = previous {
                        output.extend((end..pos.start.line).map(|_| '\n'));
                    }
                    previous = Some(pos.end.line);
                }
                append(child, output);
            }
            if root && let (Some(end), Some(pos)) = (previous, node.position()) {
                output.extend((end..pos.end.line).map(|_| '\n'));
            }
        } else if matches!(node, Node::Break(_)) {
            output.push('\n');
        } else {
            output.push_str(&node.to_string());
        }
    }

    let text = SOURCE.replace_all(text, "");
    let Ok(root) = markdown::to_mdast(&text, &markdown::ParseOptions::default()) else {
        return text.into_owned();
    };
    let mut output = String::new();
    append(&root, &mut output);
    output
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

impl crate::Draft {
    pub fn reading_text(&self) -> String {
        spoken(&self.text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn narration_keeps_breaks_and_parses_across_lines() {
        assert_eq!(spoken("\nOne\n\nTwo\n"), "\nOne\n\nTwo\n");
        assert_eq!(
            spoken("**At the\nquay**  \nnow.\n\n- One\n- Two"),
            "At the\nquay\nnow.\n\nOne\nTwo"
        );
        assert_eq!(
            spoken("[See this][ref]\n\n[ref]: https://example.org"),
            "See this\n\n"
        );
    }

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

use regex::Regex;
use std::{ops::Range, sync::LazyLock};

#[derive(Debug, PartialEq)]
pub enum Style {
    Bold,
    Italic,
    Syntax,
    Bullet,
    Quote,
    Source(String),
}

pub fn search_pattern(query: &str, regex: bool) -> std::io::Result<Regex> {
    Regex::new(&if regex {
        query.to_owned()
    } else {
        regex::escape(query)
    })
    .map_err(std::io::Error::other)
}

pub fn find(text: &str, query: &str) -> Option<Range<usize>> {
    if query.is_empty() {
        return None;
    }
    regex::RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()
        .ok()?
        .find(text)
        .map(|m| m.range())
}

pub(crate) static SOURCE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[\^(?:([1-9][0-9]*)-)?src-([0-9a-fA-F-]{36})\]").unwrap());

// All spans address the original UTF-8 Markdown, including hidden punctuation.
pub fn spans(text: &str) -> Vec<(Range<usize>, Style)> {
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"\*\*([^\r\n]+?)\*\*|\b_([^\r\n]+?)_\b|\*([^*\s][^*\r\n]*)\*").unwrap()
    });
    let mut spans = Vec::new();
    for capture in crate::format::BLOCK.captures_iter(text) {
        let prefix = capture.get(1).unwrap();
        match prefix.as_str() {
            "> " => spans.push((prefix.range(), Style::Quote)),
            "- " | "* " | "+ " => spans.push((prefix.range(), Style::Bullet)),
            _ => {
                spans.push((prefix.range(), Style::Syntax));
                if let Some(body) = capture.get(2).filter(|m| !m.is_empty()) {
                    spans.push((body.range(), Style::Bold));
                }
            }
        }
    }
    for capture in INLINE.captures_iter(text) {
        let full = capture.get(0).unwrap().range();
        let body = capture
            .get(1)
            .or(capture.get(2))
            .or(capture.get(3))
            .unwrap()
            .range();
        spans.push((full.start..body.start, Style::Syntax));
        let style = if capture.get(1).is_some() {
            Style::Bold
        } else {
            Style::Italic
        };
        spans.push((body.clone(), style));
        spans.push((body.end..full.end, Style::Syntax));
    }
    // Citations can appear inside emphasis.
    for capture in SOURCE.captures_iter(text) {
        if uuid::Uuid::parse_str(&capture[2]).is_ok() {
            spans.push((
                capture.get(0).unwrap().range(),
                Style::Source(capture.get(1).map_or("source", |m| m.as_str()).into()),
            ));
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn emphasized_list_items_keep_their_citations() {
        let text = "* **Tide[^3-src-CE620E3D-8BE7-4405-883A-02F986BE0E2B]**";
        let runs = spans(text);
        assert!(runs.contains(&(0..2, Style::Bullet)));
        assert!(runs.contains(&(4..text.len() - 2, Style::Bold)));
        assert!(runs.contains(&(8..text.len() - 2, Style::Source("3".into()))));
    }

    #[test]
    fn formatter_and_spans_agree_on_literal_punctuation() {
        use crate::format::Format;
        for (format, text, style) in [
            (Format::Bold, "a*b", Style::Bold),
            (Format::Italic, "a_b", Style::Italic),
        ] {
            let edit = format.edit(text, 0..3).unwrap();
            assert!(spans(&edit.replacement).contains(&(edit.selection, style)));
        }
        assert!(spans("snake_case_word").is_empty());
        assert!(spans("_a_b_").contains(&(1..4, Style::Italic)));
    }

    #[test]
    fn markup_uses_source_bytes() {
        let text = "## 🌊\r\n**e\u{301}** _水_ snake_case_word [^3-src-CE620E3D-8BE7-4405-883A-02F986BE0E2B]";
        let visible: Vec<_> = spans(text)
            .into_iter()
            .filter(|(_, s)| *s != Style::Syntax)
            .map(|(r, s)| (&text[r], s))
            .collect();
        assert_eq!(
            &visible[..3],
            &[
                ("🌊", Style::Bold),
                ("e\u{301}", Style::Bold),
                ("水", Style::Italic)
            ]
        );
        assert_eq!(visible[3].1, Style::Source("3".into()));
    }
}

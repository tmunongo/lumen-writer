use regex::Regex;
use std::{ops::Range, sync::LazyLock};

#[derive(Debug, PartialEq)]
pub enum Style {
    Bold,
    Italic,
    Syntax,
    Source(String),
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

// All spans address the original UTF-8 Markdown, including hidden punctuation.
pub fn spans(text: &str) -> Vec<(Range<usize>, Style)> {
    static HEAD: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?m)^(#{1,6} )([^\r\n]+)").unwrap());
    static INLINE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
        r"\[\^(?:([1-9][0-9]*)-)?src-([0-9a-fA-F-]{36})\]|\*\*([^*\r\n]+)\*\*|_([^_\r\n]+)_|\*([^*\r\n]+)\*"
    ).unwrap()
    });
    let mut spans = Vec::new();
    for capture in HEAD.captures_iter(text) {
        spans.push((capture.get(1).unwrap().range(), Style::Syntax));
        spans.push((capture.get(2).unwrap().range(), Style::Bold));
    }
    for capture in INLINE.captures_iter(text) {
        let full = capture.get(0).unwrap().range();
        if let Some(id) = capture.get(2) {
            if uuid::Uuid::parse_str(id.as_str()).is_ok() {
                spans.push((
                    full,
                    Style::Source(capture.get(1).map_or("source", |m| m.as_str()).into()),
                ));
            }
            continue;
        }
        if capture.get(4).is_some()
            && (text[..full.start].ends_with(char::is_alphanumeric)
                || text[full.end..].starts_with(char::is_alphanumeric))
        {
            continue;
        }
        let body = capture
            .get(3)
            .or(capture.get(4))
            .or(capture.get(5))
            .unwrap()
            .range();
        spans.push((full.start..body.start, Style::Syntax));
        let style = if capture.get(3).is_some() {
            Style::Bold
        } else {
            Style::Italic
        };
        spans.push((body.clone(), style));
        spans.push((body.end..full.end, Style::Syntax));
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;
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

use regex::Regex;
use std::{ops::Range, sync::LazyLock};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Format {
    Bold,
    Italic,
    Body,
    Heading,
    Subheading,
    Quote,
    Bullet,
}

pub struct Edit {
    pub range: Range<usize>,
    pub replacement: String,
    pub selection: Range<usize>,
}

pub(crate) static BLOCK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^((?:#{1,6}|>|[-*+]) )([^\r\n]*)").unwrap());

fn prefix(line: &str) -> &str {
    BLOCK
        .captures(line)
        .map_or("", |m| m.get(1).unwrap().as_str())
}

fn line_range(text: &str, selection: &Range<usize>) -> Range<usize> {
    let start = text[..selection.start].rfind('\n').map_or(0, |i| i + 1);
    // A selection ending at the next line's start doesn't include that line.
    let end = if text[selection.clone()].ends_with('\n') {
        selection.end - 1
    } else {
        selection.end
            + text[selection.end..]
                .find('\n')
                .unwrap_or(text.len() - selection.end)
    };
    start..end
}

pub fn bullet_return(text: &str, caret: usize) -> Option<Edit> {
    if !text.is_char_boundary(caret) {
        return None;
    }
    let line = line_range(text, &(caret..caret));
    let marker = prefix(&text[line.clone()]);
    if !matches!(marker, "- " | "+ " | "* ") || caret < line.start + marker.len() {
        return None;
    }
    if text[line.start + marker.len()..line.end].trim().is_empty() {
        return Format::Body.edit(text, caret..caret);
    }
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let replacement = format!("{newline}{marker}");
    let next = caret + replacement.len();
    Some(Edit {
        range: caret..caret,
        replacement,
        selection: next..next,
    })
}

impl Format {
    pub fn inline(self) -> bool {
        matches!(self, Self::Bold | Self::Italic)
    }

    fn marker(self) -> &'static str {
        match self {
            Self::Bold => "**",
            Self::Italic => "*",
            Self::Body => "",
            Self::Heading => "# ",
            Self::Subheading => "## ",
            Self::Quote => "> ",
            Self::Bullet => "- ",
        }
    }

    pub fn active(self, text: &str, range: Range<usize>) -> bool {
        let Some(body) = text.get(range.clone()) else {
            return false;
        };
        if self.inline() {
            let Some(before) = text[..range.start].strip_suffix(self.marker()) else {
                return false;
            };
            let Some(after) = text[range.end..].strip_prefix(self.marker()) else {
                return false;
            };
            return !body.is_empty()
                && (self != Self::Italic
                    || (!before.ends_with('*')
                        && !after.starts_with('*')
                        && !body.starts_with('*')
                        && !body.ends_with('*')));
        }
        text[line_range(text, &range)].split('\n').all(|line| {
            let mark = prefix(line);
            if self == Self::Bullet {
                matches!(mark, "- " | "* " | "+ ")
            } else {
                self.marker() == mark
            }
        })
    }

    /// Apply one undoable edit. Positions are UTF-8 byte offsets in the original Markdown.
    pub fn edit(self, text: &str, selection: Range<usize>) -> Option<Edit> {
        let selected = text.get(selection.clone())?;
        if self.inline() && selected.trim().is_empty() {
            return None;
        }
        let Range { start, end } = line_range(text, &selection);
        let mut lines = Vec::new();
        let mut offset = start;
        for line in text[start..end].split('\n') {
            let len = line.strip_suffix('\r').unwrap_or(line).len();
            let point = |at: usize| at.saturating_sub(offset).min(len);
            let mut range = point(selection.start)..point(selection.end);
            let mark = prefix(line);
            let mut wrapped = false;
            if self.inline() {
                range.start = range.start.max(mark.len()).min(range.end);
                let part = &line[range.clone()];
                if !part.trim().is_empty() {
                    range.start += part.len() - part.trim_start().len();
                    range.end = range.start + part.trim().len();
                    // Across paragraphs, a selection can include just one of the two delimiters.
                    let marker = self.marker();
                    let a = if line[..range.start].ends_with(marker) {
                        Some(range.start)
                    } else {
                        line[range.start..]
                            .starts_with(marker)
                            .then_some(range.start + marker.len())
                    };
                    let b = if line[range.end..].starts_with(marker) {
                        Some(range.end)
                    } else {
                        line[..range.end].strip_suffix(marker).map(str::len)
                    };
                    if let (Some(a), Some(b)) = (a, b)
                        && a < b
                        && self.active(line, a..b)
                        && !line[a..b].contains(marker)
                    {
                        range = a..b;
                        wrapped = true;
                    }
                } else {
                    range.start = range.end;
                }
            }
            lines.push((line, range, mark.len(), wrapped));
            offset += line.len() + 1;
        }
        let remove = self.inline()
            && lines
                .iter()
                .all(|(_, range, _, wrapped)| range.is_empty() || *wrapped);
        let mut replacement = String::new();
        let mut first = None;
        let mut last = start;
        let marker = self.marker();
        for (i, (line, mut range, old, wrapped)) in lines.into_iter().enumerate() {
            if i > 0 {
                replacement.push('\n');
            }
            let base = start + replacement.len();
            if !self.inline() {
                replacement.push_str(marker);
                replacement.push_str(&line[old..]);
                let map = |at: usize| marker.len() + at.saturating_sub(old);
                range = map(range.start)..map(range.end);
            } else if range.is_empty() || (wrapped && !remove) {
                replacement.push_str(line);
                if range.is_empty() {
                    continue;
                }
            } else {
                let (cut, insert) = if remove {
                    (marker.len(), "")
                } else {
                    (0, marker)
                };
                replacement.push_str(&line[..range.start - cut]);
                replacement.push_str(insert);
                replacement.push_str(&line[range.clone()]);
                replacement.push_str(insert);
                replacement.push_str(&line[range.end + cut..]);
                let pos = range.start - cut + insert.len();
                range = pos..pos + range.len();
            }
            first.get_or_insert(base + range.start);
            last = base + range.end;
        }
        if text[start..end] == replacement {
            return None;
        }
        Some(Edit {
            range: start..end,
            replacement,
            selection: first?..last,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn blocks_replace_prefixes_and_preserve_unicode_and_line_endings() {
        let text = "# 🌊 Harbour\r\n> 水\r\nOther";
        let edit = Format::Bullet
            .edit(
                text,
                text.find("Harbour").unwrap()..text.find("Other").unwrap(),
            )
            .unwrap();
        let mut output = text.to_owned();
        output.replace_range(edit.range, &edit.replacement);
        assert_eq!(output, "- 🌊 Harbour\r\n- 水\r\nOther");
        assert_eq!(&output[edit.selection.clone()], "Harbour\r\n- 水");
        let edit = Format::Body.edit(&output, edit.selection).unwrap();
        output.replace_range(edit.range, &edit.replacement);
        assert_eq!(output, "🌊 Harbour\r\n水\r\nOther");
        assert_eq!(Format::Subheading.edit("", 0..0).unwrap().selection, 3..3);
        assert!(Format::Body.edit("abc", 0..0).is_none());
    }

    #[test]
    fn italic_inside_a_word_toggles_without_removing_bold() {
        let edit = Format::Italic.edit("before", 2..5).unwrap();
        assert_eq!(edit.replacement, "be*for*e");
        assert!(Format::Italic.active(&edit.replacement, edit.selection.clone()));
        assert_eq!(
            Format::Italic
                .edit(&edit.replacement, edit.selection)
                .unwrap()
                .replacement,
            "before"
        );
        assert!(!Format::Italic.active("**bold**", 2..6));
    }

    #[test]
    fn multi_line_emphasis_round_trips() {
        let text = "## First  \n\n> 水";
        let edit = Format::Bold.edit(text, 0..text.len()).unwrap();
        assert_eq!(edit.replacement, "## **First**  \n\n> **水**");
        let again = Format::Bold
            .edit(&edit.replacement, edit.selection)
            .unwrap();
        assert_eq!(again.replacement, text);
        assert!(!Format::Italic.active("snake_case_word", 6..10));
    }
}

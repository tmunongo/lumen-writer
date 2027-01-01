use super::{Draft, Kind, Project, Source, invalid, io, prose::SOURCE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, hash_map::Entry};
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Style {
    Reading,
    Submission,
    LargePrint,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Typeface {
    Georgia,
    Times,
    Courier,
    Arial,
}

impl Typeface {
    pub fn name(self) -> &'static str {
        match self {
            Self::Times => "Times New Roman",
            Self::Georgia => "Georgia",
            Self::Courier => "Courier New",
            Self::Arial => "Arial",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Headings {
    Titles,
    Numbered,
    Numbers,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Sections {
    Titles,
    Scenes,
    Continuous,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Spacing {
    Single,
    OneHalf,
    Double,
}

impl Spacing {
    pub fn factor(self) -> f32 {
        match self {
            Self::Single => 1.,
            Self::OneHalf => 1.5,
            Self::Double => 2.,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub style: Style,
    pub typeface: Typeface,
    pub points: u8,
    pub headings: Headings,
    pub sections: Sections,
    pub author: String,
    pub title_page: bool,
    pub contents: bool,
    pub chapter_breaks: bool,
    pub letter: bool,
    pub spacing: Spacing,
    pub indent: bool,
    pub page_numbers: bool,
    pub excluded: BTreeSet<Uuid>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            style: Style::Reading,
            typeface: Typeface::Georgia,
            points: 12,
            headings: Headings::Titles,
            sections: Sections::Titles,
            author: String::new(),
            title_page: false,
            contents: false,
            chapter_breaks: false,
            letter: false,
            spacing: Spacing::OneHalf,
            indent: false,
            page_numbers: true,
            excluded: BTreeSet::new(),
        }
    }
}

impl Settings {
    pub fn preset(&mut self, style: Style) {
        let submission = style == Style::Submission;
        self.style = style;
        self.typeface = if submission {
            Typeface::Times
        } else {
            Typeface::Georgia
        };
        self.points = if style == Style::LargePrint { 18 } else { 12 };
        self.title_page = style != Style::Reading;
        self.chapter_breaks = style != Style::Reading;
        self.indent = submission;
        self.spacing = if submission {
            Spacing::Double
        } else {
            Spacing::OneHalf
        };
        self.letter = submission;
        self.page_numbers = true;
    }
}

#[derive(Default)]
pub struct Compilation {
    pub markdown: String,
    pub page_starts: Vec<usize>,
    pub words: usize,
    pub chapters: usize,
}

impl Compilation {
    fn block(&mut self, text: &str, new_page: bool) {
        if !self.markdown.is_empty() {
            self.markdown.push_str("\n\n");
            if new_page {
                self.page_starts.push(self.markdown.len());
            }
        }
        self.markdown.push_str(text);
    }
}

impl Project {
    pub fn chapters(&self) -> impl Iterator<Item = &[Draft]> {
        self.drafts.chunk_by(|a, b| a.chapter_id == b.chapter_id)
    }

    /// An explicit chapter preview always includes that chapter, independent of manuscript exclusions.
    pub fn compile(&self, settings: &Settings, chapter: Option<usize>) -> io::Result<Compilation> {
        if self.kind != Kind::Book {
            return Err(invalid("Choose a book to compile."));
        }
        let selected = chapter
            .map(|i| {
                self.drafts
                    .get(i)
                    .map(|d| d.chapter_id)
                    .ok_or_else(|| invalid("No such chapter"))
            })
            .transpose()?;
        let chapters: Vec<_> = self
            .chapters()
            .filter(|drafts| {
                !settings.excluded.contains(&drafts[0].chapter_id)
                    || selected == Some(drafts[0].chapter_id)
            })
            .enumerate()
            .filter(|(_, drafts)| selected.is_none_or(|id| drafts[0].chapter_id == id))
            .map(|(i, drafts)| {
                let title = &drafts[0].chapter;
                let heading = match settings.headings {
                    Headings::Titles => title.clone(),
                    Headings::Numbered => format!("Chapter {} — {title}", i + 1),
                    Headings::Numbers => format!("Chapter {}", i + 1),
                };
                (heading, drafts)
            })
            .collect();
        if chapters.is_empty() {
            return Err(invalid("Select at least one chapter in Contents."));
        }
        let mut output = Compilation {
            chapters: chapters.len(),
            ..Default::default()
        };
        let mut numbers = HashMap::new();
        let mut cited: Vec<&Source> = Vec::new();
        let whole = selected.is_none();
        if whole {
            output.block(&format!("# {}", self.title), false);
            if !settings.author.trim().is_empty() {
                output.block(
                    &format!("By {}", settings.author.trim().replace(['\r', '\n'], " ")),
                    false,
                );
            }
            if settings.contents {
                output.block("## Contents", settings.title_page);
                let list = chapters
                    .iter()
                    .map(|(name, _)| format!("- {name}"))
                    .collect::<Vec<_>>()
                    .join("\n");
                output.block(&list, false);
            }
        }
        let heading = if whole { "##" } else { "#" };
        for (i, (name, drafts)) in chapters.iter().enumerate() {
            let page = if i == 0 {
                whole && (settings.title_page || settings.contents)
            } else {
                settings.chapter_breaks
            };
            output.block(&format!("{heading} {name}"), page);
            for (index, draft) in drafts.iter().enumerate() {
                if drafts.len() > 1 {
                    match settings.sections {
                        Sections::Titles => {
                            output.block(&format!("{heading}# {}", draft.title), false)
                        }
                        Sections::Scenes if index > 0 => output.block("* * *", false),
                        _ => {}
                    }
                }
                output.words += draft.words;
                output.block("", false);
                let body = &mut output.markdown;
                let mut start = 0;
                for marker in SOURCE.captures_iter(&draft.text) {
                    let full = marker.get(0).unwrap();
                    let missing = || {
                        invalid(format!(
                            "Missing source in “{}”. Restore it or remove the citation.",
                            draft.chapter
                        ))
                    };
                    let id = Uuid::parse_str(&marker[2]).map_err(|_| missing())?;
                    let number = match numbers.entry(id) {
                        Entry::Occupied(entry) => *entry.get(),
                        Entry::Vacant(entry) => {
                            let source = self
                                .sources
                                .iter()
                                .find(|s| s.id == id)
                                .ok_or_else(missing)?;
                            cited.push(source);
                            *entry.insert(cited.len())
                        }
                    };
                    body.push_str(&draft.text[start..full.start()]);
                    body.push_str(&format!("[^lumen-{number}]"));
                    start = full.end();
                }
                body.push_str(&draft.text[start..]);
            }
        }
        for (i, source) in cited.iter().enumerate() {
            let credit = source.attribution().replace(['\r', '\n'], " ");
            output.block(&format!("[^lumen-{}]: {credit}", i + 1), false);
        }
        output.markdown.push('\n');
        Ok(output)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn compile_selection_controls_headings_sources_and_breaks() {
        let mut p =
            Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book"))
                .unwrap();
        let mut s = Settings::default();
        s.preset(Style::Submission);
        s.headings = Headings::Numbered;
        s.author = "J. Smith".into();
        s.contents = true;
        s.excluded.insert(p.drafts[0].chapter_id);
        p.drafts[0].text = format!("Private draft [^src-{}]", Uuid::new_v4());
        let book = p.compile(&s, None).unwrap();
        assert_eq!(book.chapters, 1);
        assert!(
            book.markdown
                .starts_with("# The Working Coast\n\nBy J. Smith")
        );
        assert_eq!(
            book.markdown
                .matches("Chapter 1 — Café by the quay")
                .count(),
            2
        );
        assert!(book.markdown.contains("[^lumen-1]: A. Bell"));
        assert!(!book.markdown.contains("Private draft"));
        assert_eq!(book.page_starts.len(), 2);
        assert!(book.markdown[book.page_starts[1]..].starts_with("## Chapter 1"));
        assert!(p.compile(&s, Some(0)).is_err());
        let id = p.sources[0].id;
        p.drafts[1].text = format!("[^src-{id}] twice [^src-{id}]");
        let repeated = p.compile(&s, None).unwrap().markdown;
        assert!(repeated.contains("[^lumen-1] twice [^lumen-1]"));
        assert_eq!(repeated.matches("[^lumen-1]:").count(), 1);
        s.excluded.insert(p.drafts[1].chapter_id);
        assert!(p.compile(&s, None).is_err());
    }

    #[test]
    fn settings_are_separate_from_the_draft_and_conflicts_are_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let mut p = Project::create(tmp.path(), "Novel", Kind::Book, "Opening\nEnd", None).unwrap();
        let original = p.compile_settings().unwrap();
        let mut s = original.clone();
        s.preset(Style::Submission);
        s.sections = Sections::Scenes;
        p.save_compile_settings(&original, &s).unwrap();
        assert!(p.save_compile_settings(&original, &original).is_err());
        let mut invalid = s.clone();
        invalid.points = 13;
        assert!(p.save_compile_settings(&s, &invalid).is_err());
        assert!(Project::open(p.root()).unwrap().compile_settings().unwrap() == s);
        p.drafts[1].chapter_id = p.drafts[0].chapter_id;
        p.drafts[0].text = "First".into();
        p.drafts[1].text = "Last".into();
        assert_eq!(
            p.compile(&s, Some(0)).unwrap().markdown,
            "# Opening\n\nFirst\n\n* * *\n\nLast\n"
        );
        assert_eq!(p.drafts[0].text, "First");
    }
}

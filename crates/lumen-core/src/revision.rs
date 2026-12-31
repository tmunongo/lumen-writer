use crate::prose::SOURCE;
use regex::Regex;
use std::{collections::HashSet, ops::Range, sync::LazyLock};

pub struct Finding {
    pub label: &'static str,
    pub range: Range<usize>,
}

static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{L}\p{M}]+(?:['’][\p{L}\p{M}]+)*").unwrap());
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^.!?\r\n]+").unwrap());
static QUOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?m)^ {0,3}>[^\r\n]*|“[^”\n]*”|"[^"\n]*""#).unwrap());

pub fn examine(text: &str) -> Vec<Finding> {
    let mut masked = text.as_bytes().to_vec();
    // Keep byte offsets in the original Markdown, including multibyte quotations.
    for m in SOURCE.find_iter(text).chain(QUOTE.find_iter(text)) {
        masked[m.range()].fill(b' ');
    }
    let prose = std::str::from_utf8(&masked).unwrap();
    let mut findings = Vec::new();
    for sentence in SENTENCE.find_iter(prose) {
        let words = WORD
            .find_iter(sentence.as_str())
            .map(|m| {
                (
                    m.as_str().to_lowercase(),
                    m.start() + sentence.start()..m.end() + sentence.start(),
                )
            })
            .collect::<Vec<_>>();
        if words.len() >= 32 {
            findings.push(Finding {
                label: "Long sentence",
                range: words[0].1.start..words.last().unwrap().1.end,
            });
        }
        let mut seen = HashSet::new();
        for (i, (word, range)) in words.iter().enumerate() {
            if i > 0 && words[i - 1].0 == *word {
                findings.push(Finding {
                    label: "Repeated word",
                    range: range.clone(),
                });
            } else if i >= 2 && !seen.insert((&words[i - 2].0, &words[i - 1].0, word)) {
                findings.push(Finding {
                    label: "Repeated phrase",
                    range: words[i - 2].1.start..range.end,
                });
            }
            if matches!(
                word.as_str(),
                "actually"
                    | "apparently"
                    | "basically"
                    | "certainly"
                    | "clearly"
                    | "completely"
                    | "definitely"
                    | "extremely"
                    | "fairly"
                    | "frequently"
                    | "generally"
                    | "literally"
                    | "merely"
                    | "obviously"
                    | "particularly"
                    | "probably"
                    | "quickly"
                    | "quite"
                    | "rather"
                    | "really"
                    | "simply"
                    | "slowly"
                    | "suddenly"
                    | "totally"
                    | "usually"
                    | "very"
            ) {
                findings.push(Finding {
                    label: "Check adverb",
                    range: range.clone(),
                });
            }
        }
    }
    findings
}

#[test]
fn review_ranges_keep_unicode_offsets_and_skip_quotes_and_sources() {
    let text = "> very very slow\n“really really” 🌊 Café café. We saw it then we saw it very soon.[^1-src-CE620E3D-8BE7-4405-883A-02F986BE0E2B]";
    assert_eq!(
        examine(text)
            .iter()
            .map(|f| &text[f.range.clone()])
            .collect::<Vec<_>>(),
        ["café", "we saw it", "very"]
    );
    assert_eq!(examine(&"sea ".repeat(32))[0].label, "Long sentence");
}

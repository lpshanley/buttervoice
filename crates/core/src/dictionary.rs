//! Writes the words a person saved the way they saved them: "PNPM" as
//! `pnpm`, "ship oh" as `Shippo`. Matching ignores case but never accents,
//! and only ever takes whole words.

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The spelling to write.
    pub term: String,
    /// What the transcriber writes instead, when that is not just the term
    /// in another case or split into words.
    pub heard_as: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dictionary {
    entries: Vec<Entry>,
}

impl Dictionary {
    /// Trims what was saved and leaves out blank words, a word saved twice
    /// (in any case), and heard-as spellings short enough to turn up inside
    /// ordinary speech.
    pub fn new(saved: Vec<Entry>) -> Self {
        let mut entries: Vec<Entry> = Vec::new();
        for entry in saved {
            let term = entry.term.trim().to_string();
            let key = phrase_key(&term);
            if key.is_empty() || entries.iter().any(|kept| phrase_key(&kept.term) == key) {
                continue;
            }
            let heard_as = entry
                .heard_as
                .iter()
                .map(|heard| heard.trim().to_string())
                .filter(|heard| long_enough_to_match(heard))
                .collect();
            entries.push(Entry { term, heard_as });
        }
        Self { entries }
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Each key and the term it is written as. A heard-as spelling is
    /// listed before any term, so it wins when the two share a key.
    fn spellings(&self) -> HashMap<String, &str> {
        let mut spellings = HashMap::new();
        let heard = self
            .entries
            .iter()
            .flat_map(|entry| entry.heard_as.iter().map(|heard| (heard, &entry.term)));
        let terms = self.entries.iter().map(|entry| (&entry.term, &entry.term));
        for (said, term) in heard.chain(terms) {
            let key = phrase_key(said);
            if !key.is_empty() {
                spellings.entry(key).or_insert(term.as_str());
            }
        }
        spellings
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub heard: String,
    pub written: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spelled {
    pub text: String,
    pub changes: Vec<Change>,
}

/// Words in a row that may be read as one saved word or phrase.
const LONGEST_PHRASE: usize = 8;

pub fn spelled(text: &str, dictionary: &Dictionary) -> Spelled {
    let spellings = dictionary.spellings();
    let words = Word::find_all(text);
    let mut written = String::with_capacity(text.len());
    let mut changes = Vec::new();
    let mut copied_to = 0;
    let mut index = 0;
    while index < words.len() {
        let Some((count, term)) = longest_match(text, &words[index..], &spellings) else {
            index += 1;
            continue;
        };
        let start = words[index].start;
        let end = words[index + count - 1].end;
        let heard = &text[start..end];
        if heard != term {
            written.push_str(&text[copied_to..start]);
            written.push_str(term);
            copied_to = end;
            changes.push(Change {
                heard: heard.to_string(),
                written: term.to_string(),
            });
        }
        index += count;
    }
    written.push_str(&text[copied_to..]);
    Spelled {
        text: written,
        changes,
    }
}

/// The most words from the start of `words` that read as a saved spelling.
fn longest_match<'a>(
    text: &str,
    words: &[Word],
    spellings: &HashMap<String, &'a str>,
) -> Option<(usize, &'a str)> {
    let mut joinable = 1;
    while joinable < words.len().min(LONGEST_PHRASE)
        && joins_a_phrase(&text[words[joinable - 1].end..words[joinable].start])
    {
        joinable += 1;
    }
    (1..=joinable).rev().find_map(|count| {
        let key: String = words[..count]
            .iter()
            .map(|word| key_of(&text[word.start..word.end]))
            .collect();
        spellings.get(&key).map(|term| (count, *term))
    })
}

/// Spaces, or one joining mark as in "use-audio" or "pnpm.io". Never a
/// sentence's end: "pnpm. Install" is two sentences.
fn joins_a_phrase(gap: &str) -> bool {
    !gap.is_empty() && gap.chars().all(char::is_whitespace) || matches!(gap, "-" | "_" | "." | "/")
}

#[derive(Debug, Clone, Copy)]
struct Word {
    start: usize,
    end: usize,
}

impl Word {
    fn find_all(text: &str) -> Vec<Word> {
        let mut words = Vec::new();
        let mut start = None;
        for (at, character) in text.char_indices() {
            match (is_word_character(character), start) {
                (true, None) => start = Some(at),
                (false, Some(from)) => {
                    words.push(Word {
                        start: from,
                        end: at,
                    });
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(from) = start {
            words.push(Word {
                start: from,
                end: text.len(),
            });
        }
        words
    }
}

fn words_of(text: &str) -> Vec<&str> {
    Word::find_all(text)
        .into_iter()
        .map(|word| &text[word.start..word.end])
        .collect()
}

/// A saved word or phrase as it is looked up: its words' keys run together,
/// so "p n p m" and "pnpm" read the same.
fn phrase_key(text: &str) -> String {
    words_of(text).iter().map(|word| key_of(word)).collect()
}

/// "a" or "ap" would turn up inside ordinary speech; "a p" or "apee" will not.
fn long_enough_to_match(heard: &str) -> bool {
    heard.chars().count() >= 3 || words_of(heard).len() > 1
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric()
        || is_combining_mark(character)
        || matches!(character, '#' | '+' | '@' | '$' | '&')
}

/// Case is ignored; accents are not, so "sao" never reads as "são".
fn key_of(word: &str) -> String {
    word.nfc().collect::<String>().to_lowercase()
}

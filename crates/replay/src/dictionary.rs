//! Runs what the app would type through the person's saved words, so a
//! suite shows how many saved words come out spelled exactly as saved and
//! any word the dictionary wrote that was never said.

use buttervoice_core::dictionary::{Dictionary, spelled};

use crate::summary::Scored;

#[derive(Debug, Clone, PartialEq)]
pub struct DictionaryCheck {
    /// The same samples with saved words written the way they were saved.
    pub after: Vec<Scored>,
    pub saved_words: SavedWordHits,
    pub wrongly_written: Vec<WronglyWritten>,
}

/// How often a saved word was said, and how often it was written exactly
/// as saved, case and all, before and after the dictionary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SavedWordHits {
    pub said: usize,
    pub before: usize,
    pub after: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WronglyWritten {
    pub said: String,
    pub heard: String,
    pub written: String,
}

pub fn check_dictionary(scored: &[Scored], dictionary: &Dictionary) -> DictionaryCheck {
    let terms: Vec<&str> = dictionary
        .entries()
        .iter()
        .map(|entry| entry.term.as_str())
        .collect();
    let mut saved_words = SavedWordHits::default();
    let mut wrongly_written = Vec::new();
    let after = scored
        .iter()
        .map(|sample| {
            let mut after = sample.clone();
            let Ok(text) = &sample.heard else {
                return after;
            };
            let result = spelled(text, dictionary);
            for term in &terms {
                let said = occurrences(&sample.said, term);
                saved_words.said += said;
                saved_words.before += occurrences(text, term).min(said);
                saved_words.after += occurrences(&result.text, term).min(said);
            }
            for change in result.changes {
                if occurrences(&sample.said, &change.written) == 0 {
                    wrongly_written.push(WronglyWritten {
                        said: sample.said.clone(),
                        heard: change.heard,
                        written: change.written,
                    });
                }
            }
            after.heard = Ok(result.text);
            after
        })
        .collect();
    DictionaryCheck {
        after,
        saved_words,
        wrongly_written,
    }
}

/// How many times `term` stands as whole words in `text`, case and all.
fn occurrences(text: &str, term: &str) -> usize {
    let is_word = |character: Option<char>| character.is_some_and(char::is_alphanumeric);
    text.match_indices(term)
        .filter(|(at, _)| {
            !is_word(text[..*at].chars().next_back())
                && !is_word(text[at + term.len()..].chars().next())
        })
        .count()
}

use std::time::Duration;

use buttervoice_core::capture::InputKind;
use buttervoice_core::dictionary::{Dictionary, Entry};
use buttervoice_core::language::Language;
use buttervoice_replay::dictionary::{SavedWordHits, WronglyWritten, check_dictionary};
use buttervoice_replay::summary::Scored;
use buttervoice_samples::Kind;

fn heard(said: &str, heard: &str) -> Scored {
    Scored {
        kind: Kind::HardWords,
        language: Language::English,
        speaker: "speaker-a".to_string(),
        input: InputKind::BuiltIn,
        said: said.to_string(),
        heard: Ok(heard.to_string()),
        audio: Duration::from_secs(2),
        took: Duration::from_millis(20),
    }
}

fn saved(terms: &[&str]) -> Dictionary {
    Dictionary::new(
        terms
            .iter()
            .map(|term| Entry {
                term: term.to_string(),
                heard_as: Vec::new(),
            })
            .collect(),
    )
}

#[test]
fn each_sample_is_scored_again_with_saved_words_written_as_saved() {
    let check = check_dictionary(
        &[heard(
            "Run pnpm install, then pnpm test.",
            "Run PNPM install, then pnpm test.",
        )],
        &saved(&["pnpm"]),
    );

    assert_eq!(
        check.after[0].heard,
        Ok("Run pnpm install, then pnpm test.".to_string())
    );
    assert_eq!(
        check.saved_words,
        SavedWordHits {
            said: 2,
            before: 1,
            after: 2
        }
    );
    assert_eq!(check.wrongly_written, []);
}

#[test]
fn a_saved_word_written_where_it_was_not_said_is_listed() {
    let check = check_dictionary(&[heard("go home now", "go home now")], &saved(&["Go"]));

    assert_eq!(
        check.wrongly_written,
        [WronglyWritten {
            said: "go home now".to_string(),
            heard: "go".to_string(),
            written: "Go".to_string(),
        }]
    );
}

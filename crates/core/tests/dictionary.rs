use buttervoice_core::dictionary::{Change, Dictionary, Entry, spelled};

fn word(term: &str) -> Entry {
    word_heard_as(term, &[])
}

fn word_heard_as(term: &str, heard_as: &[&str]) -> Entry {
    Entry {
        term: term.to_string(),
        heard_as: heard_as.iter().map(|heard| heard.to_string()).collect(),
    }
}

fn written(text: &str, entries: Vec<Entry>) -> String {
    spelled(text, &Dictionary::new(entries)).text
}

#[test]
fn a_word_heard_in_any_case_is_written_the_way_it_was_saved() {
    assert_eq!(
        written("Install PNPM, then Pnpm again.", vec![word("pnpm")]),
        "Install pnpm, then pnpm again."
    );
}

#[test]
fn a_heard_as_spelling_is_written_as_its_word() {
    assert_eq!(
        written(
            "Send it to ship oh today.",
            vec![word_heard_as("Shippo", &["ship oh"])]
        ),
        "Send it to Shippo today."
    );
}

#[test]
fn one_word_can_be_written_from_several_heard_spellings() {
    assert_eq!(
        written(
            "Run pmpm, then p n p m.",
            vec![word_heard_as("pnpm", &["p n p m", "pmpm"])]
        ),
        "Run pnpm, then pnpm."
    );
}

#[test]
fn a_saved_word_heard_as_separate_words_is_written_as_one() {
    assert_eq!(
        written(
            "Call use audio capture here.",
            vec![word("useAudioCapture")]
        ),
        "Call useAudioCapture here."
    );
}

#[test]
fn only_whole_words_are_matched() {
    assert_eq!(
        written("Google it agora, algo, go now.", vec![word("Go")]),
        "Google it agora, algo, Go now."
    );
}

#[test]
fn accents_must_match_so_a_portuguese_word_is_never_taken_for_another() {
    let saved = vec![word("São Paulo")];

    assert_eq!(
        written("Fui a sao paulo.", saved.clone()),
        "Fui a sao paulo."
    );
    assert_eq!(written("Fui a são paulo.", saved), "Fui a São Paulo.");
}

#[test]
fn words_are_never_joined_across_the_end_of_a_sentence() {
    assert_eq!(
        written("We use. Audio is fine.", vec![word("useAudio")]),
        "We use. Audio is fine."
    );
}

#[test]
fn a_possessive_keeps_its_ending() {
    assert_eq!(
        written("Check kubernetes's config.", vec![word("Kubernetes")]),
        "Check Kubernetes's config."
    );
}

#[test]
fn the_longest_saved_phrase_wins() {
    assert_eq!(
        written(
            "Open visual studio code.",
            vec![word("Visual Studio"), word("Visual Studio Code")]
        ),
        "Open Visual Studio Code."
    );
}

#[test]
fn a_heard_as_spelling_wins_over_another_saved_word_that_reads_the_same() {
    assert_eq!(
        written(
            "Ask the api.",
            vec![word("API"), word_heard_as("Appy", &["a p i"])]
        ),
        "Ask the Appy."
    );
}

#[test]
fn each_word_written_differently_from_how_it_was_heard_is_reported() {
    let result = spelled("pnpm and PNPM", &Dictionary::new(vec![word("pnpm")]));

    assert_eq!(
        result.changes,
        [Change {
            heard: "PNPM".to_string(),
            written: "pnpm".to_string()
        }]
    );
}

#[test]
fn with_no_saved_words_the_text_is_left_alone() {
    assert_eq!(written("Install PNPM.", Vec::new()), "Install PNPM.");
}

#[test]
fn saved_words_are_trimmed_and_blank_or_repeated_ones_are_left_out() {
    let dictionary = Dictionary::new(vec![
        word_heard_as("  pnpm ", &[" p n p m ", "   "]),
        word("   "),
        word("PNPM"),
    ]);

    assert_eq!(dictionary.entries(), [word_heard_as("pnpm", &["p n p m"])]);
}

#[test]
fn a_heard_as_spelling_too_short_to_be_safe_is_left_out() {
    let dictionary = Dictionary::new(vec![word_heard_as("API", &["a", "ap", "a p", "apee"])]);

    assert_eq!(
        dictionary.entries(),
        [word_heard_as("API", &["a p", "apee"])]
    );
}

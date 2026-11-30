use std::time::Duration;

use buttervoice_core::DictationId;
use buttervoice_core::capture::{
    AudioFormat, AudioStats, CaptureReport, Captured, CapturedAudio, InputKind,
};
use buttervoice_core::dictionary::{Dictionary, Entry};
use buttervoice_core::hotkey::HotkeyKey;
use buttervoice_core::key_dictation::{
    AfterCapture, AfterTranscription, CaptureCommand, Cleaned, DictationStatus, FinishedDictation,
    KeyDictations, Purpose,
};
use buttervoice_core::language::Language;
use buttervoice_core::recording::{Mode, StopReason};
use buttervoice_core::timeline::Timestamp;
use buttervoice_core::transcription::{Provider, Transcript, Transcription, TranscriptionFailure};
use buttervoice_core::typing::{Typing, TypingFailure};

const RIGHT_OPTION_DOWN: u64 = 0x80140;
const NO_MODIFIERS: u64 = 0x100;

fn at_micros(micros: u64) -> Timestamp {
    Timestamp::from_nanos(micros * 1_000)
}

fn half_a_second_of_audio() -> CapturedAudio {
    CapturedAudio {
        format: AudioFormat {
            sample_rate: 48_000,
            channels: 1,
        },
        samples: vec![0.25; 24_000],
        dropped_samples: 3,
    }
}

fn speech() -> Captured {
    Captured {
        audio: half_a_second_of_audio(),
        report: CaptureReport {
            first_sample_at: Some(at_micros(1_084_000)),
            first_sound_at: Some(at_micros(1_095_000)),
        },
        input: InputKind::BuiltIn,
    }
}

fn finished(after: Option<AfterCapture>) -> FinishedDictation {
    match after {
        Some(AfterCapture::Finished(dictation)) => dictation,
        other => panic!("expected a finished dictation, got {other:?}"),
    }
}

fn finished_without_typing(after: Option<AfterTranscription>) -> FinishedDictation {
    match after {
        Some(AfterTranscription::Finished(dictation)) => *dictation,
        other => panic!("expected a finished dictation, got {other:?}"),
    }
}

fn heard(text: &str) -> Result<Transcript, TranscriptionFailure> {
    Ok(Transcript {
        text: text.to_string(),
    })
}

/// Key down at 1.000000 s and up at 1.956365 s, in push-to-talk mode.
fn held_and_released() -> KeyDictations {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    dictations
}

#[test]
fn pressing_the_key_starts_capture_and_releasing_it_stops_capture() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000)),
        Some(CaptureCommand::Start)
    );
    assert_eq!(
        dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365)),
        Some(CaptureCommand::Stop)
    );
}

#[test]
fn captured_speech_is_handed_over_for_transcription() {
    let mut dictations = held_and_released();

    assert_eq!(
        dictations.capture_stopped(Some(speech()), at_micros(1_980_000)),
        Some(AfterCapture::Transcribe(
            half_a_second_of_audio(),
            Purpose::Dictation(Provider::Local)
        ))
    );
}

#[test]
fn a_transcript_is_handed_over_to_be_typed() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    assert_eq!(
        dictations.transcription_finished(
            Provider::Grok,
            "grok",
            Language::English,
            heard("hello world"),
            at_micros(2_392_500)
        ),
        Some(AfterTranscription::Type("hello world".to_string()))
    );
}

#[test]
fn a_dictation_finishes_once_its_text_has_been_typed() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));
    dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard("hello world"),
        at_micros(2_392_500),
    );

    let finished = dictations
        .typing_finished(Ok(()), at_micros(2_400_000))
        .expect("typing the text should finish the dictation");

    assert_eq!(finished.typing, Typing::Typed);
    assert_eq!(
        finished.transcription,
        Transcription::Succeeded(Transcript {
            text: "hello world".to_string()
        })
    );
    assert_eq!(
        finished.summary.transcription,
        Some(Duration::from_micros(412_500))
    );
    assert_eq!(
        finished.summary.key_up_to_text_typed,
        Some(Duration::from_micros(443_635))
    );
}

#[test]
fn a_dictation_whose_text_could_not_be_typed_still_finishes_and_says_why() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));
    dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard("hello world"),
        at_micros(2_392_500),
    );

    let finished = dictations
        .typing_finished(Err(TypingFailure::NotPermitted), at_micros(2_400_000))
        .expect("the failure should finish the dictation");

    assert_eq!(finished.typing, Typing::Failed(TypingFailure::NotPermitted));
    assert_eq!(finished.summary.key_up_to_text_typed, None);
}

#[test]
fn a_blank_transcript_finishes_the_dictation_with_nothing_to_type() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard(""),
        at_micros(2_392_500),
    ));

    assert_eq!(finished.typing, Typing::NotAttempted);
}

#[test]
fn a_new_press_is_ignored_until_the_text_has_been_typed() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));
    dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard("hello world"),
        at_micros(2_392_500),
    );

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(2_395_000)),
        None
    );
}

#[test]
fn a_finished_dictation_describes_its_capture() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        Err(TranscriptionFailure::Unavailable),
        at_micros(2_000_000),
    ));

    assert_eq!(finished.summary.dictation_id, DictationId(1));
    assert_eq!(finished.stopped_because, StopReason::KeyReleased);
    assert_eq!(
        finished.summary.key_held,
        Some(Duration::from_micros(956_365))
    );
    assert_eq!(
        finished.summary.key_down_to_first_sample,
        Some(Duration::from_micros(84_000))
    );
    assert_eq!(
        finished.summary.key_down_to_first_sound,
        Some(Duration::from_micros(95_000))
    );
    assert_eq!(
        finished.summary.key_up_to_capture_stopped,
        Some(Duration::from_micros(23_635))
    );
    assert_eq!(
        finished.audio,
        Some(AudioStats {
            format: AudioFormat {
                sample_rate: 48_000,
                channels: 1,
            },
            duration: Duration::from_millis(500),
            dropped_samples: 3,
            peak: 0.25,
            rms: 0.25,
        })
    );
}

#[test]
fn a_failed_transcription_still_finishes_the_dictation_and_says_why() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        Err(TranscriptionFailure::Unauthorized),
        at_micros(2_100_000),
    ));

    assert_eq!(
        finished.transcription,
        Transcription::Failed(TranscriptionFailure::Unauthorized)
    );
}

#[test]
fn audio_with_no_real_sound_is_not_sent_for_transcription() {
    let mut dictations = held_and_released();
    let silence = Captured {
        report: CaptureReport {
            first_sample_at: Some(at_micros(1_084_000)),
            first_sound_at: None,
        },
        ..speech()
    };

    let finished = finished(dictations.capture_stopped(Some(silence), at_micros(1_980_000)));

    assert_eq!(finished.transcription, Transcription::NotAttempted);
}

#[test]
fn a_microphone_that_never_started_finishes_the_dictation_without_audio() {
    let mut dictations = held_and_released();

    let finished = finished(dictations.capture_stopped(None, at_micros(1_980_000)));

    assert_eq!(finished.audio, None);
    assert_eq!(finished.transcription, Transcription::NotAttempted);
}

#[test]
fn a_new_press_is_ignored_until_transcription_has_finished() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(2_000_000)),
        None
    );
}

#[test]
fn a_release_missed_by_the_listener_stops_capture_on_resync() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));

    assert_eq!(
        dictations.resync(NO_MODIFIERS, at_micros(1_500_000)),
        Some(CaptureCommand::Stop)
    );
    let finished = finished(dictations.capture_stopped(None, at_micros(1_520_000)));
    assert_eq!(
        finished.summary.key_held,
        Some(Duration::from_micros(500_000))
    );
    assert_eq!(finished.stopped_because, StopReason::KeyReleased);
}

#[test]
fn losing_the_key_listener_stops_capture_and_the_dictation_says_why() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));

    assert_eq!(
        dictations.key_listener_lost(at_micros(1_250_000)),
        Some(CaptureCommand::Stop)
    );
    let finished = finished(dictations.capture_stopped(None, at_micros(1_270_000)));
    assert_eq!(finished.stopped_because, StopReason::KeyListenerLost);
}

/// One whole dictation with its key going down at `key_down_micros`, up to
/// the text being handed over for typing.
fn dictate(
    dictations: &mut KeyDictations,
    key_down_micros: u64,
    text: &str,
) -> Option<AfterTranscription> {
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(key_down_micros));
    dictations.flags_changed(NO_MODIFIERS, at_micros(key_down_micros + 1_000_000));
    dictations.capture_stopped(Some(speech()), at_micros(key_down_micros + 1_020_000));
    dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard(text),
        at_micros(key_down_micros + 1_300_000),
    )
}

/// "Hello there." has been dictated and typed by 2.400000 s.
fn hello_there_typed() -> KeyDictations {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictate(&mut dictations, 1_000_000, "Hello there.");
    dictations.typing_finished(Ok(()), at_micros(2_400_000));
    dictations
}

fn to_type(text: &str) -> Option<AfterTranscription> {
    Some(AfterTranscription::Type(text.to_string()))
}

// Dictations come in quick succession, and a space put in front of one
// turned out to be wrong more often than it was right.
#[test]
fn text_dictated_straight_after_the_last_is_typed_exactly_as_heard() {
    let mut dictations = hello_there_typed();

    assert_eq!(
        dictate(&mut dictations, 2_500_000, "How are you?"),
        to_type("How are you?")
    );
}

#[test]
fn the_status_goes_from_starting_to_listening_to_working_to_idle_over_a_dictation() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    assert_eq!(dictations.status(), DictationStatus::Idle);

    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    assert_eq!(dictations.status(), DictationStatus::Starting);

    dictations.sound_arrived();
    assert_eq!(dictations.status(), DictationStatus::Listening);

    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    assert_eq!(dictations.status(), DictationStatus::Working);

    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));
    assert_eq!(dictations.status(), DictationStatus::Working);

    dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        heard("hello world"),
        at_micros(2_392_500),
    );
    assert_eq!(dictations.status(), DictationStatus::Working);

    dictations.typing_finished(Ok(()), at_micros(2_400_000));
    assert_eq!(dictations.status(), DictationStatus::Idle);
}

#[test]
fn the_latest_dictation_is_the_one_most_recently_started_finished_or_not() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    assert_eq!(dictations.latest_dictation(), Some(DictationId(1)));

    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    finished(dictations.capture_stopped(None, at_micros(1_960_000)));
    assert_eq!(dictations.latest_dictation(), Some(DictationId(1)));

    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(5_000_000));
    assert_eq!(dictations.latest_dictation(), Some(DictationId(2)));
}

#[test]
fn before_the_first_dictation_there_is_no_latest_one() {
    let dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    assert_eq!(dictations.latest_dictation(), None);
}

#[test]
fn a_finished_dictation_says_which_kind_of_input_it_was_captured_from() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::English,
        Err(TranscriptionFailure::Unreachable),
        at_micros(2_100_000),
    ));

    assert_eq!(finished.input, Some(InputKind::BuiltIn));
}

#[test]
fn a_finished_dictation_says_which_provider_transcribed_it() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Local,
        "parakeet-ultra",
        Language::English,
        Err(TranscriptionFailure::EngineFailed),
        at_micros(2_100_000),
    ));

    assert_eq!(finished.provider, Some(Provider::Local));
}

#[test]
fn a_dictation_that_was_never_sent_for_transcription_has_no_provider() {
    let mut dictations = held_and_released();

    let finished = finished(dictations.capture_stopped(None, at_micros(1_980_000)));

    assert_eq!(finished.provider, None);
}

#[test]
fn a_finished_dictation_says_which_language_it_was_transcribed_as() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Grok,
        "grok",
        Language::BrazilianPortuguese,
        Err(TranscriptionFailure::Unreachable),
        at_micros(2_100_000),
    ));

    assert_eq!(finished.language, Some(Language::BrazilianPortuguese));
}

#[test]
fn a_dictation_kept_as_a_sample_is_transcribed_but_never_typed() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = dictations
        .transcription_kept(
            Provider::Local,
            "parakeet-ultra",
            Language::English,
            heard("hello world"),
            at_micros(2_392_500),
        )
        .expect("the dictation finishes");

    assert_eq!(
        finished.transcription,
        Transcription::Succeeded(Transcript {
            text: "hello world".to_string()
        })
    );
    assert_eq!(finished.typing, Typing::NotAttempted);
    assert_eq!(finished.provider, Some(Provider::Local));
    assert_eq!(finished.language, Some(Language::English));
    assert_eq!(dictations.status(), DictationStatus::Idle);
}

#[test]
fn a_recording_can_be_kept_without_being_transcribed_at_all() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = dictations
        .kept_untranscribed()
        .expect("the dictation finishes");

    assert_eq!(finished.transcription, Transcription::NotAttempted);
    assert_eq!(finished.typing, Typing::NotAttempted);
    assert_eq!(finished.provider, None);
    assert_eq!(dictations.status(), DictationStatus::Idle);
}

#[test]
fn a_finished_dictation_says_which_model_transcribed_it() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    let finished = finished_without_typing(dictations.transcription_finished(
        Provider::Local,
        "parakeet-ultra",
        Language::English,
        Err(TranscriptionFailure::EngineFailed),
        at_micros(2_100_000),
    ));

    assert_eq!(finished.backend, Some("parakeet-ultra"));
}

#[test]
fn a_key_released_before_any_sound_arrived_goes_straight_to_working() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));

    dictations.flags_changed(NO_MODIFIERS, at_micros(1_500_000));

    assert_eq!(dictations.status(), DictationStatus::Working);
}

#[test]
fn sound_arriving_when_nothing_is_being_captured_changes_nothing() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    dictations.sound_arrived();
    assert_eq!(dictations.status(), DictationStatus::Idle);

    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_500_000));
    dictations.sound_arrived();
    assert_eq!(dictations.status(), DictationStatus::Working);
}

#[test]
fn each_dictation_waits_for_its_own_first_sound() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.sound_arrived();
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    finished(dictations.capture_stopped(None, at_micros(1_980_000)));

    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(3_000_000));

    assert_eq!(dictations.status(), DictationStatus::Starting);
}

// What a dictation is for is fixed when its key goes down, so nothing that
// changes while the key is held, such as the samples window closing or the
// provider changing, can type it or send it somewhere else.

#[test]
fn a_dictation_keeps_the_purpose_it_began_with() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.set_purpose(Purpose::SampleTake);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.set_purpose(Purpose::Dictation(Provider::Grok));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));

    assert_eq!(
        dictations.capture_stopped(Some(speech()), at_micros(1_990_000)),
        Some(AfterCapture::Transcribe(
            half_a_second_of_audio(),
            Purpose::SampleTake
        ))
    );
}

#[test]
fn a_dictation_begun_without_a_purpose_is_dictated_on_this_mac() {
    let mut dictations = held_and_released();

    assert_eq!(
        dictations.capture_stopped(Some(speech()), at_micros(1_990_000)),
        Some(AfterCapture::Transcribe(
            half_a_second_of_audio(),
            Purpose::Dictation(Provider::Local)
        ))
    );
}

#[test]
fn a_sample_take_is_never_typed() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.set_purpose(Purpose::SampleTake);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    dictations.capture_stopped(Some(speech()), at_micros(1_990_000));

    let dictation = finished_without_typing(dictations.transcription_finished(
        Provider::Local,
        "parakeet-ultra",
        Language::English,
        heard("Hello there."),
        at_micros(2_400_000),
    ));

    assert_eq!(dictation.typing, Typing::NotAttempted);
}

#[test]
fn a_sample_take_may_only_be_heard_on_this_mac() {
    assert!(Purpose::SampleTake.allows(Provider::Local));
    assert!(!Purpose::SampleTake.allows(Provider::Grok));
}

#[test]
fn a_dictation_may_only_be_heard_by_the_provider_chosen_when_it_began() {
    assert!(Purpose::Dictation(Provider::Local).allows(Provider::Local));
    assert!(!Purpose::Dictation(Provider::Local).allows(Provider::Grok));
    assert!(Purpose::Dictation(Provider::Grok).allows(Provider::Grok));
    assert!(!Purpose::Dictation(Provider::Grok).allows(Provider::Local));
}

// The last dictation's text is kept in memory, never on disk, so a person
// can copy it from the menu when it did not land where they wanted.

fn transcribed(dictations: &mut KeyDictations, text: &str) {
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));
    dictations.capture_stopped(Some(speech()), at_micros(1_990_000));
    dictations.transcription_finished(
        Provider::Local,
        "parakeet-ultra",
        Language::English,
        heard(text),
        at_micros(2_400_000),
    );
}

#[test]
fn the_last_dictation_can_be_had_again_even_when_typing_it_failed() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    assert_eq!(dictations.last_dictation_text(), None);

    transcribed(&mut dictations, "Hello there.");
    dictations.typing_finished(Err(TypingFailure::NotPermitted), at_micros(2_500_000));

    assert_eq!(dictations.last_dictation_text(), Some("Hello there."));
}

#[test]
fn a_blank_dictation_or_a_sample_take_leaves_the_last_dictation_as_it_was() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    transcribed(&mut dictations, "Hello there.");
    dictations.typing_finished(Ok(()), at_micros(2_500_000));

    transcribed(&mut dictations, "");
    dictations.set_purpose(Purpose::SampleTake);
    transcribed(&mut dictations, "A sentence read for a sample.");

    assert_eq!(dictations.last_dictation_text(), Some("Hello there."));
}

// If the key listener misses a release, the menu can still end the
// dictation, which then goes on to be transcribed as usual.

#[test]
fn a_dictation_stopped_by_hand_is_stopped_for_that_reason_and_ignores_the_late_release() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));

    assert_eq!(
        dictations.stop_by_hand(at_micros(1_500_000)),
        Some(CaptureCommand::Stop)
    );
    assert_eq!(
        dictations.flags_changed(NO_MODIFIERS, at_micros(1_900_000)),
        None
    );
    let dictation = finished(dictations.capture_stopped(None, at_micros(1_510_000)));
    assert_eq!(dictation.stopped_because, StopReason::Manual);
}

#[test]
fn stopping_by_hand_with_nothing_running_does_nothing() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    assert_eq!(dictations.stop_by_hand(at_micros(1_000_000)), None);
    assert_eq!(dictations.status(), DictationStatus::Idle);
}

/// Tapped at 1.000 s (up at 1.120 s), then pressed again at 1.300 s.
fn double_tapped() -> KeyDictations {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_120_000));
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_300_000));
    dictations
}

#[test]
fn a_double_tap_keeps_capturing_after_the_key_is_let_go() {
    let mut dictations = double_tapped();

    assert_eq!(
        dictations.flags_changed(NO_MODIFIERS, at_micros(1_400_000)),
        None
    );
    assert_eq!(dictations.status(), DictationStatus::Starting);
}

#[test]
fn after_a_double_tap_the_next_press_stops_capture() {
    let mut dictations = double_tapped();
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_400_000));

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(5_000_000)),
        Some(CaptureCommand::Stop)
    );
    let finished = finished(dictations.capture_stopped(None, at_micros(5_020_000)));
    assert_eq!(finished.stopped_because, StopReason::KeyPressedAgain);
}

/// Tapped at 1.000 s and let go at 1.120 s.
fn tapped_once() -> KeyDictations {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_120_000));
    dictations
}

#[test]
fn a_single_tap_waits_four_tenths_of_a_second_for_a_second_one() {
    let dictations = tapped_once();

    assert_eq!(dictations.second_tap_deadline(), Some(at_micros(1_520_000)));
}

#[test]
fn a_single_tap_stops_capture_once_no_second_tap_came() {
    let mut dictations = tapped_once();

    assert_eq!(
        dictations.second_tap_window_closed(at_micros(1_520_000)),
        Some(CaptureCommand::Stop)
    );
    let finished = finished(dictations.capture_stopped(None, at_micros(1_540_000)));
    assert_eq!(finished.stopped_because, StopReason::KeyReleased);
}

#[test]
fn a_double_tap_leaves_nothing_waiting_for_another_tap() {
    let mut dictations = double_tapped();
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_400_000));

    assert_eq!(dictations.second_tap_deadline(), None);
}

#[test]
fn a_second_press_after_the_window_stops_capture_instead_of_going_hands_free() {
    let mut dictations = tapped_once();

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_600_000)),
        Some(CaptureCommand::Stop)
    );
}

#[test]
fn a_quick_press_used_with_another_key_is_not_a_tap() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.other_key_pressed();

    assert_eq!(
        dictations.flags_changed(NO_MODIFIERS, at_micros(1_120_000)),
        Some(CaptureCommand::Stop)
    );
}

#[test]
fn after_the_hotkey_is_changed_only_the_new_key_starts_capture() {
    const LEFT_CONTROL_DOWN: u64 = 0x40101;
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);

    dictations.set_key(HotkeyKey::LeftControl);

    assert_eq!(
        dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000)),
        None
    );
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_100_000));
    assert_eq!(
        dictations.flags_changed(LEFT_CONTROL_DOWN, at_micros(1_200_000)),
        Some(CaptureCommand::Start)
    );
}

fn transcribed_from(dictations: &mut KeyDictations, text: &str) -> Option<AfterTranscription> {
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));
    dictations.transcription_finished(
        Provider::Local,
        "parakeet-ultra",
        Language::English,
        heard(text),
        at_micros(2_392_500),
    )
}

#[test]
fn thinking_sounds_are_dropped_before_the_text_is_typed() {
    let mut dictations = held_and_released();

    assert_eq!(
        transcribed_from(&mut dictations, "Um, hello there."),
        to_type("Hello there.")
    );
}

#[test]
fn a_dictation_that_was_only_thinking_sounds_types_nothing() {
    let mut dictations = held_and_released();

    let finished = finished_without_typing(transcribed_from(&mut dictations, "Um."));

    assert_eq!(finished.typing, Typing::NotAttempted);
}

#[test]
fn a_sample_take_keeps_its_thinking_sounds_so_it_matches_what_was_said() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.set_purpose(Purpose::SampleTake);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));

    let finished = finished_without_typing(transcribed_from(&mut dictations, "Um, hello."));

    assert_eq!(
        finished.transcription,
        Transcription::Succeeded(Transcript {
            text: "Um, hello.".to_string()
        })
    );
}

#[test]
fn with_dropping_turned_off_the_text_is_typed_exactly_as_heard() {
    let mut dictations = held_and_released();
    dictations.set_drops_fillers(false);

    assert_eq!(
        transcribed_from(&mut dictations, "Um, hello there."),
        to_type("Um, hello there.")
    );
}

#[test]
fn a_typed_dictation_keeps_what_was_heard_before_its_thinking_sounds_were_taken_out() {
    let mut dictations = held_and_released();
    transcribed_from(&mut dictations, "Um, hello, uh, there.");

    let finished = dictations
        .typing_finished(Ok(()), at_micros(2_400_000))
        .expect("typing the text should finish the dictation");

    assert_eq!(
        finished.cleaned,
        Some(Cleaned {
            heard: "Um, hello, uh, there.".to_string(),
            fillers_dropped: 2,
            words_respelled: 0,
        })
    );
}

#[test]
fn a_dictation_with_no_thinking_sounds_has_nothing_dropped() {
    let mut dictations = held_and_released();
    transcribed_from(&mut dictations, "Hello there.");

    let finished = dictations
        .typing_finished(Ok(()), at_micros(2_400_000))
        .expect("typing the text should finish the dictation");

    assert_eq!(finished.cleaned, None);
}

#[test]
fn a_grok_transcript_is_typed_as_grok_sent_it_because_grok_drops_its_own_thinking_sounds() {
    let mut dictations = held_and_released();
    dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

    assert_eq!(
        dictations.transcription_finished(
            Provider::Grok,
            "grok",
            Language::English,
            heard("Um, hello there."),
            at_micros(2_392_500),
        ),
        to_type("Um, hello there.")
    );
}

fn pnpm_saved() -> Dictionary {
    Dictionary::new(vec![Entry {
        term: "pnpm".to_string(),
        heard_as: vec!["p n p m".to_string()],
    }])
}

#[test]
fn saved_words_are_written_as_saved_whichever_provider_heard_them() {
    for (provider, backend) in [
        (Provider::Local, "parakeet-ultra"),
        (Provider::Grok, "grok"),
    ] {
        let mut dictations = held_and_released();
        dictations.set_dictionary(pnpm_saved());
        dictations.capture_stopped(Some(speech()), at_micros(1_980_000));

        assert_eq!(
            dictations.transcription_finished(
                provider,
                backend,
                Language::English,
                heard("Run p n p m install."),
                at_micros(2_392_500),
            ),
            to_type("Run pnpm install."),
            "{provider:?}"
        );
    }
}

#[test]
fn a_dictation_respelled_by_the_dictionary_keeps_what_was_heard() {
    let mut dictations = held_and_released();
    dictations.set_dictionary(pnpm_saved());
    transcribed_from(&mut dictations, "Um, PNPM install.");

    let finished = dictations
        .typing_finished(Ok(()), at_micros(2_400_000))
        .expect("typing the text should finish the dictation");

    assert_eq!(
        finished.transcription,
        Transcription::Succeeded(Transcript {
            text: "pnpm install.".to_string()
        })
    );
    assert_eq!(
        finished.cleaned,
        Some(Cleaned {
            heard: "Um, PNPM install.".to_string(),
            fillers_dropped: 1,
            words_respelled: 1,
        })
    );
}

#[test]
fn a_sample_take_is_never_respelled() {
    let mut dictations = KeyDictations::new(HotkeyKey::RightOption, Mode::PushToTalk);
    dictations.set_dictionary(pnpm_saved());
    dictations.set_purpose(Purpose::SampleTake);
    dictations.flags_changed(RIGHT_OPTION_DOWN, at_micros(1_000_000));
    dictations.flags_changed(NO_MODIFIERS, at_micros(1_956_365));

    let finished = finished_without_typing(transcribed_from(&mut dictations, "Run PNPM."));

    assert_eq!(
        finished.transcription,
        Transcription::Succeeded(Transcript {
            text: "Run PNPM.".to_string()
        })
    );
}

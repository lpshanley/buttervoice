//! Must not depend on Tauri, audio devices or OS APIs: everything here has to
//! run in tests and in fixture replays.

pub mod api_key;
pub mod backend;
pub mod capture;
pub mod dictionary;
pub mod fillers;
pub mod hotkey;
pub mod key_dictation;
pub mod language;
pub mod recording;
pub mod timeline;
pub mod transcription;
pub mod typing;
pub mod update_schedule;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DictationId(pub u64);

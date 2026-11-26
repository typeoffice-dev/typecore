//! The word dictionary of Han and kana text, from one of two sources that split text
//! identically: the data compiled into the binary (the `cjk-dictionary` feature), or a blob a
//! build without it installs at run time ([`install_dictionary`]), which is how the web build
//! gets it without carrying about 4.5 MB of wasm in every deck.
//!
//! The blob is made by `scripts/build-cjk-dictionary.py` and must have the SHA-256
//! [`DICTIONARY_SHA256`]; the app fetches it like the app fonts and hands the bytes here.

use std::cell::RefCell;
use std::fmt;
use std::sync::OnceLock;

use icu_provider_blob::BlobDataProvider;
use icu_segmenter::WordSegmenter;
use icu_segmenter::options::WordBreakOptions;
use sha2::{Digest, Sha256};

/// The SHA-256 of the blob `scripts/build-cjk-dictionary.py` builds, in lower-case hex.
pub const DICTIONARY_SHA256: &str =
    "fe4f7ba849c150d22dcf3eb6f67384747272fc080752b4fab8acc472d8be764d";

/// Where the word dictionary of this process comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DictionaryState {
    /// Compiled into the binary.
    Compiled,
    /// Installed from a blob.
    Installed,
    /// Neither: a term in Han or kana cannot be matched by word yet.
    Missing,
}

/// Why a blob was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DictionaryError {
    /// The blob's SHA-256 is not [`DICTIONARY_SHA256`].
    Hash { found: String },
    /// The blob does not hold the data the segmenter needs.
    Unreadable(String),
}

impl fmt::Display for DictionaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DictionaryError::Hash { found } => write!(
                f,
                "the dictionary's SHA-256 is {found}, not {DICTIONARY_SHA256}"
            ),
            DictionaryError::Unreadable(why) => write!(f, "the dictionary does not read: {why}"),
        }
    }
}

impl std::error::Error for DictionaryError {}

/// The installed blob, for every thread of the process.
static BLOB: OnceLock<&'static [u8]> = OnceLock::new();

thread_local! {
    /// This thread's segmenter over the installed blob, made on first use: a segmenter holds
    /// reference counts and does not cross threads.
    static INSTALLED: RefCell<Option<WordSegmenter>> = const { RefCell::new(None) };
}

/// Where the dictionary of this process comes from now.
pub fn dictionary_state() -> DictionaryState {
    if cfg!(feature = "cjk-dictionary") {
        DictionaryState::Compiled
    } else if BLOB.get().is_some() {
        DictionaryState::Installed
    } else {
        DictionaryState::Missing
    }
}

/// The segmenter over `blob`: the dictionary constructor, from the blob's data.
fn segmenter_over(blob: &'static [u8]) -> Result<WordSegmenter, DictionaryError> {
    let provider = BlobDataProvider::try_new_from_static_blob(blob)
        .map_err(|e| DictionaryError::Unreadable(e.to_string()))?;
    WordSegmenter::try_new_dictionary_with_buffer_provider(&provider, WordBreakOptions::default())
        .map_err(|e| DictionaryError::Unreadable(e.to_string()))
}

/// Installs the dictionary blob for the whole process: it is checked against
/// [`DICTIONARY_SHA256`] and made into a segmenter once before it is kept. A second install
/// keeps the first. A build with the compiled dictionary needs none and keeps using it.
pub fn install_dictionary(blob: Vec<u8>) -> Result<(), DictionaryError> {
    let found = Sha256::digest(&blob)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect::<String>();
    if found != DICTIONARY_SHA256 {
        return Err(DictionaryError::Hash { found });
    }
    if BLOB.get().is_some() {
        return Ok(());
    }
    // The blob lives as long as the process: segmenters borrow from it.
    let kept: &'static [u8] = Box::leak(blob.into_boxed_slice());
    segmenter_over(kept)?;
    // A racing install keeps the first blob; both are the pinned one.
    let _ = BLOB.set(kept);
    Ok(())
}

/// The byte offsets inside `text` where the dictionary puts a word break, `0` and the length
/// included; `None` where the process has no dictionary.
pub(super) fn word_breaks(text: &str) -> Option<Vec<usize>> {
    #[cfg(feature = "cjk-dictionary")]
    {
        Some(compiled_breaks(text))
    }
    #[cfg(not(feature = "cjk-dictionary"))]
    {
        installed_breaks(text)
    }
}

/// The breaks by the data compiled into the binary.
#[cfg(feature = "cjk-dictionary")]
pub(super) fn compiled_breaks(text: &str) -> Vec<usize> {
    use icu_segmenter::options::WordBreakInvariantOptions;
    // The constructor borrows the compiled data and copies none of it.
    WordSegmenter::new_dictionary(WordBreakInvariantOptions::default())
        .segment_str(text)
        .collect()
}

/// The breaks by the installed blob; `None` before one is installed.
#[cfg_attr(
    feature = "cjk-dictionary",
    allow(dead_code, reason = "the tests compare it with the compiled data")
)]
pub(super) fn installed_breaks(text: &str) -> Option<Vec<usize>> {
    let blob = BLOB.get()?;
    INSTALLED.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            // The blob was read once at install: it reads again.
            *slot = segmenter_over(blob).ok();
        }
        slot.as_ref()
            .map(|s| s.as_borrowed().segment_str(text).collect())
    })
}

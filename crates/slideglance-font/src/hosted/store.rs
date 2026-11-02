//! What the host has supplied so far, and what a lookup of one face of it gives.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use sha2::{Digest, Sha256};

use super::{HOSTED_GROUP, HostedFace};
use crate::app_fonts::WaitingFace;
use crate::opentype::FontFace;

/// A file the host supplied: its bytes, and their SHA-256 when first asked.
pub struct HostedFile {
    pub(super) bytes: Arc<Vec<u8>>,
    pub(super) sha256: OnceLock<[u8; 32]>,
}

impl fmt::Debug for HostedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostedFile")
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

impl HostedFile {
    /// The file's bytes.
    #[must_use]
    pub fn bytes(&self) -> &Arc<Vec<u8>> {
        &self.bytes
    }

    /// The SHA-256 of the file, computed the first time it is asked.
    #[must_use]
    pub fn sha256(&self) -> [u8; 32] {
        *self
            .sha256
            .get_or_init(|| Sha256::digest(self.bytes.as_slice()).into())
    }
}

/// What a lookup among the hosted faces gives.
#[derive(Debug, Clone)]
pub enum HostedLookup {
    /// The face, parsed from the file the host supplied.
    Face {
        /// The face.
        face: Arc<FontFace>,
        /// The file it was parsed from.
        file: Arc<HostedFile>,
    },
    /// The index holds the face and its file has not arrived.
    Waiting(WaitingFace),
    /// No face of the index answers, or its file was given up or does not parse.
    Absent,
}

/// What the host has supplied so far, shared by every reading of the index.
#[derive(Default)]
pub(super) struct Store {
    pub(super) state: Mutex<StoreState>,
    pub(super) arrivals: AtomicU64,
}

#[derive(Default)]
pub(super) struct StoreState {
    pub(super) files: BTreeMap<String, Arc<HostedFile>>,
    /// Faces parsed from the files, by file and place in it; `None` records a face that does
    /// not parse.
    pub(super) faces: BTreeMap<(String, u32), Option<Arc<FontFace>>>,
    /// Files asked for that have not arrived and were not given up.
    pub(super) pending: BTreeSet<String>,
    /// Files the host gave up on, with why.
    pub(super) failed: BTreeMap<String, String>,
    /// Faces that did not parse, with why.
    pub(super) refused: Vec<String>,
}

impl Store {
    pub(super) fn state(&self) -> MutexGuard<'_, StoreState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn read(&self, entry: &HostedFace) -> HostedLookup {
        let mut state = self.state();
        let key = (entry.file.clone(), entry.face_index);
        if state.failed.contains_key(&entry.file) {
            return HostedLookup::Absent;
        }
        let Some(file) = state.files.get(&entry.file).cloned() else {
            state.pending.insert(entry.file.clone());
            return HostedLookup::Waiting(WaitingFace {
                file: entry.file.clone(),
                group: HOSTED_GROUP.to_string(),
            });
        };
        state.pending.remove(&entry.file);
        if let Some(held) = state.faces.get(&key) {
            return held
                .clone()
                .map_or(HostedLookup::Absent, |face| HostedLookup::Face {
                    face,
                    file: Arc::clone(&file),
                });
        }
        let parsed = FontFace::from_shared(Arc::clone(&file.bytes), entry.face_index);
        let face = match parsed {
            Ok(face) => Some(Arc::new(face)),
            Err(error) => {
                state.refused.push(format!(
                    "hosted font {} face {} does not parse: {error}",
                    entry.file, entry.face_index
                ));
                None
            }
        };
        state.faces.insert(key, face.clone());
        face.map_or(HostedLookup::Absent, |face| HostedLookup::Face {
            face,
            file,
        })
    }
}

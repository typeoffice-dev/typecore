//! A package read with its binary parts left in it: every binary part (pictures, media, fonts,
//! embedded packages) inflated once to learn its identity and length and then let go, and
//! inflated again from where the package lives when it is first used. The product reads the
//! XML parts.
//!
//! The package lives in memory ([`PackageBytes`], shared and not copied) or in a file that is
//! read again for each part. A part read again is checked against the identity it was read
//! with by the asset store that holds it, so a file changed since it was opened is refused,
//! never taken for the document's.
//!
//! Bound: per binary part its name, identity and length; one part's bytes while it is
//! inflated. Every part counts against the package's [`ReadLimits`] when it is opened.

use std::collections::BTreeMap;
use std::fmt;
#[cfg(not(target_arch = "wasm32"))]
use std::fs::{self, File};
#[cfg(not(target_arch = "wasm32"))]
use std::io::BufReader;
use std::io::{self, Cursor, Read, Seek};
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use typecore_model::assets::{AssetId, AssetSource};
use zip::ZipArchive;

use crate::compound;
use crate::limits::{self, Limit, LimitExceeded, ReadLimits, UnzipError};

/// A package's bytes held in memory and shared by everything read from them; made from a
/// `Vec<u8>` or an `Arc<[u8]>` without copying it.
#[derive(Clone)]
pub struct PackageBytes(Arc<dyn AsRef<[u8]> + Send + Sync>);

impl From<Vec<u8>> for PackageBytes {
    fn from(bytes: Vec<u8>) -> Self {
        PackageBytes(Arc::new(bytes))
    }
}

impl From<Arc<[u8]>> for PackageBytes {
    fn from(bytes: Arc<[u8]>) -> Self {
        PackageBytes(Arc::new(bytes))
    }
}

impl AsRef<[u8]> for PackageBytes {
    fn as_ref(&self) -> &[u8] {
        (*self.0).as_ref()
    }
}

impl fmt::Debug for PackageBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PackageBytes({} bytes)", self.as_ref().len())
    }
}

/// Where a package is read from, and its binary parts read again.
#[derive(Debug, Clone)]
pub enum PackageOrigin {
    /// Bytes held in memory.
    Memory(PackageBytes),
    /// A file, opened again for each part read from it.
    #[cfg(not(target_arch = "wasm32"))]
    File(PathBuf),
}

/// A reader over a package.
pub trait ReadSeek: Read + Seek + Send {}

impl<T: Read + Seek + Send> ReadSeek for T {}

impl PackageOrigin {
    /// A reader over the package from its start.
    ///
    /// # Errors
    ///
    /// The file cannot be opened.
    pub fn reader(&self) -> io::Result<Box<dyn ReadSeek>> {
        match self {
            PackageOrigin::Memory(bytes) => Ok(Box::new(Cursor::new(bytes.clone()))),
            #[cfg(not(target_arch = "wasm32"))]
            PackageOrigin::File(path) => Ok(Box::new(BufReader::new(File::open(path)?))),
        }
    }

    /// The whole package, read within the input limit.
    ///
    /// # Errors
    ///
    /// The file cannot be read, or passes the input limit.
    #[cfg_attr(target_arch = "wasm32", expect(unused_variables))]
    pub fn whole(&self, limits: &ReadLimits) -> Result<Vec<u8>, UnzipError> {
        match self {
            PackageOrigin::Memory(bytes) => Ok(bytes.as_ref().to_vec()),
            #[cfg(not(target_arch = "wasm32"))]
            PackageOrigin::File(path) => {
                if fs::metadata(path).map_err(UnzipError::Io)?.len() > limits.input_bytes {
                    return Err(UnzipError::Limit(LimitExceeded {
                        limit: Limit::InputBytes,
                        part: None,
                        bound: limits.input_bytes,
                    }));
                }
                Ok(fs::read(path).map_err(UnzipError::Io)?)
            }
        }
    }

    /// The whole package when it starts as a compound file does (an encrypted package or a
    /// binary presentation), read within the input limit; `None` for a ZIP, of which only the
    /// first bytes are read.
    ///
    /// # Errors
    ///
    /// The file cannot be read, or passes the input limit.
    #[cfg_attr(target_arch = "wasm32", expect(unused_variables))]
    pub fn compound_bytes(&self, limits: &ReadLimits) -> Result<Option<PackageBytes>, UnzipError> {
        match self {
            PackageOrigin::Memory(bytes) => {
                Ok(compound::starts_as_compound(bytes.as_ref()).then(|| bytes.clone()))
            }
            #[cfg(not(target_arch = "wasm32"))]
            PackageOrigin::File(path) => {
                let mut file = File::open(path).map_err(UnzipError::Io)?;
                let mut header = Vec::new();
                file.by_ref()
                    .take(compound::SIGNATURE.len() as u64)
                    .read_to_end(&mut header)
                    .map_err(UnzipError::Io)?;
                if !compound::starts_as_compound(&header) {
                    return Ok(None);
                }
                if file.metadata().map_err(UnzipError::Io)?.len() > limits.input_bytes {
                    return Err(UnzipError::Limit(LimitExceeded {
                        limit: Limit::InputBytes,
                        part: None,
                        bound: limits.input_bytes,
                    }));
                }
                Ok(Some(fs::read(path).map_err(UnzipError::Io)?.into()))
            }
        }
    }
}

/// A binary part as reading left it: its identity and the bytes it inflates to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeferredPart {
    pub id: AssetId,
    pub len: u64,
}

/// The binary parts of a package read with them left in it, inflated from where the package
/// lives each time one is read; as an [`AssetSource`] it reads a part by its name.
pub struct DeferredParts {
    origin: PackageOrigin,
    limits: ReadLimits,
    parts: BTreeMap<String, DeferredPart>,
    /// The archive of a package in memory, its directory parsed at the first read for every
    /// read after it.
    zip: Mutex<Option<ZipArchive<Box<dyn ReadSeek>>>>,
    /// How many times each part was inflated after the package was opened.
    reads: Mutex<BTreeMap<String, u64>>,
}

/// The guard of `mutex`, also when a thread panicked holding it: every value behind these
/// locks is whole between two statements.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl DeferredParts {
    /// The binary parts `parts` of the package at `origin`, read within `limits`.
    pub fn new(
        origin: PackageOrigin,
        limits: ReadLimits,
        parts: BTreeMap<String, DeferredPart>,
    ) -> Self {
        DeferredParts {
            origin,
            limits,
            parts,
            zip: Mutex::new(None),
            reads: Mutex::new(BTreeMap::new()),
        }
    }

    /// The binary part `name`, as reading left it.
    pub fn get(&self, name: &str) -> Option<DeferredPart> {
        self.parts.get(name).copied()
    }

    /// The names of the binary parts, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    /// The bytes the binary part `name` inflates to, held whole: refused past the limit on a
    /// part loaded whole the package was read with by the length it was read with, and bounded
    /// by it while it inflates. The bytes are not checked against the part's identity here; the asset
    /// store that loads them checks them.
    ///
    /// # Errors
    ///
    /// The package holds no binary part `name`, cannot be read again, or the part passes the
    /// limit on a part loaded whole.
    pub fn inflate(&self, name: &str) -> Result<Vec<u8>, UnzipError> {
        let Some(part) = self.parts.get(name) else {
            return Err(UnzipError::Zip(format!("no binary part {name}")));
        };
        let bound = self.limits.loaded_part_bytes;
        if part.len > bound {
            return Err(UnzipError::Limit(LimitExceeded {
                limit: Limit::LoadedPartBytes,
                part: Some(name.to_owned()),
                bound,
            }));
        }
        let mut zip = lock(&self.zip);
        let mut archive = match zip.take() {
            Some(archive) => archive,
            None => {
                limits::open_reader(self.origin.reader().map_err(UnzipError::Io)?, &self.limits)?
            }
        };
        let bytes = limits::part(&mut archive, name, bound);
        // Bytes in memory never change, so their directory is parsed once; a file is opened
        // and its directory parsed again for each read, so a file written again since is read
        // as it is now.
        if matches!(self.origin, PackageOrigin::Memory(_)) {
            *zip = Some(archive);
        }
        drop(zip);
        let bytes = bytes?.ok_or_else(|| UnzipError::Zip(format!("no binary part {name}")))?;
        *lock(&self.reads).entry(name.to_owned()).or_default() += 1;
        Ok(bytes)
    }

    /// How many times the part `name` was inflated since the package was read.
    pub fn reads(&self, name: &str) -> u64 {
        lock(&self.reads).get(name).copied().unwrap_or(0)
    }
}

impl fmt::Debug for DeferredParts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeferredParts")
            .field("origin", &self.origin)
            .field("parts", &self.parts)
            .finish_non_exhaustive()
    }
}

impl AssetSource for DeferredParts {
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        self.inflate(name).map_err(|e| e.to_string())
    }
}

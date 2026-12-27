//! What the checks of one document keep between runs beside the review: the fixes made for each
//! diagnostic, kept by the bytes of the file the diagnostic is at, the build's own diagnostics
//! as the last check shared them, and the digests of the files that are not modules.
//!
//! A check's diagnostics are shared ([`Arc`]): the product's passes hand on the diagnostics
//! they made before for what an edit did not change, and a diagnostic handed on is given the
//! fixes it had by pointer, so a check after an edit makes and compares the diagnostics of
//! what the edit changed alone.
//!
//! A module's content reaches a check through the build alone, and every pass that reads the
//! build keeps what it read by part hash ([`Built::parts`](typecore_doc::Built)):
//! the review, the glossary review and the plan check. The fixes read a module's text itself,
//! so they are kept with that text. The files that are not modules (the document's fonts, its
//! media, its configuration, plan and glossary) reach the measures and the readings no part
//! hash covers, so they are told apart by a digest.
//!
//! Bound: one copy of each file a diagnostic of the last check was at, with that check's
//! diagnostics with and without their fixes; the build's diagnostics of the last check; one
//! digest per file that is not a module.

use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use typecore_doc::Changed;
use typecore_doc::{Files, is_module};
use typecore_registry::Node;
use typecore_registry::{Code, Diagnostic, Fix};

use crate::fixes;

/// A digest of a file's bytes, for telling a changed file from one checked before.
fn digest(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    hasher.finish()
}

/// The digests of the files of the last check that are not modules.
#[derive(Default)]
pub struct FileDigests {
    /// Each such file's digest at the last check; none before the first.
    last: Option<BTreeMap<String, u64>>,
    /// Files digested so far.
    digested: u64,
}

impl FileDigests {
    /// The files that are not modules changed since the last check, every file at the first.
    /// A module's change is left out: what the check keeps of it is kept by part hash.
    pub fn changed(&mut self, files: &Files) -> Changed {
        let digests: BTreeMap<String, u64> = files
            .iter()
            .filter(|(path, _)| !is_module(path))
            .map(|(path, bytes)| (path.clone(), digest(bytes)))
            .collect();
        self.digested += digests.len() as u64;
        let changed = match &self.last {
            None => Changed::All,
            Some(last) => Changed::Files(
                digests
                    .keys()
                    .chain(last.keys())
                    .filter(|path| digests.get(*path) != last.get(*path))
                    .cloned()
                    .collect(),
            ),
        };
        self.last = Some(digests);
        changed
    }

    /// How many files were digested.
    pub fn digested(&self) -> u64 {
        self.digested
    }
}

/// The fixes of the diagnostics at one file, with the bytes they were made from.
struct FileFixes {
    bytes: Option<Vec<u8>>,
    /// Each diagnostic as the check gave it, without fixes, and as it was handed on, with
    /// them.
    given: Vec<Given>,
}

/// One diagnostic as a check gave it and as it was handed on with its fixes.
#[derive(Clone)]
struct Given {
    without: Arc<Diagnostic>,
    with: Arc<Diagnostic>,
}

/// The fixes of one file while a check gives them: the last check's, where the file's bytes
/// are unchanged, each taken once, and this check's.
struct Giving {
    bytes: Option<Vec<u8>>,
    /// The last check's, by the diagnostic it was given, where the bytes are unchanged.
    by_pointer: HashMap<*const Diagnostic, usize>,
    last: Vec<Option<Given>>,
    /// Where in `last` the next diagnostic is looked for first: a file's diagnostics come in
    /// the order the last check gave them.
    next: usize,
    now: Vec<Given>,
}

impl Giving {
    fn new(bytes: Option<Vec<u8>>, last: Vec<Given>) -> Self {
        Giving {
            bytes,
            by_pointer: last
                .iter()
                .enumerate()
                .map(|(i, g)| (Arc::as_ptr(&g.without), i))
                .collect(),
            last: last.into_iter().map(Some).collect(),
            next: 0,
            now: Vec::new(),
        }
    }

    /// `d` with the fixes kept for it, taken out of the last check's (the very diagnostic
    /// first, then one equal to it) or found among this check's.
    fn take(&mut self, d: &Arc<Diagnostic>, compared: &mut u64) -> Option<Arc<Diagnostic>> {
        let at = self
            .by_pointer
            .get(&Arc::as_ptr(d))
            .copied()
            .filter(|&i| self.last[i].is_some())
            .or_else(|| {
                (self.next..self.last.len())
                    .chain(0..self.next.min(self.last.len()))
                    .find(|&i| {
                        self.last[i].as_ref().is_some_and(|g| {
                            *compared += 1;
                            *g.without == **d
                        })
                    })
            });
        if let Some(given) = at.and_then(|i| {
            self.next = i + 1;
            self.last[i].take()
        }) {
            let with = Arc::clone(&given.with);
            self.now.push(Given {
                without: Arc::clone(d),
                with: given.with,
            });
            return Some(with);
        }
        let with = self
            .now
            .iter()
            .find(|g| {
                *compared += 1;
                *g.without == **d
            })
            .map(|g| Arc::clone(&g.with))?;
        self.now.push(Given {
            without: Arc::clone(d),
            with: Arc::clone(&with),
        });
        Some(with)
    }
}

/// `d` with `fixes`, shared as it is where there are none.
fn with_fixes(d: &Arc<Diagnostic>, fixes: Vec<Fix>) -> Arc<Diagnostic> {
    if fixes.is_empty() {
        return Arc::clone(d);
    }
    let mut out = Diagnostic::clone(d);
    out.fixes = fixes;
    Arc::new(out)
}

/// The fixes made for the diagnostics of the last check ([`fixes::attach`]).
#[derive(Default)]
pub struct KeptFixes {
    by_file: BTreeMap<String, FileFixes>,
    /// Diagnostics whose fixes were made rather than taken from the last check.
    made: u64,
    /// Diagnostics compared with one of the last check's to find its fixes: those not handed
    /// on by pointer.
    compared: u64,
}

impl KeptFixes {
    /// Gives each of `diagnostics` without fixes the ones [`fixes::attach`] gives it, taking
    /// the fixes of a diagnostic the last check had at a file whose bytes are unchanged: by
    /// pointer where the check hands on the diagnostic it gave before, else by an equal one.
    /// Only the fixes that read the file are kept ([`fixes::reads_file`]); the others are made
    /// at once, as is a `unit-missing` fix, which reads the document's authoring unit from the
    /// whole of `tree`. A diagnostic that gets no fixes is handed on as it is.
    pub fn attach(
        &mut self,
        files: &Files,
        tree: Option<&Node>,
        diagnostics: &mut [Arc<Diagnostic>],
    ) {
        let mut last = std::mem::take(&mut self.by_file);
        let mut giving: BTreeMap<String, Giving> = BTreeMap::new();
        for d in diagnostics.iter_mut().filter(|d| d.fixes.is_empty()) {
            let file = match &d.source {
                Some(source) if fixes::reads_file(d) && d.code != Code::UnitMissing => {
                    source.file.as_str()
                }
                _ => {
                    let fixes = fixes::fixes_of(files, tree, d);
                    *d = with_fixes(d, fixes);
                    continue;
                }
            };
            if !giving.contains_key(file) {
                let bytes = files.get(file);
                let entry = match last.remove(file) {
                    Some(kept) if kept.bytes.as_ref() == bytes => {
                        Giving::new(kept.bytes, kept.given)
                    }
                    _ => Giving::new(bytes.cloned(), Vec::new()),
                };
                giving.insert(file.to_string(), entry);
            }
            let Some(entry) = giving.get_mut(file) else {
                continue;
            };
            let with = match entry.take(d, &mut self.compared) {
                Some(with) => with,
                None => {
                    self.made += 1;
                    let with = with_fixes(d, fixes::fixes_of(files, tree, d));
                    entry.now.push(Given {
                        without: Arc::clone(d),
                        with: Arc::clone(&with),
                    });
                    with
                }
            };
            *d = with;
        }
        self.by_file = giving
            .into_iter()
            .map(|(file, g)| {
                (
                    file,
                    FileFixes {
                        bytes: g.bytes,
                        given: g.now,
                    },
                )
            })
            .collect();
    }

    /// How many diagnostics had their fixes made rather than taken from the last check.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// How many diagnostics were compared with the last check's to find their fixes rather
    /// than found by pointer.
    pub fn compared(&self) -> u64 {
        self.compared
    }

    /// The diagnostics whose fixes are kept, and the files kept with them.
    pub fn held(&self) -> (usize, usize) {
        let fixes = self.by_file.values().map(|f| f.given.len()).sum();
        (fixes, self.by_file.len())
    }
}

/// How many of the last check's diagnostics a build's diagnostic is looked for past the place
/// it stood: a slide inserted or removed shifts the build's diagnostics by its own few.
const SHIFT: usize = 8;

/// The build's own diagnostics as the last check shared them, so that a build which found each of
/// them anew hands on the ones the last check had, whose fixes are then found by pointer.
#[derive(Default)]
pub struct KeptBuilt {
    last: Vec<Arc<Diagnostic>>,
    /// Diagnostics the last check did not have.
    copied: u64,
}

impl KeptBuilt {
    /// `diagnostics`, the build's: each one that is or equals the last check's diagnostic where
    /// it stood (or a few places on) is that one, every other is the build's own.
    pub fn shared(&mut self, diagnostics: &[Arc<Diagnostic>]) -> Vec<Arc<Diagnostic>> {
        let mut at = 0;
        let mut out = Vec::with_capacity(diagnostics.len());
        for d in diagnostics {
            let near = at..self.last.len().min(at + SHIFT);
            let is = |i: &usize| Arc::ptr_eq(&self.last[*i], d);
            let found = near
                .clone()
                .find(is)
                .or_else(|| near.clone().find(|&i| self.last[i] == *d));
            match found {
                Some(i) => {
                    out.push(Arc::clone(&self.last[i]));
                    at = i + 1;
                }
                None => {
                    self.copied += 1;
                    out.push(Arc::clone(d));
                }
            }
        }
        self.last = out.clone();
        out
    }

    /// How many of the build's diagnostics the last check did not have.
    pub fn copied(&self) -> u64 {
        self.copied
    }
}

//! What the checks of one document keep between runs beside the review: the fixes made for each
//! diagnostic, kept by the bytes of the file the diagnostic is at, and the digests of the
//! files that are not modules.
//!
//! A module's content reaches a check through the build alone, and every pass that reads the
//! build keeps what it read by part hash ([`Built::parts`](typecore_doc::Built)):
//! the review, the glossary review and the plan check. The fixes read a module's text itself,
//! so they are kept with that text. The files that are not modules (the document's fonts, its
//! media, its configuration, plan and glossary) reach the measures and the readings no part
//! hash covers, so they are told apart by a digest.
//!
//! Bound: one copy of each file a diagnostic of the last check was at, with that check's
//! fixes of its diagnostics; one digest per file that is not a module.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};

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
    /// Each diagnostic, without fixes, and the fixes made for it.
    fixes: Vec<(Diagnostic, Vec<Fix>)>,
}

/// The fixes of one file while a check gives them: the last check's, where the file's bytes
/// are unchanged, each taken once, and this check's.
struct Giving {
    bytes: Option<Vec<u8>>,
    last: Vec<Option<(Diagnostic, Vec<Fix>)>>,
    /// Where in `last` the next diagnostic is looked for first: a file's diagnostics come in
    /// the order the last check gave them.
    next: usize,
    now: Vec<(Diagnostic, Vec<Fix>)>,
}

impl Giving {
    /// The fixes kept for `d`, taken out of the last check's or found among this check's.
    fn take(&mut self, d: &Diagnostic) -> Option<Vec<Fix>> {
        let at = (self.next..self.last.len())
            .chain(0..self.next.min(self.last.len()))
            .find(|&i| self.last[i].as_ref().is_some_and(|(seen, _)| seen == d));
        if let Some((seen, fixes)) = at.and_then(|i| {
            self.next = i + 1;
            self.last[i].take()
        }) {
            self.now.push((seen, fixes.clone()));
            return Some(fixes);
        }
        let fixes = self
            .now
            .iter()
            .find(|(seen, _)| seen == d)
            .map(|(_, fixes)| fixes.clone())?;
        self.now.push((d.clone(), fixes.clone()));
        Some(fixes)
    }
}

/// The fixes made for the diagnostics of the last check ([`fixes::attach`]).
#[derive(Default)]
pub struct KeptFixes {
    by_file: BTreeMap<String, FileFixes>,
    /// Diagnostics whose fixes were made rather than taken from the last check.
    made: u64,
}

impl KeptFixes {
    /// Gives each of `diagnostics` without fixes the ones [`fixes::attach`] gives it, taking
    /// the fixes of a diagnostic the last check had at a file whose bytes are unchanged. Only
    /// the fixes that read the file are kept ([`fixes::reads_file`]); the others are made at
    /// once, as is a `unit-missing` fix, which reads the document's authoring unit from the
    /// whole of `tree`.
    pub fn attach(&mut self, files: &Files, tree: Option<&Node>, diagnostics: &mut [Diagnostic]) {
        let mut last = std::mem::take(&mut self.by_file);
        let mut giving: BTreeMap<String, Giving> = BTreeMap::new();
        for d in diagnostics.iter_mut().filter(|d| d.fixes.is_empty()) {
            let file = match &d.source {
                Some(source) if fixes::reads_file(d) && d.code != Code::UnitMissing => {
                    source.file.as_str()
                }
                _ => {
                    d.fixes = fixes::fixes_of(files, tree, d);
                    continue;
                }
            };
            if !giving.contains_key(file) {
                let bytes = files.get(file);
                let entry = match last.remove(file) {
                    Some(kept) if kept.bytes.as_ref() == bytes => Giving {
                        bytes: kept.bytes,
                        last: kept.fixes.into_iter().map(Some).collect(),
                        next: 0,
                        now: Vec::new(),
                    },
                    _ => Giving {
                        bytes: bytes.cloned(),
                        last: Vec::new(),
                        next: 0,
                        now: Vec::new(),
                    },
                };
                giving.insert(file.to_string(), entry);
            }
            let Some(entry) = giving.get_mut(file) else {
                continue;
            };
            d.fixes = match entry.take(d) {
                Some(fixes) => fixes,
                None => {
                    self.made += 1;
                    let made = fixes::fixes_of(files, tree, d);
                    entry.now.push((d.clone(), made.clone()));
                    made
                }
            };
        }
        self.by_file = giving
            .into_iter()
            .map(|(file, g)| {
                (
                    file,
                    FileFixes {
                        bytes: g.bytes,
                        fixes: g.now,
                    },
                )
            })
            .collect();
    }

    /// How many diagnostics had their fixes made rather than taken from the last check.
    pub fn made(&self) -> u64 {
        self.made
    }

    /// The diagnostics whose fixes are kept, and the files kept with them.
    pub fn held(&self) -> (usize, usize) {
        let fixes = self.by_file.values().map(|f| f.fixes.len()).sum();
        (fixes, self.by_file.len())
    }
}

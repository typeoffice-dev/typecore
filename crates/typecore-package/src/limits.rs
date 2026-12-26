//! Bounds on what reading a ZIP package costs: the package's own bytes, bytes per part, bytes per XML part, bytes
//! over the package, bytes over its XML parts, bytes of a part's name, end records the archive reader may try, entries, and relationships per
//! relationships part. A package past a bound is refused with
//! a [`LimitExceeded`] naming the bound and the part; inflating stops at the bound, so a part
//! that inflates past it costs no more than the bound in memory and time.

use std::fmt;
use std::io::{self, Cursor, Read, Seek, SeekFrom};

use quick_xml::Reader;
use quick_xml::events::Event;
use typecore_model::assets::AssetId;
use zip::ZipArchive;
use zip::read::{ArchiveOffset, Config, ZipFile};

/// What reading a package may inflate. [`ReadLimits::default`] is what every reader in the
/// apps passes; its values and their margins over the corpus are in
/// `docs/design/model.md`, 「읽기 한도」.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    /// Bytes of the package itself, judged before its central directory is parsed: parsing
    /// it costs memory in proportion to these bytes.
    pub input_bytes: u64,
    /// Bytes one part inflates to.
    pub part_bytes: u64,
    /// Bytes one XML part ([`is_xml`]) inflates to, counted by [`xml_weight`]. An XML part is
    /// parsed into the model, which holds a multiple of its bytes, so it is bounded below
    /// [`ReadLimits::part_bytes`].
    pub xml_part_bytes: u64,
    /// Bytes every part of the package inflates to together.
    pub total_bytes: u64,
    /// Bytes one binary part loaded whole inflates to, for a package read with its binary
    /// parts left in it ([`read_deferred`](crate::read_deferred)): a part inflated again to be
    /// held whole (a picture, an embedded font, a preview), refused past it by the size it was
    /// read with before it is inflated and bounded while it inflates. Opening the package
    /// hashes a part within [`ReadLimits::part_bytes`] and holds none of it, so a part played
    /// from the package rather than loaded whole (a video) is bounded by that limit alone.
    pub loaded_part_bytes: u64,
    /// Bytes the files of a deck read from such a package hold together once one is loaded
    /// whole: the least recently loaded are released to make room, and a part that does not
    /// fit beside what cannot be released is refused.
    pub loaded_bytes: u64,
    /// Bytes every XML part of the package inflates to together, counted by [`xml_weight`]: what
    /// the model parsed from them holds is a multiple of this.
    pub total_xml_bytes: u64,
    /// Bytes from the start of the central directory an end record points the archive reader
    /// at to the end of the package: what parsing that directory may read, judged for every
    /// end record before any directory is parsed.
    pub directory_bytes: u64,
    /// End-of-central-directory signatures in the window at the end of the package the
    /// archive reader searches. The reader tries each until one leads to a central directory
    /// it can parse, parsing a directory for every one it tries, so this bounds how many times
    /// over opening may parse the input.
    pub end_records: u64,
    /// Entries the package's central directory holds, folders included.
    pub entries: u64,
    /// `Relationship` elements one relationships part holds.
    pub relationships: u64,
}

/// [`ReadLimits::input_bytes`]'s default: 4 GiB, twice the package limit.
pub const INPUT_BYTES: u64 = 4 << 30;
/// [`ReadLimits::part_bytes`]'s default: 1 GiB, room for an embedded full-length video.
pub const PART_BYTES: u64 = 1 << 30;
/// [`ReadLimits::xml_part_bytes`]'s default: 16 MiB, about twenty-five times the largest XML
/// part of the corpus.
pub const XML_PART_BYTES: u64 = 16 << 20;
/// [`ReadLimits::total_bytes`]'s default: 2 GiB, two such videos.
pub const TOTAL_BYTES: u64 = 2 << 30;
/// [`ReadLimits::total_xml_bytes`]'s default: 32 MiB, about twenty-two times the most XML
/// one package of the corpus holds.
pub const TOTAL_XML_BYTES: u64 = 32 << 20;
/// [`ReadLimits::directory_bytes`]'s default: 64 MiB, room for as many entries as the entry
/// limit allows, each with a long name.
pub const DIRECTORY_BYTES: u64 = 64 << 20;
/// [`ReadLimits::end_records`]'s default: 8. A package holds one end record; a ZIP stored
/// uncompressed near the end of the package, an embedded workbook, adds its own.
pub const END_RECORDS: u64 = 8;
/// [`ReadLimits::entries`]'s default: the most entries a ZIP without ZIP64 records holds.
pub const ENTRIES: u64 = 65_535;
/// [`ReadLimits::relationships`]'s default: as many relationships as the package may hold
/// entries.
pub const RELATIONSHIPS: u64 = 65_535;

/// The most bytes the name of an entry holds, about sixty times the longest name of a part in the
/// corpus: what refers to a part (a relationship, a content type, a report) states its name again,
/// so a name costs a multiple of its bytes. A file name of 255 characters, each written as nine
/// (`%EA%B0%80`), is within it.
pub const NAME_BYTES: u64 = 4096;

/// The bytes an element counts as at least toward the XML limits, its attributes aside: the model
/// holds about as much of an element written in four bytes as of one written in forty.
pub const ELEMENT_BYTES: u64 = 20;

/// The bytes an attribute counts as at least toward the XML limits, beside its element: a reader
/// holds a name, a value and a namespace for one written in six bytes as for a longer one.
pub const ATTRIBUTE_BYTES: u64 = 10;

/// What the XML part `xml` counts as toward the XML limits: its bytes, or [`ELEMENT_BYTES`] for
/// each of its elements and [`ATTRIBUTE_BYTES`] for each of their attributes where that is more.
/// The XML of a corpus deck counts as 1.15 times its bytes at most.
///
/// The part is read by the parser its model is read by, so a tag inside a comment, a character
/// data section or a value counts as what it is to that parser: text. Where the part is not well
/// formed the parser stops, and so does the count.
pub fn xml_weight(xml: &[u8]) -> u64 {
    let mut reader = Reader::from_reader(xml);
    // An end tag that does not match is an error of the document's order alone: a reader that
    // looks for single elements goes on past it.
    let config = reader.config_mut();
    config.check_end_names = false;
    config.allow_unmatched_ends = true;
    let mut held = 0_u64;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) => {
                let attributes = e.attributes().with_checks(false).count() as u64;
                held = held
                    .saturating_add(ELEMENT_BYTES)
                    .saturating_add(attributes.saturating_mul(ATTRIBUTE_BYTES));
            }
            Ok(Event::Eof) | Err(_) => return held.max(xml.len() as u64),
            Ok(_) => {}
        }
    }
}

impl Default for ReadLimits {
    fn default() -> Self {
        ReadLimits {
            input_bytes: INPUT_BYTES,
            part_bytes: PART_BYTES,
            xml_part_bytes: XML_PART_BYTES,
            total_bytes: TOTAL_BYTES,
            loaded_part_bytes: PART_BYTES,
            loaded_bytes: TOTAL_BYTES,
            total_xml_bytes: TOTAL_XML_BYTES,
            directory_bytes: DIRECTORY_BYTES,
            end_records: END_RECORDS,
            entries: ENTRIES,
            relationships: RELATIONSHIPS,
        }
    }
}

/// Which of [`ReadLimits`]'s bounds a package passed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    InputBytes,
    PartBytes,
    XmlPartBytes,
    TotalBytes,
    LoadedPartBytes,
    TotalXmlBytes,
    DirectoryBytes,
    EndRecords,
    Entries,
    /// An entry's name past [`NAME_BYTES`].
    NameBytes,
    Relationships,
}

/// A package past one of its [`ReadLimits`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitExceeded {
    pub limit: Limit,
    /// The part reading stopped at; `None` for [`Limit::InputBytes`],
    /// [`Limit::DirectoryBytes`], [`Limit::EndRecords`], [`Limit::Entries`] and
    /// [`Limit::NameBytes`], bounds on the package.
    pub part: Option<String>,
    /// The bound passed.
    pub bound: u64,
}

impl fmt::Display for LimitExceeded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let part = self.part.as_deref().unwrap_or("");
        let bound = self.bound;
        match self.limit {
            Limit::InputBytes => write!(
                f,
                "read limit: the package is larger than the input limit of {bound} bytes"
            ),
            Limit::PartBytes => write!(
                f,
                "read limit: the part {part} inflates past the part limit of {bound} bytes"
            ),
            Limit::XmlPartBytes => write!(
                f,
                "read limit: the XML part {part} inflates past the XML part limit of {bound} bytes"
            ),
            Limit::TotalBytes => write!(
                f,
                "read limit: the package inflates past the package limit of {bound} bytes at \
                 the part {part}"
            ),
            Limit::LoadedPartBytes => write!(
                f,
                "read limit: the part {part} is larger than the limit of {bound} bytes on a part \
                 loaded whole"
            ),
            Limit::TotalXmlBytes => write!(
                f,
                "read limit: the XML parts of the package inflate past the XML limit of {bound} \
                 bytes at the part {part}"
            ),
            Limit::DirectoryBytes => write!(
                f,
                "read limit: the package's central directory spans more than the directory \
                 limit of {bound} bytes"
            ),
            Limit::EndRecords => write!(
                f,
                "read limit: the package ends in more than the limit of {bound} end of central \
                 directory records"
            ),
            Limit::Entries => write!(
                f,
                "read limit: the package holds more than the entry limit of {bound} entries"
            ),
            Limit::NameBytes => write!(
                f,
                "read limit: the package holds an entry whose name is longer than the limit of \
                 {bound} bytes"
            ),
            Limit::Relationships => write!(
                f,
                "read limit: the part {part} holds more than the limit of {bound} relationships"
            ),
        }
    }
}

impl std::error::Error for LimitExceeded {}

/// A failure to unzip a package within its limits.
#[derive(Debug)]
pub enum UnzipError {
    Zip(String),
    Io(io::Error),
    Limit(LimitExceeded),
}

impl fmt::Display for UnzipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UnzipError::Zip(m) => write!(f, "zip: {m}"),
            UnzipError::Io(e) => write!(f, "io: {e}"),
            UnzipError::Limit(e) => write!(f, "{e}"),
        }
    }
}

fn exceeded(limit: Limit, part: Option<&str>, bound: u64) -> UnzipError {
    UnzipError::Limit(LimitExceeded {
        limit,
        part: part.map(str::to_owned),
        bound,
    })
}

/// The end-of-central-directory signature (APPNOTE 4.3.16).
const EOCD: &[u8; 4] = b"PK\x05\x06";
/// Bytes at the end of a package that hold every end record the archive reader tries: the
/// record and its comment of at most 0xFFFF bytes, with room to spare over the window the
/// reader computes.
const EOCD_WINDOW: usize = (1 << 16) + 64;

/// Opens `bytes` as a ZIP whose central directory holds at most `limits.entries` entries.
/// A package larger than `limits.input_bytes` is refused before anything of it is read. The
/// end records the reader may try are counted first, so it parses a directory at most
/// `limits.end_records` times, and each is read before any directory is parsed: one that
/// states more entries than `limits.entries`, or points at a directory further than
/// `limits.directory_bytes` from the end, is refused. The archive starts at the package's
/// first byte, as every PPTX does, so the reader searches no signature over the package; a
/// parse reads the directory from where its end record points, and costs time and memory in
/// proportion to the directory, not to the package. The entry count is the reader's own,
/// read once it has parsed the directory and before any entry is read or inflated.
fn open<'a>(
    bytes: &'a [u8],
    limits: &ReadLimits,
) -> Result<ZipArchive<Cursor<&'a [u8]>>, UnzipError> {
    open_reader(Cursor::new(bytes), limits)
}

/// The archive of `bytes`, opened within `limits` as reading opens it, for a writer that
/// copies its entries as stored.
pub fn open_archive<'a>(
    bytes: &'a [u8],
    limits: &ReadLimits,
) -> Result<ZipArchive<Cursor<&'a [u8]>>, UnzipError> {
    open(bytes, limits)
}

/// [`open`] over the package `reader` reads: its length and the window at its end are read
/// first, then the archive reader parses its directory.
pub fn open_reader<R: Read + Seek>(
    mut reader: R,
    limits: &ReadLimits,
) -> Result<ZipArchive<R>, UnzipError> {
    let len = reader.seek(SeekFrom::End(0)).map_err(UnzipError::Io)?;
    if len > limits.input_bytes {
        return Err(exceeded(Limit::InputBytes, None, limits.input_bytes));
    }
    let start = len.saturating_sub(EOCD_WINDOW as u64);
    reader
        .seek(SeekFrom::Start(start))
        .map_err(UnzipError::Io)?;
    let mut window = vec![0; usize::try_from(len - start).unwrap_or(EOCD_WINDOW)];
    reader.read_exact(&mut window).map_err(UnzipError::Io)?;
    let records: Vec<usize> = window
        .windows(EOCD.len())
        .enumerate()
        .filter(|(_, w)| w == EOCD)
        .map(|(at, _)| at)
        .collect();
    if records.len() as u64 > limits.end_records {
        return Err(exceeded(Limit::EndRecords, None, limits.end_records));
    }
    for at in records {
        let Some(directory) = stated_directory(&mut reader, &window, start, at, len)? else {
            continue;
        };
        if directory.entries > limits.entries {
            return Err(exceeded(Limit::Entries, None, limits.entries));
        }
        if len - directory.start > limits.directory_bytes {
            return Err(exceeded(
                Limit::DirectoryBytes,
                None,
                limits.directory_bytes,
            ));
        }
    }
    let config = Config {
        archive_offset: ArchiveOffset::Known(0),
    };
    let zip =
        ZipArchive::with_config(config, reader).map_err(|e| UnzipError::Zip(e.to_string()))?;
    let bound = limits.entries;
    if zip.len() as u64 > bound {
        return Err(exceeded(Limit::Entries, None, bound));
    }
    for name in zip.file_names().filter_map(Result::ok) {
        name_within(name.as_bytes())?;
    }
    Ok(zip)
}

/// Refuses an entry whose name is longer than [`NAME_BYTES`].
pub(crate) fn name_within(name: &[u8]) -> Result<(), UnzipError> {
    match name.len() as u64 > NAME_BYTES {
        true => Err(exceeded(Limit::NameBytes, None, NAME_BYTES)),
        false => Ok(()),
    }
}

/// The directory an end record states: its entries and where its first header starts.
struct StatedDirectory {
    entries: u64,
    start: u64,
}

/// The ZIP64 end record locator's signature (APPNOTE 4.3.15).
const ZIP64_LOCATOR: &[u8; 4] = b"PK\x06\x07";
/// The ZIP64 end record's signature (APPNOTE 4.3.14).
const ZIP64_END: &[u8; 4] = b"PK\x06\x06";

fn u16_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from(u16::from_le_bytes(
        bytes.get(at..at + 2)?.try_into().ok()?,
    )))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from(u32::from_le_bytes(
        bytes.get(at..at + 4)?.try_into().ok()?,
    )))
}

fn u64_at(bytes: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?))
}

/// `len` bytes of `reader` at `at`; `None` past its end.
fn read_at<R: Read + Seek>(reader: &mut R, at: u64, len: usize) -> io::Result<Option<Vec<u8>>> {
    reader.seek(SeekFrom::Start(at))?;
    let mut out = vec![0; len];
    match reader.read_exact(&mut out) {
        Ok(()) => Ok(Some(out)),
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => Ok(None),
        Err(e) => Err(e),
    }
}

/// The directory the end record at `at` in `window`, the package's bytes from `start` on,
/// points the archive reader at, read as zip 9.0.5 reads it for an archive at offset 0
/// (`format/find_central_directory.rs`): the ZIP64 record its locator names when a field is
/// saturated and a locator precedes it. `None` for a record the reader skips (cut short, a
/// comment past the end, a directory not before the record, a ZIP64 record missing) or one
/// that states no entry, whose directory is never read.
fn stated_directory<R: Read + Seek>(
    reader: &mut R,
    window: &[u8],
    start: u64,
    at: usize,
    len: u64,
) -> Result<Option<StatedDirectory>, UnzipError> {
    let record = start + at as u64;
    let Some(fixed) = window.get(at..at + 22) else {
        return Ok(None);
    };
    let (Some(entries), Some(size), Some(offset), Some(comment)) = (
        u16_at(fixed, 10),
        u32_at(fixed, 12),
        u32_at(fixed, 16),
        u16_at(fixed, 20),
    ) else {
        return Ok(None);
    };
    if record + 22 + comment > len {
        return Ok(None);
    }
    let saturated = entries == 0xFFFF || size == 0xFFFF_FFFF || offset == 0xFFFF_FFFF;
    let mut directory = StatedDirectory {
        entries,
        start: offset,
    };
    if saturated && record >= 20 {
        let locator_at = record - 20;
        let locator = read_at(reader, locator_at, 20).map_err(UnzipError::Io)?;
        if let Some(locator) = locator.filter(|l| l.starts_with(ZIP64_LOCATOR)) {
            let Some(end_at) = u64_at(&locator, 8).filter(|e| *e < locator_at) else {
                return Ok(None);
            };
            let end = read_at(reader, end_at, 56).map_err(UnzipError::Io)?;
            let Some(end) = end.filter(|e| e.starts_with(ZIP64_END)) else {
                return Ok(None);
            };
            let (Some(entries), Some(offset)) = (u64_at(&end, 32), u64_at(&end, 48)) else {
                return Ok(None);
            };
            directory = StatedDirectory {
                entries,
                start: offset,
            };
            return Ok((entries > 0 && offset < end_at).then_some(directory));
        }
    }
    Ok((directory.entries > 0 && directory.start < record).then_some(directory))
}

/// What reading a package with its binary parts left in it keeps of an entry.
pub enum Entry {
    /// An XML part's inflated bytes.
    Xml(Vec<u8>),
    /// A binary part's identity and length, inflated once to hash them and not kept.
    Binary { id: AssetId, len: u64 },
}

/// Every file entry `reader` reads in ZIP order, within `limits`: each XML part ([`is_xml`])
/// inflated, each other part inflated through a hash and kept as its identity and length.
/// Every part counts against the limits as [`unzip`] counts it.
pub fn unzip_xml<R: Read + Seek>(
    reader: R,
    limits: &ReadLimits,
) -> Result<Vec<(String, Entry)>, UnzipError> {
    let mut zip = open_reader(reader, limits)?;
    let data_end = zip.central_directory_start();
    let mut out = Vec::new();
    let mut total = Inflated::default();
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| UnzipError::Zip(e.to_string()))?;
        if f.is_dir() {
            continue;
        }
        let name = f
            .name()
            .map_err(|e| UnzipError::Zip(e.to_string()))?
            .into_owned();
        let entry = if is_xml(&name) {
            Entry::Xml(within(&mut f, &name, true, limits, &mut total, data_end)?)
        } else {
            let (bound, limit, stated) = bound_of(&name, limits, &total);
            let (id, len) =
                hash(&mut f, bound)?.ok_or_else(|| exceeded(limit, Some(&name), stated))?;
            total.add(&name, len);
            Entry::Binary { id, len }
        };
        out.push((name, entry));
    }
    Ok(out)
}

/// Every file entry of `bytes` in ZIP order with its inflated bytes, within `limits`.
pub fn unzip(bytes: &[u8], limits: &ReadLimits) -> Result<Vec<(String, Vec<u8>)>, UnzipError> {
    unzip_after(bytes, limits, &mut Inflated::default())
}

/// [`unzip`] of a package that is one of several read for one document: what it inflates counts
/// against `limits` after `total`, what the others inflated, and is added to it, a package that
/// turns out not to read included.
pub fn unzip_after(
    bytes: &[u8],
    limits: &ReadLimits,
    total: &mut Inflated,
) -> Result<Vec<(String, Vec<u8>)>, UnzipError> {
    let mut zip = open(bytes, limits)?;
    let data_end = zip.central_directory_start();
    let mut out = Vec::new();
    for i in 0..zip.len() {
        let mut f = zip
            .by_index(i)
            .map_err(|e| UnzipError::Zip(e.to_string()))?;
        if f.is_dir() {
            continue;
        }
        let name = f
            .name()
            .map_err(|e| UnzipError::Zip(e.to_string()))?
            .into_owned();
        let data = within(&mut f, &name, is_xml(&name), limits, total, data_end)?;
        out.push((name, data));
    }
    Ok(out)
}

/// The entries of one ZIP read by name, every read counted against one set of limits.
pub struct Entries<'a> {
    zip: ZipArchive<Cursor<&'a [u8]>>,
    limits: ReadLimits,
    /// The bytes inflated so far.
    total: Inflated,
}

impl<'a> Entries<'a> {
    /// Opens `bytes` within `limits`.
    pub fn open(bytes: &'a [u8], limits: &ReadLimits) -> Result<Self, UnzipError> {
        Ok(Entries {
            zip: open(bytes, limits)?,
            limits: *limits,
            total: Inflated::default(),
        })
    }

    /// The bytes of the entry `name`; `None` when the package holds no such entry. Each read
    /// counts against the package limits, a second read of the same entry included.
    pub fn get(&mut self, name: &str) -> Result<Option<Vec<u8>>, UnzipError> {
        self.entry(name, is_xml(name))
    }

    /// [`Entries::get`] for an entry that is read as XML because something leads to it as such,
    /// a relationship or a content type: held to the XML limits whatever its name ends in.
    pub fn xml(&mut self, name: &str) -> Result<Option<Vec<u8>>, UnzipError> {
        self.entry(name, true)
    }

    fn entry(&mut self, name: &str, xml: bool) -> Result<Option<Vec<u8>>, UnzipError> {
        let data_end = self.zip.central_directory_start();
        let (limits, total) = (&self.limits, &mut self.total);
        match self.zip.by_name(name) {
            Ok(mut f) => within(&mut f, name, xml, limits, total, data_end).map(Some),
            Err(zip::result::ZipError::FileNotFound) => Ok(None),
            Err(e) => Err(UnzipError::Zip(e.to_string())),
        }
    }

    /// The bytes of XML read so far.
    pub fn xml_bytes(&self) -> u64 {
        self.total.xml
    }

    /// The names of the package's entries.
    pub fn names(&self) -> Vec<String> {
        self.zip
            .file_names()
            .filter_map(Result::ok)
            .map(|n| n.into_owned())
            .collect()
    }
}

/// Whether the part `name` is XML by its name, which reading a package parses into the model. A
/// part under another name is XML only to a reader something else leads to it
/// ([`Entries::xml`], [`Inflated::read_as_xml`]).
pub fn is_xml(name: &str) -> bool {
    name.ends_with(".xml") || name.ends_with(".rels") || name.ends_with(".vml")
}

/// The bytes one package has inflated so far.
#[derive(Debug, Default, Clone, Copy)]
pub struct Inflated {
    /// Every part's.
    bytes: u64,
    /// The XML parts', by their weight ([`xml_weight`]).
    xml: u64,
}

impl Inflated {
    /// Counts `len` bytes inflated for the part `name`.
    pub fn add(&mut self, name: &str, len: u64) {
        self.count(is_xml(name), len);
    }

    fn count(&mut self, xml: bool, len: u64) {
        self.bytes = self.bytes.saturating_add(len);
        if xml {
            self.xml = self.xml.saturating_add(len);
        }
    }

    /// What the part `name`, which holds `part`, counts by itself: its bytes, and its weight where
    /// it is XML.
    pub fn of(name: &str, part: &[u8]) -> Self {
        let xml = match is_xml(name) {
            true => xml_weight(part),
            false => 0,
        };
        Self {
            bytes: part.len() as u64,
            xml,
        }
    }

    /// Counts `part` ([`Inflated::of`]) with the others.
    pub fn join(&mut self, part: Self) {
        self.bytes = self.bytes.saturating_add(part.bytes);
        self.xml = self.xml.saturating_add(part.xml);
    }

    /// [`Inflated::join`] for the part `name` within `limits`; refuses it past them, and counts
    /// nothing of it then.
    pub fn hold(
        &mut self,
        name: &str,
        part: Self,
        limits: &ReadLimits,
    ) -> Result<(), LimitExceeded> {
        let (most, limit, bound) = bound_of(name, limits, self);
        if part.bytes > most {
            return Err(LimitExceeded {
                limit,
                part: Some(name.to_owned()),
                bound,
            });
        }
        if is_xml(name) {
            self.weighs(name, part.xml, limits)?;
        }
        self.bytes = self.bytes.saturating_add(part.bytes);
        Ok(())
    }

    /// Takes back what `part` counted ([`Inflated::of`]), which the package no longer holds.
    pub fn remove(&mut self, part: Self) {
        self.bytes = self.bytes.saturating_sub(part.bytes);
        self.xml = self.xml.saturating_sub(part.xml);
    }

    /// The bytes counted, every part's.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Counts what the XML part `name`, counted by its bytes, weighs past them; refuses it past
    /// the XML limits.
    pub fn weigh(
        &mut self,
        name: &str,
        xml: &[u8],
        limits: &ReadLimits,
    ) -> Result<(), LimitExceeded> {
        let mut total = *self;
        total.xml = total.xml.saturating_sub(xml.len() as u64);
        total.weighs(name, xml_weight(xml), limits)?;
        self.xml = total.xml;
        Ok(())
    }

    /// Counts the part `name`, which holds `xml` and is inflated and counted already, as one that
    /// is about to be read as XML; refuses it past the XML limits. A part that is XML by its name
    /// was held to them when it was inflated.
    pub fn read_as_xml(
        &mut self,
        name: &str,
        xml: &[u8],
        limits: &ReadLimits,
    ) -> Result<(), LimitExceeded> {
        if is_xml(name) {
            return Ok(());
        }
        self.weighs(name, xml_weight(xml), limits)
    }

    /// Counts `weight` for the part `name` as XML; refuses it past the XML limits.
    fn weighs(
        &mut self,
        name: &str,
        weight: u64,
        limits: &ReadLimits,
    ) -> Result<(), LimitExceeded> {
        let left = limits.total_xml_bytes.saturating_sub(self.xml);
        let (limit, bound) = if weight > limits.xml_part_bytes {
            (Limit::XmlPartBytes, limits.xml_part_bytes)
        } else if weight > left {
            (Limit::TotalXmlBytes, limits.total_xml_bytes)
        } else {
            self.xml = self.xml.saturating_add(weight);
            return Ok(());
        };
        Err(LimitExceeded {
            limit,
            part: Some(name.to_owned()),
            bound,
        })
    }
}

/// The bytes of the parts a converter writes, counted as the bytes of a package read are:
/// against the part, XML part, package, XML package and entry limits, as the parts are
/// produced, so a converter stops at the bound instead of finishing an output that reading it
/// back would refuse.
pub struct Produced<'a> {
    limits: &'a ReadLimits,
    total: Inflated,
    counted: usize,
}

impl<'a> Produced<'a> {
    pub fn new(limits: &'a ReadLimits) -> Self {
        Produced {
            limits,
            total: Inflated::default(),
            counted: 0,
        }
    }

    /// What a part named `name` may still hold as bytes given what was counted: the bound it
    /// would be refused past, with the limit that bound is and the bound that limit states.
    pub fn bound_of(&self, name: &str) -> (u64, Limit, u64) {
        bound_of(name, self.limits, &self.total)
    }

    /// Counts the parts of `parts` not counted yet: the parts are only ever appended between
    /// two calls.
    pub fn check(&mut self, parts: &[(String, Vec<u8>)]) -> Result<(), LimitExceeded> {
        if parts.len() as u64 > self.limits.entries {
            return Err(LimitExceeded {
                limit: Limit::Entries,
                part: None,
                bound: self.limits.entries,
            });
        }
        for (name, bytes) in parts.get(self.counted..).unwrap_or_default() {
            self.total
                .hold(name, Inflated::of(name, bytes), self.limits)?;
        }
        self.counted = parts.len();
        Ok(())
    }
}

/// The bound on the part `name` inflates to: the part limit, the XML part limit for an XML
/// part, and what is left of the package limit and, for an XML part, of the package's XML
/// limit after `total`. The smallest of these, with the limit it names and the bound that
/// limit states.
pub fn bound_of(name: &str, limits: &ReadLimits, total: &Inflated) -> (u64, Limit, u64) {
    bound_on(is_xml(name), limits, total)
}

/// [`bound_of`] for a part that is read as XML or is not, whatever its name.
fn bound_on(xml: bool, limits: &ReadLimits, total: &Inflated) -> (u64, Limit, u64) {
    let part = (limits.part_bytes, Limit::PartBytes, limits.part_bytes);
    let package = (
        limits.total_bytes.saturating_sub(total.bytes),
        Limit::TotalBytes,
        limits.total_bytes,
    );
    let xml_part = (
        limits.xml_part_bytes,
        Limit::XmlPartBytes,
        limits.xml_part_bytes,
    );
    let xml_package = (
        limits.total_xml_bytes.saturating_sub(total.xml),
        Limit::TotalXmlBytes,
        limits.total_xml_bytes,
    );
    let xml_bounds = if xml {
        [Some(xml_part), Some(xml_package)]
    } else {
        [None, None]
    };
    [Some(package)]
        .into_iter()
        .chain(xml_bounds)
        .flatten()
        .fold(part, |least, b| if b.0 < least.0 { b } else { least })
}

/// The inflated bytes of the entry `f` named `name`, read as XML where `xml` says so, within the
/// bound [`bound_on`] gives after `total`. What was inflated is added to `total` whether or not
/// the entry turns out to read. A relationships part is refused past the relationships limit.
fn within<R: Read>(
    f: &mut ZipFile<'_, R>,
    name: &str,
    xml: bool,
    limits: &ReadLimits,
    total: &mut Inflated,
    data_end: u64,
) -> Result<Vec<u8>, UnzipError> {
    let (bound, limit, stated) = bound_on(xml, limits, total);
    let mut data = Vec::new();
    let within = inflate(f, bound, data_end, &mut data);
    total.count(xml, data.len() as u64);
    if !within? {
        return Err(exceeded(limit, Some(name), stated));
    }
    if xml {
        total
            .weigh(name, &data, limits)
            .map_err(UnzipError::Limit)?;
    }
    if name.ends_with(".rels") {
        relationships_within(&data, name, limits.relationships)?;
    }
    Ok(data)
}

/// The most of a part's stated size its buffer reserves beyond the part's compressed bytes:
/// a stated size is the header's word, and a part that inflates to less must not hold more.
const RESERVE: u64 = 4 << 20;

/// Refuses the entry `f` named `name` when it inflated to `len` bytes and its header states
/// another size.
fn as_stated<R: Read>(f: &ZipFile<'_, R>, len: u64) -> Result<(), UnzipError> {
    match f.size() == len {
        true => Ok(()),
        false => Err(UnzipError::Zip(format!(
            "the entry {} inflates to {len} bytes, not the {} its header states",
            f.name().unwrap_or_default(),
            f.size()
        ))),
    }
}

/// Inflates `f` into `data`, empty before; `false` when it passes `bound`. The header's size is checked
/// first; the bytes are then read through a bound of one past `bound`, so a header that
/// understates the size stops inflating there, and a part that inflates to another size than
/// its header states is refused. The buffer is reserved for the stated size up to the bytes
/// the entry's data can hold, from where it starts to `data_end` (the central directory, which
/// follows every entry's data), or [`RESERVE`], whichever is more: a stored or barely
/// compressed part (a video) is held once in a buffer of its size, and a header that overstates
/// its sizes reserves no more than bytes the package holds, or [`RESERVE`], before real bytes
/// grow the buffer.
fn inflate<R: Read>(
    f: &mut ZipFile<'_, R>,
    bound: u64,
    data_end: u64,
    data: &mut Vec<u8>,
) -> Result<bool, UnzipError> {
    if f.size() > bound {
        return Ok(false);
    }
    let held = f
        .data_start()
        .map_or(0, |start| data_end.saturating_sub(start))
        .min(f.compressed_size());
    let reserve = f.size().min(held.max(RESERVE));
    data.reserve(usize::try_from(reserve).unwrap_or(0));
    f.take(bound.saturating_add(1))
        .read_to_end(data)
        .map_err(UnzipError::Io)?;
    if data.len() as u64 > bound {
        return Ok(false);
    }
    as_stated(f, data.len() as u64)?;
    Ok(true)
}

/// The identity and length of what `f` inflates to, read through a bound of one past `bound`
/// in pieces that are hashed and dropped; `None` when the bytes pass `bound`.
fn hash<R: Read>(f: &mut ZipFile<'_, R>, bound: u64) -> Result<Option<(AssetId, u64)>, UnzipError> {
    if f.size() > bound {
        return Ok(None);
    }
    let mut hasher = blake3::Hasher::new();
    let mut piece = vec![0u8; 64 * 1024];
    let mut len = 0u64;
    let mut bytes = f.by_ref().take(bound.saturating_add(1));
    loop {
        let n = match bytes.read(&mut piece) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(UnzipError::Io(e)),
        };
        hasher.update(&piece[..n]);
        len += n as u64;
    }
    if len > bound {
        return Ok(None);
    }
    as_stated(f, len)?;
    Ok(Some((AssetId::finish(&hasher), len)))
}

/// One part of the archive `zip`, inflated within `bound`, a part loaded whole; `None` when
/// the package holds no such entry.
pub fn part<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    name: &str,
    bound: u64,
) -> Result<Option<Vec<u8>>, UnzipError> {
    let data_end = zip.central_directory_start();
    match zip.by_name(name) {
        Ok(mut f) => {
            let mut data = Vec::new();
            match inflate(&mut f, bound, data_end, &mut data)? {
                true => Ok(Some(data)),
                false => Err(exceeded(Limit::LoadedPartBytes, Some(name), bound)),
            }
        }
        Err(zip::result::ZipError::FileNotFound) => Ok(None),
        Err(e) => Err(UnzipError::Zip(e.to_string())),
    }
}

/// Refuses the relationships part `name` when it holds more than `bound` `Relationship`
/// elements. Counting stops one past the bound, and at the first malformed byte, which the
/// part's reader reports.
pub fn relationships_within(xml: &[u8], name: &str, bound: u64) -> Result<(), UnzipError> {
    let mut reader = Reader::from_reader(xml);
    let mut count = 0u64;
    loop {
        match reader.read_event() {
            Ok(Event::Start(e) | Event::Empty(e)) if e.local_name().as_ref() == "Relationship" => {
                count += 1;
                if count > bound {
                    return Err(exceeded(Limit::Relationships, Some(name), bound));
                }
            }
            Ok(Event::Eof) | Err(_) => return Ok(()),
            Ok(_) => {}
        }
    }
}

//! The compound file container (MS-CFB), read as far as it takes to tell a password-protected
//! package from any other file.
//!
//! A package encrypted with a password (or with rights management) is not a ZIP. MS-OFFCRYPTO
//! stores it as a compound file whose root storage holds an `EncryptionInfo` stream, which says
//! how it is encrypted, and an `EncryptedPackage` stream, which holds the package encrypted. The
//! eight signature bytes only say that a file is a compound file: a binary `.ppt`, `.doc` or
//! `.xls` begins with the same eight bytes. So the signature is checked first, then the members
//! of the root storage, and only a file that holds both streams is an encrypted package.

/// The eight bytes every compound file begins with.
pub const SIGNATURE: [u8; 8] = [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
/// The header is one 512-byte block in both file versions.
const HEADER_LEN: usize = 512;
/// A directory entry is 128 bytes.
const ENTRY_LEN: usize = 128;
/// Header entries of the DIFAT, the list of the sectors that hold the FAT.
const HEADER_DIFAT: usize = 109;
/// A sector number above this is a marker, not a sector.
const MAX_REGULAR_SECTOR: u32 = 0xFFFF_FFFA;
/// A sibling or child link that points at nothing.
const NO_ENTRY: u32 = 0xFFFF_FFFF;
/// The object type of a stream in a directory entry.
const STREAM: u8 = 2;
/// The object type of the root storage.
const ROOT_STORAGE: u8 = 5;

/// The stream that says how a package is encrypted.
const ENCRYPTION_INFO: &str = "EncryptionInfo";
/// The stream that holds the encrypted package.
const ENCRYPTED_PACKAGE: &str = "EncryptedPackage";

/// Whether `header`, a file's first bytes, begins as every compound file does.
pub fn starts_as_compound(header: &[u8]) -> bool {
    header.starts_with(&SIGNATURE)
}

/// Whether `bytes` is a compound file whose root storage holds the `EncryptionInfo` and
/// `EncryptedPackage` streams: a package encrypted as MS-OFFCRYPTO describes. A file whose
/// structure cannot be followed to its directory is not one.
pub fn holds_encrypted_package(bytes: &[u8]) -> bool {
    Compound::open(bytes).is_some_and(|file| file.root_holds_encrypted_package())
}

/// A compound file's header and the sectors its directory is read from.
struct Compound<'a> {
    bytes: &'a [u8],
    /// A sector is `1 << shift` bytes: 9 in a version 3 file, 12 in a version 4 one.
    shift: u32,
    /// The numbers of the sectors that hold the FAT, in order.
    fat: Vec<u32>,
    first_directory_sector: u32,
}

impl<'a> Compound<'a> {
    fn open(bytes: &'a [u8]) -> Option<Self> {
        let header = bytes.get(..HEADER_LEN)?;
        if header.get(..SIGNATURE.len())? != SIGNATURE {
            return None;
        }
        // The byte order mark is 0xFFFE, and the sector size is 512 or 4096 bytes.
        if u16_at(header, 0x1C)? != 0xFFFE {
            return None;
        }
        let shift = u32::from(u16_at(header, 0x1E)?);
        if shift != 9 && shift != 12 {
            return None;
        }
        let mut file = Compound {
            bytes,
            shift,
            fat: Vec::new(),
            first_directory_sector: u32_at(header, 0x30)?,
        };
        file.read_fat(header)?;
        Some(file)
    }

    fn sector_size(&self) -> usize {
        1 << self.shift
    }

    /// How many sectors the file can hold; no chain is longer than this, so a chain that loops
    /// stops.
    fn sector_count(&self) -> usize {
        self.bytes.len() / self.sector_size()
    }

    /// The bytes of sector `number`.
    fn sector(&self, number: u32) -> Option<&'a [u8]> {
        let size = self.sector_size();
        let start = usize::try_from(number)
            .ok()?
            .checked_add(1)?
            .checked_mul(size)?;
        self.bytes.get(start..start.checked_add(size)?)
    }

    /// Collects the sectors that hold the FAT: the header's 109 entries, then the DIFAT sectors
    /// the header chains, each of which holds more entries and the number of the next one. A
    /// DIFAT chain that cannot be followed ends the list there: the sectors already listed may
    /// still reach the directory.
    fn read_fat(&mut self, header: &[u8]) -> Option<()> {
        for i in 0..HEADER_DIFAT {
            let number = u32_at(header, 0x4C + 4 * i)?;
            if number <= MAX_REGULAR_SECTOR {
                self.fat.push(number);
            }
        }
        let entries = self.sector_size() / 4 - 1;
        let mut next = u32_at(header, 0x44)?;
        for _ in 0..self.sector_count() {
            if next > MAX_REGULAR_SECTOR {
                break;
            }
            let Some(sector) = self.sector(next) else {
                break;
            };
            self.fat.extend(
                (0..entries)
                    .filter_map(|i| u32_at(sector, 4 * i))
                    .filter(|number| *number <= MAX_REGULAR_SECTOR),
            );
            let Some(link) = u32_at(sector, 4 * entries) else {
                break;
            };
            next = link;
        }
        Some(())
    }

    /// The sector the FAT says follows `number`.
    fn next_sector(&self, number: u32) -> Option<u32> {
        let per_fat_sector = self.sector_size() / 4;
        let number = usize::try_from(number).ok()?;
        let fat_sector = self.sector(*self.fat.get(number / per_fat_sector)?)?;
        u32_at(fat_sector, 4 * (number % per_fat_sector))
    }

    /// The directory entries, in the order the directory stream holds them.
    fn directory(&self) -> Option<Vec<&'a [u8]>> {
        let mut entries = Vec::new();
        let mut sector = self.first_directory_sector;
        let mut followed = 0;
        while sector <= MAX_REGULAR_SECTOR {
            followed += 1;
            if followed > self.sector_count() {
                return None;
            }
            entries.extend(
                self.sector(sector)?
                    .as_chunks::<ENTRY_LEN>()
                    .0
                    .iter()
                    .map(<[u8; ENTRY_LEN]>::as_slice),
            );
            sector = self.next_sector(sector)?;
        }
        Some(entries)
    }

    /// Whether the members of the root storage include both encryption streams. The members are
    /// the nodes of a binary tree reached from the root's child through left and right links; a
    /// member that is a storage has children of its own, which are not the root's.
    fn root_holds_encrypted_package(&self) -> bool {
        let Some(entries) = self.directory() else {
            return false;
        };
        let Some(root) = entries.first() else {
            return false;
        };
        if root.get(0x42) != Some(&ROOT_STORAGE) {
            return false;
        }
        let mut visited = vec![false; entries.len()];
        let mut pending = vec![u32_at(root, 0x4C)];
        let (mut info, mut package) = (false, false);
        while let Some(link) = pending.pop() {
            let Some(index) = link
                .filter(|l| *l != NO_ENTRY)
                .and_then(|l| usize::try_from(l).ok())
            else {
                continue;
            };
            let (Some(entry), Some(seen)) = (entries.get(index), visited.get_mut(index)) else {
                continue;
            };
            if std::mem::replace(seen, true) {
                continue;
            }
            if entry.get(0x42) == Some(&STREAM) {
                info |= is_named(entry, ENCRYPTION_INFO);
                package |= is_named(entry, ENCRYPTED_PACKAGE);
            }
            pending.push(u32_at(entry, 0x44));
            pending.push(u32_at(entry, 0x48));
        }
        info && package
    }
}

/// Whether a directory entry's name, stored as UTF-16 with a terminating zero and its length
/// in bytes (terminator included) at offset 0x40, is `name`.
fn is_named(entry: &[u8], name: &str) -> bool {
    let Some(length) = u16_at(entry, 0x40).map(usize::from) else {
        return false;
    };
    if !(2..=64).contains(&length) || !length.is_multiple_of(2) {
        return false;
    }
    let Some(units) = entry.get(..length - 2) else {
        return false;
    };
    units
        .as_chunks::<2>()
        .0
        .iter()
        .filter_map(|pair| u16_at(pair, 0))
        .eq(name.encode_utf16())
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let raw = bytes.get(at..at.checked_add(2)?)?;
    Some(u16::from_le_bytes(raw.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    let raw = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes(raw.try_into().ok()?))
}

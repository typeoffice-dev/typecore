//! A ZIP whose central directory is lost, read again from its local file headers: every entry
//! found in order and inflated within the package's limits, as reading a package counts them.

use std::collections::BTreeSet;

use flate2::{Decompress, FlushDecompress, Status};

use crate::limits::{
    Inflated, Limit, LimitExceeded, ReadLimits, UnzipError, bound_of, is_xml, name_within,
    relationships_within,
};

/// The signature of a ZIP local file header.
const LOCAL_HEADER: [u8; 4] = [b'P', b'K', 3, 4];
/// The signature of an optional data descriptor.
const DATA_DESCRIPTOR: [u8; 4] = [b'P', b'K', 7, 8];

/// Whether `bytes` begins as a ZIP's first local file header does: a package, however damaged,
/// rather than some other file.
pub fn starts_as_zip(bytes: &[u8]) -> bool {
    bytes.starts_with(&LOCAL_HEADER)
}

fn exceeded(limit: Limit, part: Option<&str>, bound: u64) -> UnzipError {
    UnzipError::Limit(LimitExceeded {
        limit,
        part: part.map(str::to_string),
        bound,
    })
}

/// The entries of the ZIP `bytes` found from their local headers, in order, each inflated within
/// `limits` as reading a package counts them: every header counts as an entry, the bytes of
/// every part and of every XML part count against the part, XML part, package and XML limits,
/// and a relationships part is refused past the relationship limit. A part is never held past
/// the bound those give, so a header that states more bytes than the package holds, or more than
/// the bound, costs no more than the bound. An entry whose data cannot be read ends the search;
/// a name found again keeps its first entry.
pub fn recover_zip(
    bytes: &[u8],
    limits: &ReadLimits,
) -> Result<Vec<(String, Vec<u8>)>, UnzipError> {
    let mut out: Vec<(String, Vec<u8>)> = Vec::new();
    let mut names = BTreeSet::new();
    let mut total = Inflated::default();
    let mut headers = 0u64;
    let mut at = 0usize;
    while bytes.get(at..at + 4) == Some(&LOCAL_HEADER[..]) {
        let Some(header) = bytes.get(at..at + 30) else {
            break;
        };
        let u16_at = |i: usize| u16::from_le_bytes([header[i], header[i + 1]]);
        let u32_at =
            |i: usize| u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);
        let (flags, method) = (u16_at(6), u16_at(8));
        let stated = u64::from(u32_at(18));
        let (name_len, extra_len) = (u16_at(26) as usize, u16_at(28) as usize);
        let Some(name) = bytes.get(at + 30..at + 30 + name_len) else {
            break;
        };
        name_within(name)?;
        let name = String::from_utf8_lossy(name).into_owned();
        let data_at = at + 30 + name_len + extra_len;
        headers += 1;
        if headers > limits.entries {
            return Err(exceeded(Limit::Entries, None, limits.entries));
        }
        let (bound, limit, stated_bound) = bound_of(&name, limits, &total);
        let described = flags & 0x08 != 0;
        let (data, used) = match method {
            0 if !described => {
                if stated > bound {
                    return Err(exceeded(limit, Some(&name), stated_bound));
                }
                let stated = stated as usize;
                match bytes.get(data_at..data_at + stated) {
                    Some(d) => (d.to_vec(), stated),
                    None => break,
                }
            }
            8 => match inflate(bytes.get(data_at..).unwrap_or_default(), bound) {
                Some(found) => found,
                None => return Err(exceeded(limit, Some(&name), stated_bound)),
            },
            _ => break,
        };
        let is_dir = name.ends_with('/');
        if !is_dir {
            total.add(&name, data.len() as u64);
            if is_xml(&name) {
                total
                    .weigh(&name, &data, limits)
                    .map_err(UnzipError::Limit)?;
            }
            if name.ends_with(".rels") {
                relationships_within(&data, &name, limits.relationships)?;
            }
        }
        at = data_at + used;
        if described {
            // CRC and sizes, behind an optional signature; ZIP64 sizes are not written here.
            at += if bytes.get(at..at + 4) == Some(&DATA_DESCRIPTOR[..]) {
                16
            } else {
                12
            };
        }
        if !is_dir && names.insert(name.clone()) {
            out.push((name, data));
        }
    }
    Ok(out)
}

/// The data a raw deflate stream at the start of `input` inflates to, at most one byte past
/// `bound`, and the input bytes the stream takes; `None` past the bound, `Some` with what was
/// inflated when the stream is cut short.
fn inflate(input: &[u8], bound: u64) -> Option<(Vec<u8>, usize)> {
    let mut d = Decompress::new(false);
    let mut out = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let before_in = d.total_in();
        let before_out = d.total_out();
        let start = usize::try_from(before_in).ok()?;
        let status = d
            .decompress(input.get(start..)?, &mut chunk, FlushDecompress::None)
            .ok()?;
        let produced = usize::try_from(d.total_out() - before_out).ok()?;
        out.extend_from_slice(&chunk[..produced]);
        if out.len() as u64 > bound {
            return None;
        }
        let consumed = d.total_in() - before_in;
        match status {
            Status::StreamEnd => return Some((out, usize::try_from(d.total_in()).ok()?)),
            _ if consumed == 0 && produced == 0 => {
                return Some((out, usize::try_from(d.total_in()).ok()?));
            }
            _ => {}
        }
    }
}

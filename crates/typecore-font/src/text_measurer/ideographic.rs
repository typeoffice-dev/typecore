//! The ideographic em box a face's `BASE` table states.

/// The `ideo` baseline (the bottom of the ideographic em box) the `BASE`
/// table `base` states on its horizontal axis, in font units: for the
/// script record `hani`, else `kana`, `hang` or `DFLT`, else the first.
/// `None` where the table states no `ideo` baseline or is short.
pub(crate) fn ideographic_bottom(base: &[u8]) -> Option<i16> {
    let u16_at = |bytes: &[u8], at: usize| -> Option<usize> {
        bytes
            .get(at..at + 2)
            .map(|s| usize::from(u16::from_be_bytes([s[0], s[1]])))
    };
    let horizontal = u16_at(base, 4).filter(|&o| o != 0)?;
    let axis = base.get(horizontal..)?;
    let tag_list = u16_at(axis, 0).filter(|&o| o != 0)?;
    let script_list = u16_at(axis, 2).filter(|&o| o != 0)?;
    let tags = axis.get(tag_list..)?;
    let ideo = (0..u16_at(tags, 0)?).find(|&i| tags.get(2 + 4 * i..6 + 4 * i) == Some(b"ideo"))?;
    let scripts = axis.get(script_list..)?;
    let count = u16_at(scripts, 0)?;
    let tag_of = |i: usize| scripts.get(2 + 6 * i..6 + 6 * i);
    let record = [b"hani", b"kana", b"hang", b"DFLT"]
        .iter()
        .find_map(|want| (0..count).find(|&i| tag_of(i) == Some(&want[..])))
        .or((count > 0).then_some(0))?;
    let script = scripts.get(u16_at(scripts, 6 + 6 * record)?..)?;
    let values = script.get(u16_at(script, 0).filter(|&o| o != 0)?..)?;
    if ideo >= u16_at(values, 2)? {
        return None;
    }
    let coord = values.get(u16_at(values, 4 + 2 * ideo)?..)?;
    let raw = coord.get(2..4)?;
    Some(i16::from_be_bytes([raw[0], raw[1]]))
}

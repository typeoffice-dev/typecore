//! Metafiles whose records ask for more than the file holds: an object drawn again by every
//! record, a table of objects copied by every saved state, a bitmap that states what is not
//! there. Each is refused, or played with the memory its own bytes take.

use typecore_alloc_count::{Counting, bytes_asked, measuring};
use typecore_emf::{VectorError, extract_raster, to_svg, to_svg_within};

use crate::emf_plus::{emf_file, floats, plus, plus_comment, plus_eof, plus_header, plus_page};
use crate::hostile::{PANICKED, emf, record, words};

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The records that ask for a multiple of what they hold.
const MANY: usize = 4000;

fn refused(file: &[u8], why: &str) {
    match to_svg(file) {
        Err(VectorError::Unreadable(message)) => {
            assert_ne!(message, PANICKED);
            assert!(message.contains(why), "{message}");
        }
        other => panic!("played: {:?}", other.map(|svg| svg.len())),
    }
}

/// The bytes playing `file` asks for, or lifting its bitmap out.
fn asked(file: &[u8]) -> usize {
    let _held = measuring();
    let before = bytes_asked();
    let _ = to_svg(file);
    let _ = extract_raster(file);
    bytes_asked() - before
}

/// A bitmap header of 40 bytes: `width` by `height` of `depth` bits, stating `colours`.
fn dib(width: i32, height: i32, depth: u16, colours: i32) -> Vec<u8> {
    let mut out = words(&[40, width, height]);
    out.extend(1u16.to_le_bytes());
    out.extend(depth.to_le_bytes());
    out.extend(words(&[0, 0, 0, 0, colours, 0]));
    out
}

/// `EMR_STRETCHDIBITS` of a `header` with its colours, and `pixels`.
fn stretch_dibits(header: &[u8], pixels: &[u8]) -> Vec<u8> {
    let size = |bytes: &[u8]| i32::try_from(bytes.len()).expect("small");
    let mut body = words(&[0, 0, 10, 10, 0, 0, 0, 0, 1, 1]);
    body.extend(words(&[80, size(header)]));
    body.extend(words(&[80 + size(header), size(pixels)]));
    body.extend(words(&[0, 0x00CC_0020, 10, 10]));
    body.extend(header);
    body.extend(pixels);
    record(81, &body)
}

/// A WMF of `records`, each a function and its words, whose table has `places`.
fn wmf(places: u16, records: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let mut out: Vec<u8> = [1u16, 9, 0x0300, 0, 0, places, 0, 0, 0]
        .iter()
        .flat_map(|w| w.to_le_bytes())
        .collect();
    for (function, body) in records.iter().chain([&(0u16, Vec::new())]) {
        let words = u32::try_from(3 + body.len().div_ceil(2)).expect("small");
        out.extend(words.to_le_bytes());
        out.extend(function.to_le_bytes());
        out.extend(body);
        out.resize(out.len().next_multiple_of(2), 0);
    }
    out
}

fn halves(values: &[u16]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// `META_DIBCREATEPATTERNBRUSH` of a square of `side` pixels of 24 bits, `side` a multiple of 4.
fn wmf_brush(side: i32) -> (u16, Vec<u8>) {
    let mut body = halves(&[5, 0]);
    body.extend(dib(side, side, 24, 0));
    body.resize(
        body.len() + usize::try_from(side * side * 3).expect("small"),
        7,
    );
    (0x0142, body)
}

/// What a metafile draws is taken from what its caller has left, played or refused, up to what one
/// metafile may.
#[test]
fn metafiles_played_one_after_another_take_from_one_amount() {
    let wmf_file = |shapes: usize| {
        let mut records = vec![wmf_brush(256), (0x012D, halves(&[0]))];
        records.extend(vec![(0x041B, halves(&[50, 60, 10, 20])); shapes]);
        wmf(1, &records)
    };
    let header = [dib(8, 2, 1, 2), vec![0, 0, 255, 0, 255, 0, 0, 0]].concat();
    let bitmap = stretch_dibits(&header, &[0xF0, 0, 0, 0, 0x0F, 0, 0, 0]);
    for file in [wmf_file(3), emf(vec![bitmap])] {
        let mut left = 1 << 30;
        assert_eq!(to_svg_within(&file, &mut left), to_svg(&file));
        let took = (1 << 30) - left;
        assert!(took > 0);
        let mut left = took * 3;
        let played = (0..100)
            .filter(|_| to_svg_within(&file, &mut left).is_ok())
            .count();
        assert!((2..=3).contains(&played), "{played} of {took} bytes");
        assert_eq!(left, 0);
    }
    let mut left = 1 << 30;
    assert!(to_svg_within(&wmf_file(MANY), &mut left).is_err());
    assert_eq!(left, (1 << 30) - (256 << 20));
}

#[test]
fn a_path_bracket_costs_what_its_records_hold() {
    let bracket = |lines: usize| {
        let mut records = vec![record(59, &[]), record(27, &words(&[5, 5]))];
        records.extend((0..lines).map(|_| record(54, &words(&[50, 50]))));
        records.extend([record(60, &[]), record(64, &words(&[0, 0, 100, 100]))]);
        emf(records)
    };
    let (once, twice) = (asked(&bracket(MANY)), asked(&bracket(2 * MANY)));
    assert!(twice < once * 3, "{once} bytes, then {twice}");
}

#[test]
fn a_brush_selected_by_every_record_is_refused() {
    let pixels = 512 * 512 * 3;
    let mut brush = words(&[1, 0, 32, 40, 72, pixels]);
    brush.extend(dib(512, 512, 24, 0));
    brush.resize(brush.len() + usize::try_from(pixels).expect("small"), 7);
    let mut records = vec![record(94, &brush)];
    assert_eq!(to_svg(&emf(records.clone())), Err(VectorError::Empty));
    records.extend(vec![record(37, &words(&[1])); MANY]);
    refused(&emf(records), "bytes again");
}

#[test]
fn a_path_object_drawn_by_every_record_is_refused() {
    let points = 20_000u32;
    // Object 0 of the type path, of float points.
    let mut path = 0xDBC0_1002u32.to_le_bytes().to_vec();
    path.extend(points.to_le_bytes());
    path.extend(0u32.to_le_bytes());
    path.extend((0..points).flat_map(|n| floats(&[(n % 90) as f32, (n % 70) as f32])));
    path.extend((0..points).map(|n| u8::from(n > 0)));
    let file = |fills: usize| {
        let mut records = vec![plus_header(false), plus_page(), plus(0x4008, 0x0300, &path)];
        records.extend(vec![
            plus(0x4014, 0x8000, &0xFF00_00FFu32.to_le_bytes());
            fills
        ]);
        records.push(plus_eof());
        emf_file(100, 80, &[plus_comment(&records)])
    };
    assert!(to_svg(&file(3)).is_ok());
    refused(&file(MANY), "bytes again");
}

#[test]
fn a_bitmap_of_more_colours_than_it_holds_is_refused_before_they_are_reserved() {
    let stated = [
        emf(vec![stretch_dibits(&dib(1, 1, 8, -1), &[0; 4])]),
        wmf(
            1,
            &[(
                0x0142,
                [halves(&[5, 0]), dib(1, 1, 8, -1), vec![0; 8]].concat(),
            )],
        ),
    ];
    for file in stated {
        refused(&file, "fewer colours");
        let asked = asked(&file);
        assert!(asked < 1 << 20, "{asked} bytes");
    }
}

#[test]
fn a_bitmap_of_more_rows_than_it_holds_is_refused() {
    let table = [0u8; 8];
    // Two rows of a 1-bit bitmap stated, one held.
    let header = [dib(8, 2, 1, 2), table.to_vec()].concat();
    refused(&emf(vec![stretch_dibits(&header, &[0; 4])]), "fewer pixels");
    // No column and two thousand million rows.
    let header = [dib(0, i32::MAX, 1, 2), table.to_vec()].concat();
    refused(
        &emf(vec![stretch_dibits(&header, &[0; 4])]),
        "without a header",
    );
    let brush = [halves(&[5, 0]), dib(8, 2, 1, 2), table.to_vec(), vec![0; 4]].concat();
    refused(&wmf(1, &[(0x0142, brush)]), "fewer pixels");
}

#[test]
fn a_bitmap_that_holds_what_it_states_is_drawn() {
    let header = [dib(8, 2, 1, 2), vec![0, 0, 255, 0, 255, 0, 0, 0]].concat();
    let svg = to_svg(&emf(vec![stretch_dibits(
        &header,
        &[0xF0, 0, 0, 0, 0x0F, 0, 0, 0],
    )]));
    let svg = String::from_utf8(svg.expect("plays")).expect("UTF-8");
    assert!(svg.contains("<image"), "{svg}");
}

#[test]
fn a_wmf_brush_drawn_by_every_shape_is_refused() {
    let file = |shapes: usize| {
        let mut records = vec![wmf_brush(256), (0x012D, halves(&[0]))];
        records.extend(vec![(0x041B, halves(&[50, 60, 10, 20])); shapes]);
        wmf(1, &records)
    };
    assert!(to_svg(&file(3)).is_ok());
    refused(&file(MANY), "records that draw more");
}

/// A pen, a font or a region selected after a brush, and a state saved and restored, leave the
/// brush where it is.
#[test]
fn a_wmf_brush_stays_selected_beside_a_small_pen() {
    let file = |shapes: usize| {
        let mut records = vec![
            wmf_brush(256),
            (0x02FA, halves(&[0, 1, 0, 0, 0])),
            (0x012D, halves(&[0])),
            (0x001E, Vec::new()),
            (0x012D, halves(&[1])),
            (0x0127, halves(&[u16::MAX])),
        ];
        records.extend(vec![(0x041B, halves(&[50, 60, 10, 20])); shapes]);
        wmf(2, &records)
    };
    let svg = String::from_utf8(to_svg(&file(3)).expect("plays")).expect("UTF-8");
    assert_eq!(svg.matches("<pattern").count(), 3, "{svg}");
    refused(&file(MANY), "records that draw more");
}

#[test]
fn a_wmf_region_painted_by_every_record_is_refused() {
    // A region of 4,000 scan lines, each of one span.
    let lines = 4000u16;
    let mut region = halves(&[0, 6, 0, 0, 0, lines, 2, 0, 0, 100, 100]);
    region.extend((0..lines).flat_map(|y| halves(&[2, y, y, 0, 100, 2])));
    let mut records = vec![(0x06FF, region)];
    records.extend(vec![(0x012B, halves(&[0])); MANY]);
    refused(&wmf(1, &records), "records that draw more");
}

#[test]
fn a_wmf_table_copied_by_every_saved_state_is_refused() {
    let mut records = vec![(0x02FC, halves(&[0, 0, 0, 0])); 100];
    records.extend(vec![(0x001E, Vec::new()); MANY]);
    assert!(to_svg(&wmf(100, &records[..110])).is_err_and(|e| e == VectorError::Empty));
    refused(&wmf(u16::MAX, &records), "records that draw more");
}

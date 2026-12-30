//! A line's room spread as `PowerPoint` 16.114 for Mac spread it
//! (`testing/powerpoint-probes/justified-text`, `justified-cells`): cells 121.5 pt wide between
//! their margins, 14 pt Arial beside Korean, Japanese and Thai, each cluster's left edge read
//! from the PDF it saved. Everything here is in pt.

use typecore_font::text_model::ParagraphAlignment;

use super::super::kashida::{Joint, joints};
use super::{Cluster, Opening, spread};

/// The room between a cell's margins on the grid of the advances.
const COLUMN: f64 = 121.5;
const EM: f64 = 14.0;

/// The language a run is in, as far as the spread asks.
#[derive(Clone, Copy, PartialEq)]
enum Lang {
    EastAsian,
    Other,
}
use Lang::{EastAsian, Other};

/// How far a character of the deck advances at 14 pt.
fn advance(ch: char) -> f64 {
    match ch {
        'a' | 'b' | 'd' | 'e' | 'g' | 'h' | 'n' | 'o' | 'p' | 'q' | 'u' => 7.75,
        'c' | 's' | 'v' | 'x' | 'y' => 7.0,
        'f' | 't' | ' ' | '\u{A0}' => 3.875,
        'r' => 4.625,
        'i' => 3.125,
        'w' | 'C' | 'D' => 10.125,
        'A' | 'B' | 'E' | 'P' => 9.375,
        'F' => 8.5,
        _ => EM,
    }
}

fn cluster(ch: char, width: f64, lang: Lang) -> Cluster {
    Cluster {
        ch: Some(ch),
        width,
        em: EM,
        east_asian: lang == EastAsian,
        letters: 1,
        joint: None,
        kashida: None,
    }
}

/// The clusters of `runs`, a character each.
fn line(runs: &[(&str, Lang)]) -> Vec<Cluster> {
    runs.iter()
        .flat_map(|(text, lang)| text.chars().map(|ch| cluster(ch, advance(ch), *lang)))
        .collect()
}

/// A word of a script that is shaped, `wide` pt over its letters.
fn shaped_word(text: &str, wide: f64) -> Vec<Cluster> {
    let each = wide / text.chars().count() as f64;
    text.chars().map(|ch| cluster(ch, each, Other)).collect()
}

fn room(clusters: &[Cluster]) -> f64 {
    COLUMN - clusters.iter().map(|c| c.width).sum::<f64>()
}

/// Where each cluster starts once the line is spread over the cell; `None` where nothing opens.
fn starts(by: ParagraphAlignment, clusters: &[Cluster]) -> Option<Vec<f64>> {
    let openings = spread(by, clusters, room(clusters), false)?;
    let mut at = 0.0;
    Some(
        clusters
            .iter()
            .zip(openings)
            .map(|(cluster, opening)| {
                let start = at;
                at += cluster.width + opening.after;
                start
            })
            .collect(),
    )
}

/// The line `clusters` spread by `by` stands its clusters `read` pt from the cell's left; a
/// cluster the PDF draws nothing for is left out with `NAN`.
#[track_caller]
fn stands(by: ParagraphAlignment, clusters: &[Cluster], read: &[f64]) {
    let starts = starts(by, clusters).expect("the line opens");
    assert_eq!(starts.len(), read.len(), "{starts:?}");
    for (i, (ours, theirs)) in starts.iter().zip(read).enumerate() {
        assert!(
            theirs.is_nan() || (ours - theirs).abs() < 0.03,
            "cluster {i} stands at {ours:.2}, PowerPoint's at {theirs}: {starts:.2?}"
        );
    }
}

const NONE: f64 = f64::NAN;

/// Among words in no East Asian language the spaces take the room, whatever they are written in.
#[test]
fn a_justified_line_opens_at_its_spaces() {
    let just = ParagraphAlignment::Just;
    stands(
        just,
        &line(&[("one two", Other)]),
        &[0.0, 7.75, 15.5, NONE, 99.75, 103.63, 113.74],
    );
    stands(
        just,
        &line(&[("모든 국민은", Other)]),
        &[0.0, 14.0, NONE, 79.5, 93.5, 107.5],
    );
    assert_eq!(starts(just, &line(&[("吾輩は猫", Other)])), None);
    assert_eq!(starts(just, &line(&[("three", Other)])), None);
}

/// Every letter of a run in Korean, Japanese or Chinese opens too, a Latin one among them, and
/// so does a letter such a run follows.
#[test]
fn a_justified_line_opens_between_the_letters_of_east_asian_text() {
    let just = ParagraphAlignment::Just;
    for (runs, read) in [
        (
            vec![("one two", EastAsian)],
            vec![0.0, 19.34, 38.67, NONE, 76.59, 92.04, 113.76],
        ),
        (
            vec![("three four", EastAsian)],
            vec![
                0.0, 10.4, 24.69, 35.85, 50.13, NONE, 77.92, 88.33, 102.6, 116.88,
            ],
        ),
        (
            vec![("모든 국민은", EastAsian)],
            vec![0.0, 22.9, NONE, 61.7, 84.6, 107.5],
        ),
        (vec![("법 앞에", EastAsian)], vec![0.0, NONE, 69.34, 107.5]),
        (
            vec![("吾輩は猫", EastAsian)],
            vec![0.0, 35.83, 71.67, 107.5],
        ),
        (
            vec![("one two ", Other), ("모든", EastAsian)],
            vec![
                0.0, 7.75, 15.5, NONE, 41.75, 45.63, 55.74, NONE, 82.0, 107.5,
            ],
        ),
        (
            vec![("three ", Other), ("국민은 ", EastAsian), ("four", Other)],
            vec![
                NONE, NONE, NONE, NONE, NONE, NONE, 40.7, 56.65, 72.6, NONE, 97.5, NONE, NONE, NONE,
            ],
        ),
        (
            vec![("one two ", Other), ("three", EastAsian)],
            vec![
                0.0, NONE, NONE, NONE, 35.38, NONE, NONE, NONE, 69.25, 78.25, 91.13, 100.87, 113.75,
            ],
        ),
        (
            vec![("inter", Other), ("natio", EastAsian)],
            vec![
                0.0, NONE, NONE, NONE, 22.5, 39.95, 60.52, 81.1, 97.8, 113.75,
            ],
        ),
        (
            vec![("chara", EastAsian), ("cters", Other)],
            vec![
                0.0, 18.28, 37.29, 56.31, 72.21, 91.25, 98.25, NONE, NONE, NONE,
            ],
        ),
        (
            vec![("Power", Other), ("에서는", EastAsian)],
            vec![0.0, NONE, NONE, NONE, 35.01, 52.92, 80.21, 107.5],
        ),
        (
            vec![("ABC", Other), ("가나", EastAsian), ("DEF", Other)],
            vec![0.0, NONE, 18.75, 41.09, 67.29, 93.5, 103.62, 112.99],
        ),
        (
            vec![("one two", Other), (" ", EastAsian), ("three", Other)],
            vec![
                0.0, NONE, NONE, NONE, 40.5, NONE, NONE, NONE, 89.75, NONE, NONE, NONE, NONE,
            ],
        ),
        (
            vec![("日本", EastAsian), ("ABC", Other), ("語", EastAsian)],
            vec![0.0, 30.88, 61.75, 71.12, 80.5, 107.5],
        ),
        (
            vec![("漢字 ", EastAsian), ("one two", Other)],
            vec![
                0.0, 22.63, NONE, 60.88, 68.63, 76.38, NONE, 99.75, NONE, NONE,
            ],
        ),
    ] {
        stands(just, &line(&runs), &read);
    }
}

/// Every letter opens, in whatever language, and the spaces beside.
#[test]
fn a_distributed_line_opens_between_all_its_letters() {
    let dist = ParagraphAlignment::Dist;
    for (runs, read) in [
        (
            vec![("one two ", Other), ("모든", EastAsian)],
            vec![
                0.0, 11.59, 23.17, NONE, 45.59, 53.3, 67.25, NONE, 89.67, 107.5,
            ],
        ),
        (
            vec![("법 앞에 ", EastAsian), ("five", Other)],
            vec![0.0, NONE, 31.94, 51.41, NONE, 83.35, 92.69, 101.28, 113.75],
        ),
        (
            vec![("four five six", Other)],
            vec![
                0.0, 7.6, 19.07, 30.54, NONE, 49.6, 57.19, 64.03, 74.75, NONE, 96.95, 107.66, 114.5,
            ],
        ),
        (
            vec![("internatio", Other)],
            vec![
                0.0, 10.25, 25.12, 36.12, 50.99, 62.75, 77.63, 92.5, 103.5, 113.75,
            ],
        ),
        (
            vec![("characters", Other)],
            vec![
                0.0, 13.27, 27.29, 41.31, 52.19, 66.2, 79.47, 89.61, 103.62, 114.5,
            ],
        ),
        (
            vec![("Power", Other), ("에서는", EastAsian)],
            vec![0.0, 15.08, 28.53, 44.34, 57.79, 68.11, 87.81, 107.5],
        ),
        (
            vec![("ABC", Other), ("가나", EastAsian), ("DEF", Other)],
            vec![0.0, 14.61, 29.22, 44.58, 63.81, 83.04, 98.4, 112.99],
        ),
        (
            vec![("日本", EastAsian), ("ABC", Other), ("語", EastAsian)],
            vec![0.0, 24.12, 48.25, 67.75, 87.25, 107.5],
        ),
        (
            vec![("漢字 ", EastAsian), ("one two", Other)],
            vec![
                0.0, 17.83, NONE, 46.51, 58.09, 69.67, NONE, 92.09, 99.8, 113.75,
            ],
        ),
        (vec![("end", Other)], vec![0.0, 56.87, 113.75]),
    ] {
        stands(dist, &line(&runs), &read);
    }
    assert_eq!(starts(dist, &line(&[("끝", EastAsian)])), None);
}

/// A letter of a script that is shaped does not open, nor does the letter before one.
#[test]
fn the_letters_of_a_shaped_script_stay_together() {
    let thai_space = cluster(' ', 4.375, Other);
    let everyone = [shaped_word("ทกคน", 35.625), vec![thai_space]].concat();
    stands(
        ParagraphAlignment::Just,
        &[everyone.clone(), line(&[("모든 국민", EastAsian)])].concat(),
        &[0.0, NONE, NONE, NONE, NONE, 45.8, 62.98, NONE, 90.33, 107.5],
    );
    stands(
        ParagraphAlignment::Dist,
        &[everyone, line(&[("one two", Other)])].concat(),
        &[
            0.0, NONE, NONE, NONE, NONE, 46.46, 58.06, 69.65, NONE, 92.08, 99.79, 113.75,
        ],
    );
    stands(
        ParagraphAlignment::Dist,
        &[shaped_word("มสทธ", 34.375), line(&[("ABC", Other)])].concat(),
        &[0.0, NONE, NONE, NONE, 34.38, 72.88, 111.38],
    );
    stands(
        ParagraphAlignment::Just,
        &[shaped_word("มสทธ", 34.375), line(&[("법앞", EastAsian)])].concat(),
        &[0.0, NONE, NONE, NONE, 34.38, 107.5],
    );
    let before_thai = [line(&[("ab ", Other)]), shaped_word("ทก", 20.0)].concat();
    let openings = spread(ParagraphAlignment::Dist, &before_thai, 50.0, false).expect("it opens");
    assert_eq!(openings[1], Opening::default(), "the b before the Thai");
    assert!(openings[0].after > 0.0 && openings[2].after > openings[0].after);
}

/// Where a line has less room than its spaces take to grow to half their size, they alone take
/// it: the first line of `one two three …` in a box 210 pt wide, its spaces 2.60 pt wider.
#[test]
fn a_little_room_goes_to_the_spaces() {
    let clusters = line(&[("one two three four five six", Other)]);
    let openings =
        spread(ParagraphAlignment::Dist, &clusters, 13.0, false).expect("the line opens");
    for (cluster, opening) in clusters.iter().zip(&openings) {
        let grows = if cluster.ch == Some(' ') { 2.6 } else { 0.0 };
        assert!((opening.after - grows).abs() < 1e-9, "{openings:?}");
    }
    // A space wide enough as it is keeps its width, and the letters give back what it is over.
    let mut wide = clusters.clone();
    wide[3].width = 12.0;
    let openings = spread(ParagraphAlignment::Dist, &wide, 1.0, false).expect("the line opens");
    let total: f64 = openings.iter().map(|o| o.after).sum();
    assert!((total - 1.0).abs() < 1e-9 && openings[3].after.abs() < 1e-9);
    assert!(openings[0].after < 0.0);
}

/// The room between words goes to their spaces by how wide they are, a no-break space aside.
#[test]
fn a_line_justified_low_opens_at_its_spaces_by_their_widths() {
    let low = ParagraphAlignment::JustLow;
    stands(
        low,
        &line(&[("one two ", Other), ("모든", EastAsian)]),
        &[0.0, NONE, NONE, NONE, 47.51, NONE, NONE, NONE, 93.5, 107.5],
    );
    let mut sizes = line(&[("a b c d", Other)]);
    sizes[1].width = 3.89;
    sizes[3].width = 3.39;
    sizes[5].ch = Some('\u{A0}');
    let openings = spread(low, &sizes, 7.28, false).expect("the line opens");
    assert!((openings[1].after - 3.89).abs() < 1e-9 && (openings[3].after - 3.39).abs() < 1e-9);
    assert_eq!(openings[5], Opening::default());
    assert_eq!(starts(low, &line(&[("internatio", EastAsian)])), None);
}

/// The spaces among words of a shaped script stay as wide as they are; in a paragraph read right
/// to left the space between two scripts is the later one's.
#[test]
fn spaces_among_shaped_words_stay_narrow() {
    let low = ParagraphAlignment::JustLow;
    let everyone = [
        shaped_word("ทกคน", 35.625),
        vec![cluster(' ', 4.375, Other)],
    ]
    .concat();
    stands(
        low,
        &[everyone, line(&[("one two", Other)])].concat(),
        &[
            0.0, NONE, NONE, NONE, NONE, 40.0, NONE, NONE, NONE, 99.76, NONE, NONE,
        ],
    );
    let mixed = [shaped_word("חור", 21.0), line(&[(" one two", Other)])].concat();
    let left = spread(low, &mixed, 10.0, false).expect("the line opens");
    assert_eq!((left[3].after, left[7].after), (0.0, 10.0));
    let right = spread(low, &mixed, 10.0, true).expect("the line opens");
    assert_eq!((right[3].after, right[7].after), (5.0, 5.0));
}

/// The clusters of `words`, Arabic, 2.875 pt a kashida.
fn arabic(words: &str) -> Vec<Cluster> {
    let text: Vec<char> = words.chars().collect();
    text.iter()
        .zip(joints(&text))
        .map(|(&ch, joint)| Cluster {
            joint,
            kashida: Some(2.875),
            ..cluster(ch, if ch == ' ' { 3.875 } else { 6.0 }, Other)
        })
        .collect()
}

/// Each Arabic word takes its share in kashidas at one of its joints, a space of the Latin words
/// beside it by its own width.
#[test]
fn an_arabic_line_is_drawn_out_word_by_word() {
    let low = ParagraphAlignment::JustLow;
    let clusters = [arabic("الناس في "), line(&[("one two", Other)])].concat();
    let openings = spread(low, &clusters, 28.91, false).expect("the line opens");
    let drawn_out: Vec<(usize, usize)> = openings
        .iter()
        .enumerate()
        .filter(|(_, o)| o.kashidas > 0)
        .map(|(i, o)| (i, o.kashidas))
        .collect();
    // Before the last joint of النا|س and the joint of في.
    assert_eq!(drawn_out, [(2, 3), (6, 3)]);
    for (i, read) in [(2, 8.64), (6, 8.64), (12, 11.63)] {
        assert!((openings[i].after - read).abs() < 0.02, "{i}: {openings:?}");
    }
    assert_eq!(openings[5], Opening::default(), "the space among Arabic");
}

/// Where the room holds no kashida for every word, the last words of the line take one each and
/// the spaces the rest; a word with no joint is passed over.
#[test]
fn a_little_room_draws_out_the_last_words() {
    let low = ParagraphAlignment::JustLow;
    let clusters = arabic("يولد جميع الناس أحرارا متساوين في الكرامة");
    let openings = spread(low, &clusters, 13.64, false).expect("the line opens");
    let words: Vec<usize> = clusters
        .split(|c| c.ch == Some(' '))
        .scan(0, |at, word| {
            let own = &openings[*at..*at + word.len()];
            *at += word.len() + 1;
            Some(own.iter().map(|o| o.kashidas).sum())
        })
        .collect();
    assert_eq!(words, [0, 0, 0, 1, 1, 1, 1]);
    let space = openings[clusters.iter().position(|c| c.ch == Some(' ')).unwrap()].after;
    assert!((space - (13.64 - 4.0 * 2.875) / 6.0).abs() < 1e-9);
}

/// Thai alone opens syllable by syllable under `thaiDist`, Hebrew with a kashida after every letter
/// but the line's last, before a space and a mark too; words with spaces that widen leave both
/// together.
#[test]
fn thai_distributed_opens_the_letters_of_shaped_text() {
    let by = ParagraphAlignment::ThaiDist;
    let thai = shaped_word("ทกคนเก", 60.0);
    assert_eq!(starts(ParagraphAlignment::JustLow, &thai), None);
    let openings = spread(by, &thai, 10.0, false).expect("the line opens");
    assert!(openings[..5].iter().all(|o| (o.after - 2.0).abs() < 1e-9));
    assert_eq!(openings[5], Opening::default());

    let mut hebrew = shaped_word("בני חור.", 60.0);
    for cluster in &mut hebrew {
        cluster.kashida = Some(2.875);
    }
    let openings = spread(by, &hebrew, 7.0, true).expect("the line opens");
    let read: Vec<(f64, usize)> = openings.iter().map(|o| (o.after, o.kashidas)).collect();
    let (letter, space, last) = ((1.0, 1), (1.0, 0), (0.0, 0));
    assert_eq!(
        read,
        [letter, letter, letter, space, letter, letter, letter, last]
    );

    let mixed = [thai, line(&[(" one two", Other)])].concat();
    let openings = spread(by, &mixed, 10.0, false).expect("the line opens");
    assert!(openings[..7].iter().all(|o| *o == Opening::default()));
    assert!((openings[10].after - 10.0).abs() < 1e-9);
}

/// The first line of the deck's Hindi: every glyph of a cluster opens, a vowel sign that does not
/// advance too, but the last of the line.
#[test]
fn devanagari_distributed_opens_inside_its_clusters() {
    let clusters: Vec<Cluster> = [
        ('स', 9.5, 1),
        ('भ', 12.0, 2),
        (' ', 4.0, 1),
        ('म', 8.13, 1),
        ('न', 7.12, 2),
        ('ष', 16.88, 2),
        (' ', 4.0, 1),
        ('क', 14.62, 2),
        (' ', 4.0, 1),
        ('ग', 11.63, 2),
        ('र', 5.62, 1),
        ('व', 7.75, 1),
        (' ', 3.88, 1),
        ('औ', 14.0, 1),
        ('र', 5.62, 1),
        (' ', 4.0, 1),
        ('अ', 10.13, 1),
        ('ध', 12.75, 2),
        ('क', 14.62, 2),
        ('र', 9.5, 2),
        (' ', 4.0, 1),
        ('क', 10.78, 2),
    ]
    .into_iter()
    .map(|(ch, width, letters)| Cluster {
        letters,
        ..cluster(ch, width, Other)
    })
    .collect();
    let room = 210.0 - clusters.iter().map(|c| c.width).sum::<f64>();
    let openings =
        spread(ParagraphAlignment::ThaiDist, &clusters, room, false).expect("the line opens");
    let read = [
        0.0, 10.02, NONE, 27.57, 36.22, 44.38, NONE, 66.81, NONE, 86.98, 99.65, 105.79, NONE,
        118.44, 132.95, NONE, 143.6, 154.25, 168.04, 183.69, NONE, 198.74,
    ];
    let mut at = 0.0;
    for ((cluster, opening), read) in clusters.iter().zip(&openings).zip(read) {
        assert!(
            read.is_nan() || (at - read).abs() < 0.06,
            "{cluster:?} stands at {at:.2}, PowerPoint's at {read}"
        );
        assert!((opening.between - room / 30.0).abs() < 1e-9);
        at += cluster.width + opening.after;
    }
    assert!((at - 210.0).abs() < 1e-9);
}

/// An equation opens as a letter of East Asian text does, and so does the letter before it.
#[test]
fn an_equation_opens_among_letters() {
    let equation = Cluster {
        ch: None,
        width: 58.83,
        em: EM,
        east_asian: true,
        letters: 1,
        joint: None,
        kashida: None,
    };
    let clusters = [
        line(&[("ab", Other)]),
        vec![equation],
        line(&[("cd ef", Other)]),
    ]
    .concat();
    stands(
        ParagraphAlignment::Just,
        &clusters,
        &[0.0, 7.75, 20.1, 83.53, 90.53, NONE, 109.88, 117.63],
    );
    stands(
        ParagraphAlignment::Dist,
        &clusters,
        &[0.0, 9.72, 19.45, 80.25, 89.21, NONE, 107.9, 117.63],
    );
    let low = starts(ParagraphAlignment::JustLow, &clusters).expect("the line opens");
    assert!((low[2] - 15.5).abs() < 1e-9 && (low[6] - 109.88).abs() < 0.03);
}

/// Spaces before a line's first word and behind its last stay as wide as they are, and a line of
/// spaces alone opens nowhere.
#[test]
fn a_line_opens_between_its_words() {
    for by in [
        ParagraphAlignment::Just,
        ParagraphAlignment::JustLow,
        ParagraphAlignment::Dist,
        ParagraphAlignment::ThaiDist,
    ] {
        let openings = spread(by, &line(&[("  one two", Other)]), 20.0, false).expect("it opens");
        assert_eq!(openings[0], Opening::default());
        assert_eq!(openings[1], Opening::default());
        assert!(openings[5].after > 0.0);
        assert_eq!(openings[8], Opening::default());
        assert_eq!(spread(by, &line(&[("   ", Other)]), 20.0, false), None);
        assert_eq!(spread(by, &line(&[("one two", Other)]), 0.0, false), None);
        assert_eq!(spread(by, &[], 20.0, false), None);
    }
}

/// The joint a word is drawn out at is the last of its best class.
#[test]
fn a_word_is_drawn_out_at_one_joint() {
    let clusters = arabic("مستشفى");
    assert_eq!(clusters[4].joint, Some(Joint::AfterSeen));
    let openings = spread(ParagraphAlignment::JustLow, &clusters, 2.875, true).expect("it opens");
    let at: Vec<usize> = (0..clusters.len())
        .filter(|&i| openings[i].kashidas > 0)
        .collect();
    assert_eq!(at, [3]);
}

//! What is read of a package is held to its limits, whatever its parts are called and however
//! many packages one document is made of.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::limits::{Entries, Inflated, UnzipError, bound_of, unzip, unzip_after};
use crate::recover::recover_zip;
use crate::{
    ATTRIBUTE_BYTES, ELEMENT_BYTES, Limit, LimitExceeded, NAME_BYTES, ReadLimits, xml_weight,
};

fn package(parts: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        zip.start_file(*name, SimpleFileOptions::default())
            .expect("an entry");
        zip.write_all(bytes).expect("its bytes");
    }
    zip.finish().expect("a package").into_inner()
}

/// 1,000 bytes for an XML part, 2,500 for all of them, no such bound on the others.
fn limits() -> ReadLimits {
    ReadLimits {
        xml_part_bytes: 1_000,
        total_xml_bytes: 2_500,
        ..ReadLimits::default()
    }
}

fn past<T>(result: Result<T, UnzipError>) -> LimitExceeded {
    match result {
        Err(UnzipError::Limit(e)) => e,
        Err(e) => panic!("{e}"),
        Ok(_) => panic!("read past every limit"),
    }
}

#[test]
fn an_entry_name_has_a_greatest_length() {
    let longest = "a".repeat(NAME_BYTES as usize);
    let bytes = package(&[(&longest, b"x")]);
    assert_eq!(unzip(&bytes, &limits()).expect("reads").len(), 1);
    assert_eq!(recover_zip(&bytes, &limits()).expect("reads").len(), 1);
    let bytes = package(&[("a.xml", b"x"), (&format!("{longest}a"), b"x")]);
    let refused = LimitExceeded {
        limit: Limit::NameBytes,
        part: None,
        bound: NAME_BYTES,
    };
    assert_eq!(past(unzip(&bytes, &limits())), refused);
    assert_eq!(past(recover_zip(&bytes, &limits())), refused);
}

#[test]
fn an_entry_read_as_xml_is_held_to_the_xml_limits_whatever_its_name() {
    let bytes = package(&[("page.bin", &[b' '; 1_001]), ("small.bin", &[b' '; 900])]);
    let limits = limits();
    let mut entries = Entries::open(&bytes, &limits).expect("opens");
    assert!(entries.get("page.bin").expect("a binary part").is_some());
    let e = past(entries.xml("page.bin"));
    assert_eq!((e.limit, e.bound), (Limit::XmlPartBytes, 1_000));
    // What was read as XML counts together.
    for _ in 0..2 {
        assert!(entries.xml("small.bin").expect("reads").is_some());
    }
    let e = past(entries.xml("small.bin"));
    assert_eq!((e.limit, e.bound), (Limit::TotalXmlBytes, 2_500));
}

#[test]
fn packages_of_one_document_count_together() {
    let limits = limits();
    let page = [b' '; 900];
    let bytes = package(&[("page.xml", &page), ("page.bin", &page)]);
    let mut total = Inflated::default();
    for _ in 0..2 {
        unzip_after(&bytes, &limits, &mut total).expect("reads");
    }
    assert_eq!(
        past(unzip_after(&bytes, &limits, &mut total)).limit,
        Limit::TotalXmlBytes
    );

    let mut total = Inflated::default();
    unzip_after(&bytes, &limits, &mut total).expect("reads");
    // One more read as XML fits beside the first, a third does not. One that is XML by its
    // name was counted as such already.
    total
        .read_as_xml("page.xml", &page, &limits)
        .expect("counted");
    total.read_as_xml("page.bin", &page, &limits).expect("fits");
    let e = total.read_as_xml("page.bin", &page, &limits);
    assert_eq!(e.expect_err("past").limit, Limit::TotalXmlBytes);
    let short = "<a/>".repeat(51);
    let e = Inflated::default().read_as_xml("page.bin", short.as_bytes(), &limits);
    assert_eq!(e.expect_err("past").limit, Limit::XmlPartBytes);
}

#[test]
fn what_a_damaged_package_inflates_counts() {
    // Stored, so that the bytes that no longer match their checksum are in the package.
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    zip.start_file("page.xml", stored).expect("an entry");
    zip.write_all(&[b'q'; 900]).expect("its bytes");
    let mut bytes = zip.finish().expect("a package").into_inner();
    let at = bytes.iter().position(|b| *b == b'q').expect("the bytes");
    bytes[at] = b'r';
    let mut total = Inflated::default();
    for _ in 0..2 {
        let read = unzip_after(&bytes, &limits(), &mut total);
        assert!(matches!(read, Err(UnzipError::Io(_))), "{read:?}");
    }
    let read = unzip_after(&bytes, &limits(), &mut total);
    assert_eq!(past(read).limit, Limit::TotalXmlBytes);
}

#[test]
fn a_part_taken_back_leaves_its_bytes_to_the_others() {
    let limits = limits();
    let mut total = Inflated::default();
    total.add("page.xml", 900);
    total.add("picture.png", 5_000);
    assert_eq!(total.bytes(), 5_900);
    assert_eq!(bound_of("next.xml", &limits, &total).0, 1_000);
    // Of an XML part the weight counts too, and goes with it.
    let short = "<a/>".repeat(45);
    let other = Inflated::of("other.xml", short.as_bytes());
    total.hold("other.xml", other, &limits).expect("fits");
    assert_eq!(total.bytes(), 5_900 + 180);
    assert_eq!(
        bound_of("next.xml", &limits, &total).0,
        2_500 - 900 - 45 * ELEMENT_BYTES
    );
    let refused = total
        .hold("third.xml", other, &limits)
        .expect_err("no room");
    assert_eq!(refused.limit, Limit::TotalXmlBytes);
    assert_eq!(total.bytes(), 5_900 + 180, "one refused counts nothing");
    total.remove(other);
    total.remove(Inflated::of("picture.png", &[0; 5_000]));
    assert_eq!(total.bytes(), 900);
    assert_eq!(bound_of("next.xml", &limits, &total).0, 1_000);
}

/// An element of a few bytes counts as one of [`ELEMENT_BYTES`], so many short ones pass a limit
/// their bytes do not.
#[test]
fn an_element_counts_as_its_bytes_or_a_least_number_of_them() {
    let long = format!("<a>{}</a>", "x".repeat(900));
    assert_eq!(xml_weight(long.as_bytes()), long.len() as u64);
    let short = |elements: usize| "<a/>".repeat(elements).into_bytes();
    assert_eq!(xml_weight(&short(30)), 30 * ELEMENT_BYTES);
    assert_eq!(xml_weight(b"<?xml?><a></a>"), ELEMENT_BYTES);

    let one = |bytes: &[u8]| package(&[("a.xml", bytes)]);
    for read in [unzip, recover_zip] {
        assert!(read(&one(&short(50)), &limits()).is_ok());
        let e = past(read(&one(&short(51)), &limits()));
        assert_eq!((e.limit, e.bound), (Limit::XmlPartBytes, 1_000));
        let three = [
            ("a.xml", short(48)),
            ("b.xml", short(48)),
            ("c.xml", short(48)),
        ];
        let three: Vec<(&str, &[u8])> = three.iter().map(|(n, b)| (*n, b.as_slice())).collect();
        assert!(read(&package(&three[..2]), &limits()).is_ok());
        let e = past(read(&package(&three), &limits()));
        assert_eq!((e.limit, e.bound), (Limit::TotalXmlBytes, 2_500));
    }
    // A part under another name is weighed where it is read as XML.
    let bytes = package(&[("a.bin", &short(51))]);
    assert!(unzip(&bytes, &limits()).is_ok());
    let mut entries = Entries::open(&bytes, &limits()).expect("opens");
    assert_eq!(past(entries.xml("a.bin")).limit, Limit::XmlPartBytes);
}

/// An attribute has a least cost of its own, so one element with many short ones passes a limit
/// its bytes do not.
#[test]
fn a_short_attribute_counts_as_a_least_number_of_bytes() {
    let one = |attributes: usize| {
        let stated: String = (0..attributes).map(|i| format!(" a{i}=''")).collect();
        format!("<a{stated}/>").into_bytes()
    };
    assert_eq!(xml_weight(&one(90)), ELEMENT_BYTES + 90 * ATTRIBUTE_BYTES);
    let read = |attributes: usize| unzip(&package(&[("a.xml", &one(attributes))]), &limits());
    assert!(one(99).len() < 1_000 && read(98).is_ok());
    assert_eq!(past(read(99)).limit, Limit::XmlPartBytes);
}

/// What the parser reads as text is text to the count, and nothing in it hides what follows.
#[test]
fn only_what_the_parser_reads_as_tags_counts_as_tags() {
    let same = |xml: &str| assert_eq!(xml_weight(xml.as_bytes()), xml.len() as u64, "{xml}");
    same(&format!("<a>{}</a>", "x=\"1\" ".repeat(50)));
    same(&format!("<a b=\"{}\"/>", "c='1' ".repeat(50)));
    same(&format!("<a><!--{}--></a>", "<b c='1'/>".repeat(50)));
    same(&format!("<a><![CDATA[{}]]></a>", "<b c='1'/>".repeat(50)));

    // A quote opened inside a section, a comment or a value closes with it.
    let after = "<b/>".repeat(100);
    let hidden = [
        format!("<a><![CDATA[<c d=\"]]>{after}</a>"),
        format!("<a><!-- <c d=\" -->{after}</a>"),
        format!("<a e='<c d=\"'>{after}</a>"),
        // Nor does an end tag no start tag matches end the count.
        format!("<a></c>{after}</a>"),
    ];
    for xml in hidden {
        assert!(xml_weight(xml.as_bytes()) >= 101 * ELEMENT_BYTES, "{xml}");
    }
}

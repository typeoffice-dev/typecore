//! What is read of a package is held to its limits, whatever its parts are called and however
//! many packages one document is made of.

use std::io::{Cursor, Write};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::limits::{Entries, Inflated, UnzipError, bound_of, unzip, unzip_after};
use crate::recover::recover_zip;
use crate::{Limit, LimitExceeded, NAME_BYTES, ReadLimits};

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
        .read_as_xml("page.xml", 900, &limits)
        .expect("counted");
    total.read_as_xml("page.bin", 900, &limits).expect("fits");
    let e = total.read_as_xml("page.bin", 900, &limits);
    assert_eq!(e.expect_err("past").limit, Limit::TotalXmlBytes);
    let e = Inflated::default().read_as_xml("page.bin", 1_001, &limits);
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
    total.add("other.xml", 900);
    assert_eq!(bound_of("next.xml", &limits, &total).0, 700);
    total.remove("other.xml", 900);
    total.remove("picture.png", 5_000);
    assert_eq!(total.bytes(), 900);
    assert_eq!(bound_of("next.xml", &limits, &total).0, 1_000);
}

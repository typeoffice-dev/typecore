use std::collections::BTreeMap;
use std::sync::Mutex;

use super::*;

/// A source over files kept beside the store, counting its reads.
struct Folder {
    files: BTreeMap<String, Vec<u8>>,
    reads: Mutex<usize>,
}

impl AssetSource for Folder {
    fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        if let Ok(mut n) = self.reads.lock() {
            *n += 1;
        }
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| "no such file".to_owned())
    }
}

/// The size of one picture; small, so hashing in a debug build stays fast.
const PICTURE: usize = 64 * 1024;

/// Twelve pictures of `PICTURE` bytes each, every one different.
fn pictures() -> BTreeMap<String, Vec<u8>> {
    (0..12u8)
        .map(|i| (format!("media/p{i}.png"), vec![i; PICTURE]))
        .collect()
}

#[test]
fn identical_bytes_are_held_once() {
    let mut assets = Assets::new();
    let a = assets.insert("media/logo.png".into(), vec![7; 1000]);
    let b = assets.insert("media/copy-of-logo.png".into(), vec![7; 1000]);
    assets.insert("media/other.png".into(), vec![8; 10]);
    assert_eq!(a, b);
    assert_eq!(a, AssetId::of(&[7; 1000]));
    assert_eq!(assets.len(), 3);
    assert_eq!(assets.distinct(), 2);
    assert_eq!(assets.retained_bytes(), 1010);
    assert_eq!(
        assets.get("media/copy-of-logo.png").as_deref(),
        Some(&[7u8; 1000][..])
    );
    // Replacing one path keeps the content the other still names.
    assets.insert("media/logo.png".into(), vec![9; 4]);
    assert_eq!(
        assets.get("media/copy-of-logo.png").map(|b| b.len()),
        Some(1000)
    );
    assets.remove("media/copy-of-logo.png");
    assert_eq!(assets.distinct(), 2);
    assert_eq!(assets.retained_bytes(), 14);
}

#[test]
fn nothing_is_released_without_a_source() {
    let assets: Assets = pictures().into_iter().collect();
    assert_eq!(assets.release_to(2 * PICTURE), 0);
    assert_eq!(assets.retained_bytes(), 12 * PICTURE);
    assert!(assets.iter().count() == 12);
}

#[test]
fn opening_slides_again_and_again_keeps_the_bytes_held_within_the_budget() {
    let files = pictures();
    let mut assets: Assets = files.clone().into_iter().collect();
    let folder = Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    });
    assets.attach_source(folder.clone());
    let budget = 3 * PICTURE;
    assets.release_to(budget);
    assert!(assets.retained_bytes() <= budget);
    // Six slides of two pictures each, opened in turn K times.
    let mut held_after_first_round = None;
    for round in 0..40 {
        for slide in 0..6 {
            for path in [
                format!("media/p{}.png", 2 * slide),
                format!("media/p{}.png", 2 * slide + 1),
            ] {
                let bytes = assets.load(&path).map(|b| b.to_vec());
                assert_eq!(bytes.as_deref().map(<[u8]>::len), Ok(PICTURE), "{path}");
            }
            assets.release_to(budget);
            assert!(
                assets.retained_bytes() <= budget,
                "round {round} slide {slide}: {} bytes held",
                assets.retained_bytes()
            );
        }
        let held = assets.iter().count();
        match held_after_first_round {
            None => held_after_first_round = Some(held),
            Some(first) => assert_eq!(held, first, "round {round}"),
        }
    }
    // What is held is what was loaded last.
    assert!(assets.get("media/p11.png").is_some());
    assert!(assets.get("media/p0.png").is_none());
    assert!(folder.reads.lock().map(|n| *n).unwrap_or(0) > 0);
}

#[test]
fn a_released_asset_that_changed_on_disk_is_refused() {
    let mut files = pictures();
    let mut assets: Assets = files.clone().into_iter().collect();
    files.insert("media/p0.png".into(), vec![99; 10]);
    assets.attach_source(Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    }));
    assets.release_to(0);
    assert_eq!(assets.retained_bytes(), 0);
    assert_eq!(
        assets.load("media/p0.png").err(),
        Some(AssetError::Changed {
            path: "media/p0.png".into()
        })
    );
    assert_eq!(assets.load("media/p1.png").map(|b| b.len()), Ok(PICTURE));
    assert_eq!(
        assets.load("media/none.png").err(),
        Some(AssetError::Unknown("media/none.png".into()))
    );
}

#[test]
fn equality_ignores_what_is_held() {
    let mut a: Assets = pictures().into_iter().collect();
    let b: Assets = pictures().into_iter().collect();
    a.attach_source(Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    }));
    a.release_to(0);
    assert_eq!(a, b);
}

#[test]
fn copies_share_one_store_and_one_clock() {
    let files = pictures();
    let mut kept: Assets = files.clone().into_iter().collect();
    kept.attach_source(Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    }));
    let shown = kept.clone();
    assert!(shown.shares_store(&kept));
    // A load in one copy is the most recent load in the other; a release in the other lets
    // go of the bytes in both.
    kept.load("media/p0.png").unwrap();
    shown.release_to(PICTURE);
    assert_eq!(kept.retained_bytes(), PICTURE);
    assert_eq!(shown.retained_bytes(), PICTURE);
    assert!(shown.get("media/p0.png").is_some());
    assert!(kept.get("media/p1.png").is_none());
    assert_eq!(kept.store_held(), (12, PICTURE));
}

#[test]
fn a_clone_shares_the_names_until_one_copy_changes_them() {
    let kept: Assets = pictures().into_iter().collect();
    let mut shown = kept.clone();
    assert!(Arc::ptr_eq(&kept.paths, &shown.paths));
    assert_eq!(shown.remove("assets/none.png"), None);
    assert!(
        Arc::ptr_eq(&kept.paths, &shown.paths),
        "removing a file no copy names changes nothing"
    );
    shown.insert("assets/new.png".to_owned(), vec![1, 2, 3]);
    assert!(!kept.contains_key("assets/new.png"));
    assert!(shown.contains_key("assets/new.png"));
    assert_eq!(shown.len(), kept.len() + 1);
    assert_ne!(shown, kept);
    shown.remove("assets/new.png");
    assert_eq!(shown, kept, "the same contents at the same paths again");
}

#[test]
fn a_content_no_copy_names_is_dropped_with_the_last_copy() {
    let mut first: Assets = pictures().into_iter().collect();
    let second = first.clone();
    first.insert("media/new.png".into(), vec![42; 10]);
    assert_eq!(second.store_held(), (13, 12 * PICTURE + 10));
    first.remove("media/new.png");
    assert_eq!(second.store_held(), (12, 12 * PICTURE));
    drop(first);
    assert_eq!(second.store_held().0, 12, "the clone still names them");
    drop(second);
}

#[test]
fn sharing_a_released_content_reads_nothing() {
    let files = pictures();
    let folder = Arc::new(Folder {
        files: files.clone(),
        reads: Mutex::new(0),
    });
    let mut held: Assets = files.into_iter().collect();
    held.attach_source(folder.clone());
    held.release_to(0);
    let mut deck = Assets::sharing(&held);
    for i in 0..12 {
        let path = format!("media/p{i}.png");
        assert!(deck.share(path.clone(), &held, &path).is_some());
    }
    assert_eq!(*folder.reads.lock().unwrap(), 0);
    assert_eq!(deck.retained_bytes(), 0);
    assert_eq!(deck.load("media/p3.png").map(|b| b.len()), Ok(PICTURE));
    assert_eq!(held.retained_bytes(), PICTURE, "loaded once for both");
}

#[test]
fn repeating_inserts_of_new_contents_k_times_keeps_the_store_flat() {
    let files = pictures();
    let mut assets: Assets = files.clone().into_iter().collect();
    assets.attach_source(Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    }));
    let mut held = Vec::new();
    for i in 0..40u32 {
        // A new content replaces the one at the same path every time.
        let mut bytes = vec![0u8; 100];
        bytes[..4].copy_from_slice(&i.to_le_bytes());
        assets.insert("media/edited.png".into(), bytes);
        assets.release_to(2 * PICTURE);
        held.push(assets.store_held());
    }
    assert!(
        held.iter().all(|h| h.0 == 13 && h.1 <= 2 * PICTURE),
        "{held:?}"
    );
    assert!(
        lock(&assets.store.blobs).len() <= 32,
        "dead entries are pruned"
    );
}

#[test]
fn a_release_through_one_copy_reaches_contents_only_another_names() {
    let files = pictures();
    let mut held: Assets = files.clone().into_iter().collect();
    held.attach_source(Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    }));
    // A deck built from the files names one of them.
    let mut deck = Assets::sharing(&held);
    deck.share("media/p0.png".into(), &held, "media/p0.png");
    deck.release_to(PICTURE);
    assert_eq!(held.retained_bytes(), PICTURE);
    assert_eq!(held.store_held(), (12, PICTURE));
}

/// The pictures inserted released, each read from `folder` by a name of its own.
fn released_from(folder: &Arc<Folder>) -> Assets {
    let mut assets = Assets::new();
    for (path, bytes) in &folder.files {
        let source: Arc<dyn AssetSource> = folder.clone();
        assets.insert_released(
            format!("deck/{path}"),
            AssetId::of(bytes),
            bytes.len(),
            source,
            path.clone(),
        );
    }
    assets
}

#[test]
fn a_content_with_a_source_of_its_own_is_held_from_its_first_load() {
    let folder = Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    });
    let assets = released_from(&folder);
    assert_eq!(assets.len(), 12);
    assert_eq!(assets.retained_bytes(), 0, "nothing held before a load");
    assert_eq!(assets.file_len("deck/media/p2.png"), Some(PICTURE));
    assert_eq!(*folder.reads.lock().unwrap(), 0);
    let bytes = assets.load("deck/media/p2.png").unwrap();
    assert_eq!(&bytes[..], &folder.files["media/p2.png"][..]);
    assert_eq!(assets.load("deck/media/p2.png").unwrap().len(), PICTURE);
    assert_eq!(
        *folder.reads.lock().unwrap(),
        1,
        "read once, by its own name"
    );
    assert_eq!(assets.source_reads("deck/media/p2.png"), Some(1));
    assert_eq!(assets.source_reads("deck/media/p3.png"), Some(0));
    assert_eq!(assets.retained_bytes(), PICTURE);
}

#[test]
fn a_content_with_a_source_of_its_own_is_released_past_the_budget_without_a_store_source() {
    let folder = Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    });
    let mut assets = released_from(&folder);
    // One content held with no source to read it again: it stays.
    assets.insert("deck/held.png".into(), vec![99; PICTURE]);
    for i in 0..12 {
        assets.load(&format!("deck/media/p{i}.png")).unwrap();
    }
    assert_eq!(assets.retained_bytes(), 13 * PICTURE);
    assert_eq!(assets.release_to(2 * PICTURE), 11 * PICTURE);
    assert_eq!(assets.retained_bytes(), 2 * PICTURE);
    assert!(
        assets.get("deck/held.png").is_some(),
        "the held content stays"
    );
    assert!(
        assets.get("deck/media/p11.png").is_some(),
        "the latest load stays"
    );
    assert_eq!(assets.load("deck/media/p0.png").unwrap().len(), PICTURE);
    assert_eq!(*folder.reads.lock().unwrap(), 13);
}

#[test]
fn a_content_with_a_source_of_its_own_that_reads_other_bytes_is_refused() {
    let folder = Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    });
    let mut assets = Assets::new();
    let source: Arc<dyn AssetSource> = folder.clone();
    assets.insert_released(
        "deck/p.png".into(),
        AssetId::of(&[1, 2, 3]),
        3,
        source,
        "media/p0.png".into(),
    );
    assert_eq!(
        assets.load("deck/p.png"),
        Err(AssetError::Changed {
            path: "deck/p.png".into()
        })
    );
}

#[test]
fn a_content_with_a_source_of_its_own_is_shared_into_another_store_unread() {
    let folder = Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    });
    let from = released_from(&folder);
    let mut other = Assets::new();
    assert!(
        other
            .share("p.png".into(), &from, "deck/media/p4.png")
            .is_some()
    );
    assert!(!other.shares_store(&from));
    assert_eq!(*folder.reads.lock().unwrap(), 0);
    assert_eq!(other.load("p.png").unwrap().len(), PICTURE);
    assert_eq!(*folder.reads.lock().unwrap(), 1);
}

#[test]
fn a_load_limit_releases_room_for_a_content_and_refuses_one_that_does_not_fit() {
    let folder = Arc::new(Folder {
        files: pictures(),
        reads: Mutex::new(0),
    });
    let mut assets = released_from(&folder);
    assets.set_load_limit(Some(3 * PICTURE));
    for i in 0..12 {
        assets.load(&format!("deck/media/p{i}.png")).unwrap();
        assert!(assets.store_held().1 <= 3 * PICTURE, "after p{i}");
    }
    assert!(
        assets.get("deck/media/p11.png").is_some(),
        "the latest load stays"
    );
    // Two contents held that nothing can read again: one more picture does not fit.
    assets.insert("deck/held1.png".into(), vec![101; PICTURE]);
    assets.insert("deck/held2.png".into(), vec![102; PICTURE]);
    assets.release_to(0);
    assets.insert("deck/held3.png".into(), vec![103; PICTURE / 2]);
    assert_eq!(
        assets.load("deck/media/p0.png"),
        Err(AssetError::Limit {
            path: "deck/media/p0.png".into(),
            bound: 3 * PICTURE
        })
    );
}

/// The identity is the BLAKE3 hash: the empty content and a content hashed in pieces (as a
/// package's parts are while they inflate) have the digests the algorithm defines.
#[test]
fn the_identity_is_the_blake3_hash_of_the_bytes() {
    assert_eq!(
        AssetId::of(b"").to_string(),
        "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
    );
    let bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    let mut hasher = blake3::Hasher::new();
    for piece in bytes.chunks(64 * 1024) {
        hasher.update(piece);
    }
    assert_eq!(AssetId::finish(&hasher), AssetId::of(&bytes));
}

/// A computed content is held when it is put, and once the store releases it is read again
/// from its own source by its own name, not from the store's source by its path, which names
/// no file of the deck.
#[test]
fn a_computed_content_is_read_again_from_its_own_source() {
    let files = pictures();
    let mut assets: Assets = files.clone().into_iter().collect();
    let folder = Arc::new(Folder {
        files: files.clone(),
        reads: Mutex::new(0),
    });
    assets.attach_source(folder.clone());
    let computed = Arc::new(Folder {
        files: BTreeMap::from([("bake".to_string(), vec![42; PICTURE])]),
        reads: Mutex::new(0),
    });
    let bytes: Arc<[u8]> = Arc::from(vec![42; PICTURE]);
    let id = AssetId::of(&bytes);
    let source: Arc<dyn AssetSource> = computed.clone();
    assets.insert_computed(
        ".corrected/p0.png".into(),
        id,
        PICTURE,
        Some(Arc::clone(&bytes)),
        source,
        "bake".into(),
    );
    assert_eq!(assets.id(".corrected/p0.png"), Some(id));
    assert!(
        assets
            .get(".corrected/p0.png")
            .is_some_and(|b| Arc::ptr_eq(&b, &bytes)),
        "held as put, not copied"
    );
    assets.release_to(0);
    assert_eq!(assets.get(".corrected/p0.png"), None, "released");
    assert_eq!(
        assets.load(".corrected/p0.png").map(|b| b.to_vec()),
        Ok(vec![42; PICTURE])
    );
    assert_eq!(*computed.reads.lock().unwrap(), 1);
    assert_eq!(
        *folder.reads.lock().unwrap(),
        0,
        "the store's source is not asked"
    );
    // A deck file whose bytes equal a computed content is read again by its path from the
    // store's source, which names no computed file: the computed content stays loadable.
    let mut both = Assets::sharing(&assets);
    both.insert("media/same.png".into(), vec![7; PICTURE]);
    let same: Arc<[u8]> = Arc::from(vec![7; PICTURE]);
    let source: Arc<dyn AssetSource> = computed.clone();
    both.insert_computed(
        ".corrected/same.png".into(),
        AssetId::of(&same),
        PICTURE,
        Some(same),
        source,
        "bake".into(),
    );
    both.release_to(0);
    assert_eq!(
        both.load(".corrected/same.png").map(|b| b.to_vec()),
        Ok(vec![7; PICTURE])
    );
    // A computed content put released is computed on its first load.
    let mut later = Assets::sharing(&assets);
    let source: Arc<dyn AssetSource> = computed.clone();
    later.insert_computed(
        ".corrected/later.png".into(),
        id,
        PICTURE,
        None,
        source,
        "bake".into(),
    );
    assert_eq!(
        later.load(".corrected/later.png").map(|b| b.len()),
        Ok(PICTURE)
    );
}

#[test]
fn the_names_windows_keeps_for_devices_are_told_in_any_letter_case() {
    for name in ["con", "Nul", "PRN", "aux", "com1", "LPT9"] {
        assert!(is_device_name(name), "{name}");
    }
    for name in ["console", "com", "com10", "lptx", "null", ""] {
        assert!(!is_device_name(name), "{name}");
    }
}

/// A copy may name a file the store's source reads another content for, or none: the file as
/// another build of the document has it.
#[test]
fn a_file_of_another_build_stays_held_past_the_budget() {
    let files = pictures();
    let mut assets: Assets = files.clone().into_iter().collect();
    let folder = Arc::new(Folder {
        files,
        reads: Mutex::new(0),
    });
    assets.attach_source(folder.clone());
    let mut other = assets.clone();
    // Another picture at a path of the document's, and one of the document's at a path it
    // has no file at.
    other.insert_held("media/p0.png".into(), vec![42; PICTURE]);
    other.insert_held("media/before.png".into(), vec![1; PICTURE]);
    assets.release_to(0);
    assert_eq!(assets.store_held().1, 0, "the document's are all released");
    assert_eq!(*folder.reads.lock().unwrap(), 0);
    for (path, value) in [("media/p0.png", 42), ("media/before.png", 1)] {
        assert_eq!(
            other.load(path).map(|b| b.to_vec()),
            Ok(vec![value; PICTURE])
        );
    }
    assert_eq!(*folder.reads.lock().unwrap(), 0, "neither is read again");
    // The document that takes the content for its own holds it within the budget.
    assets.insert("media/p0.png".into(), vec![42; PICTURE]);
    assert_eq!(assets.release_to(0), PICTURE);
    assert_eq!(other.get("media/p0.png").map(|b| b.len()), Some(PICTURE));
    assert_eq!(assets.get("media/p0.png"), None);
}

//! Packages encrypted with a password (MS-OFFCRYPTO): decrypting the package a compound file
//! holds, and encrypting a package into one.
//!
//! The compound file's root storage holds an `EncryptionInfo` stream, which says how the package
//! is encrypted, and an `EncryptedPackage` stream: the package's size as eight bytes, then the
//! package encrypted. Two kinds are read:
//!
//! - agile encryption (`EncryptionInfo` version 4.4, an XML descriptor), which PowerPoint 2010
//!   and later writes: the password and a salt are hashed `spinCount` times into a key that
//!   decrypts the package's own key, and the package is decrypted in 4096-byte segments, each
//!   in CBC mode from an initialisation vector of its own. A keyed hash of the encrypted stream
//!   (`dataIntegrity`) shows whether the stream was changed: a package whose hash is missing or
//!   does not match is opened only when the caller says so, as PowerPoint asks whether to open
//!   such a file before it opens it;
//! - standard encryption (version 2.2, 3.2 or 4.2, AES under the CryptoAPI flags), which
//!   PowerPoint 2007 writes: the password and a salt are hashed 50000 times with SHA-1 into an
//!   AES key, and the package is decrypted in ECB mode.
//!
//! A package protected with rights management (the `DRMEncryptedDataSpace` data space), one whose
//! only key is held by a certificate, and extensible encryption name no password key; they are
//! refused as encryption that cannot be read. Writing uses agile encryption with AES-256 and
//! SHA-512, as PowerPoint does.

use std::fmt;
use std::io::{self, Cursor, Read, Seek, Write};

use aes::cipher::{BlockCipherDecrypt, BlockCipherEncrypt, KeyInit};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, Mac};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use sha1::Sha1;
use sha2::{Digest, Sha256, Sha384, Sha512};

/// The stream that says how a package is encrypted.
const ENCRYPTION_INFO: &str = "EncryptionInfo";
/// The stream that holds the encrypted package.
const ENCRYPTED_PACKAGE: &str = "EncryptedPackage";
/// The stream that names the data space of each protected stream.
const DATA_SPACE_MAP: &str = "\u{6}DataSpaces/DataSpaceMap";
/// The data space a package protected with rights management is stored in.
const RIGHTS_MANAGEMENT_SPACE: &str = "DRMEncryptedDataSpace";

/// Agile encryption encrypts the package in segments of this many bytes.
const SEGMENT: usize = 4096;
/// The block keys MS-OFFCRYPTO 2.3.4.11 and 2.3.4.14 hash into each derived key.
const VERIFIER_INPUT_BLOCK: [u8; 8] = [0xFE, 0xA7, 0xD2, 0x76, 0x3B, 0x4B, 0x9E, 0x79];
const VERIFIER_VALUE_BLOCK: [u8; 8] = [0xD7, 0xAA, 0x0F, 0x6D, 0x30, 0x61, 0x34, 0x4E];
const KEY_VALUE_BLOCK: [u8; 8] = [0x14, 0x6E, 0x0B, 0xE7, 0xAB, 0xAC, 0xD0, 0xD6];
const HMAC_KEY_BLOCK: [u8; 8] = [0x5F, 0xB2, 0xAD, 0x01, 0x0C, 0xB9, 0xE1, 0xF6];
const HMAC_VALUE_BLOCK: [u8; 8] = [0xA0, 0x67, 0x7F, 0x02, 0xB2, 0x2C, 0x84, 0x33];
/// Standard encryption hashes the password this many times (MS-OFFCRYPTO 2.3.4.7).
const STANDARD_SPINS: u32 = 50_000;
/// The CryptoAPI and AES flags of a standard encryption header.
const FLAG_CRYPTOAPI: u32 = 0x04;
const FLAG_EXTERNAL: u32 = 0x10;
const FLAG_AES: u32 = 0x20;
/// The AES algorithm identifiers of a standard encryption header, by key size.
const ALG_AES_128: u32 = 0x660E;
const ALG_AES_192: u32 = 0x660F;
const ALG_AES_256: u32 = 0x6610;
/// The longest password MS-OFFCRYPTO allows, in UTF-16 code units.
const MAX_PASSWORD: usize = 255;
/// The spin count PowerPoint writes.
const WRITE_SPINS: u32 = 100_000;

/// Why an encrypted package could not be opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// The password does not open the package.
    WrongPassword,
    /// The package is encrypted in a way that takes no password, or with an algorithm reading
    /// does not implement: rights management, a certificate key, extensible encryption.
    Unsupported(String),
    /// The compound file or its encryption streams are damaged.
    Damaged(String),
    /// The encrypted stream's keyed hash is missing or does not match: the stream may have been
    /// changed after it was encrypted, or damaged. PowerPoint asks whether to open such a file;
    /// [`decrypt`] opens it only when told to.
    Integrity,
}

impl fmt::Display for CryptoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CryptoError::WrongPassword => write!(f, "the password does not open the package"),
            CryptoError::Unsupported(m) => write!(f, "unsupported encryption: {m}"),
            CryptoError::Damaged(m) => write!(f, "damaged encrypted package: {m}"),
            CryptoError::Integrity => {
                write!(
                    f,
                    "the encrypted package may have been changed or damaged: its integrity \
                     check is missing or does not match"
                )
            }
        }
    }
}

fn damaged(m: impl Into<String>) -> CryptoError {
    CryptoError::Damaged(m.into())
}

/// What an encrypted package's integrity check showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integrity {
    /// The encrypted stream's keyed hash was present and matched.
    Verified,
    /// The encryption has no integrity check: standard encryption (ECB) carries none, so the
    /// stream cannot be verified. PowerPoint opens such a package without asking.
    Unverifiable,
    /// The keyed hash is missing or does not match, and the package was opened as asked.
    Failed,
}

/// A package decrypted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decrypted {
    /// The package's ZIP bytes.
    pub zip: Vec<u8>,
    pub integrity: Integrity,
}

/// Decrypts the package the compound file `bytes` holds with `password`. A package whose
/// integrity check is missing or does not match is refused as [`CryptoError::Integrity`] unless
/// `open_unverified` is set, and then given with [`Integrity::Failed`].
pub fn decrypt(
    bytes: &[u8],
    password: &str,
    open_unverified: bool,
) -> Result<Decrypted, CryptoError> {
    let mut file = cfb::CompoundFile::open(Cursor::new(bytes))
        .map_err(|e| damaged(format!("compound file: {e}")))?;
    if read_stream(&mut file, DATA_SPACE_MAP)
        .ok()
        .is_some_and(|map| names_rights_management(&map))
    {
        return Err(CryptoError::Unsupported(
            "the package is protected with rights management".into(),
        ));
    }
    let info = read_stream(&mut file, ENCRYPTION_INFO)?;
    let package = read_stream(&mut file, ENCRYPTED_PACKAGE)?;
    let major = u16_at(&info, 0).ok_or_else(|| damaged("EncryptionInfo is empty"))?;
    let minor = u16_at(&info, 2).ok_or_else(|| damaged("EncryptionInfo is empty"))?;
    match (major, minor) {
        (4, 4) => decrypt_agile(&info, &package, password, open_unverified),
        (2..=4, 2) => decrypt_standard(&info, &package, password).map(|zip| Decrypted {
            zip,
            integrity: Integrity::Unverifiable,
        }),
        (3 | 4, 3) => Err(CryptoError::Unsupported(
            "extensible encryption names no password key".into(),
        )),
        _ => Err(CryptoError::Unsupported(format!(
            "EncryptionInfo version {major}.{minor}"
        ))),
    }
}

fn read_stream<F: Read + Seek>(
    file: &mut cfb::CompoundFile<F>,
    name: &str,
) -> Result<Vec<u8>, CryptoError> {
    let mut stream = file
        .open_stream(format!("/{name}"))
        .map_err(|e| damaged(format!("{name}: {e}")))?;
    let mut data = Vec::new();
    stream
        .read_to_end(&mut data)
        .map_err(|e| damaged(format!("{name}: {e}")))?;
    Ok(data)
}

/// Whether a `DataSpaceMap` stream names the rights management data space. The names are
/// UTF-16, so the map is searched for the name's code units.
fn names_rights_management(map: &[u8]) -> bool {
    let name: Vec<u8> = RIGHTS_MANAGEMENT_SPACE
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();
    map.windows(name.len()).any(|w| w == name.as_slice())
}

/// The hash algorithms MS-OFFCRYPTO names that reading implements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HashKind {
    Sha1,
    Sha256,
    Sha384,
    Sha512,
}

impl HashKind {
    fn named(name: &str) -> Result<Self, CryptoError> {
        match name {
            "SHA1" | "SHA-1" => Ok(HashKind::Sha1),
            "SHA256" => Ok(HashKind::Sha256),
            "SHA384" => Ok(HashKind::Sha384),
            "SHA512" => Ok(HashKind::Sha512),
            other => Err(CryptoError::Unsupported(format!("hash algorithm {other}"))),
        }
    }

    fn name(self) -> &'static str {
        match self {
            HashKind::Sha1 => "SHA1",
            HashKind::Sha256 => "SHA256",
            HashKind::Sha384 => "SHA384",
            HashKind::Sha512 => "SHA512",
        }
    }

    fn size(self) -> usize {
        match self {
            HashKind::Sha1 => 20,
            HashKind::Sha256 => 32,
            HashKind::Sha384 => 48,
            HashKind::Sha512 => 64,
        }
    }

    /// The hash of the concatenation of `parts`.
    fn hash(self, parts: &[&[u8]]) -> Vec<u8> {
        fn run<D: Digest>(parts: &[&[u8]]) -> Vec<u8> {
            let mut d = D::new();
            for p in parts {
                d.update(p);
            }
            d.finalize().to_vec()
        }
        match self {
            HashKind::Sha1 => run::<Sha1>(parts),
            HashKind::Sha256 => run::<Sha256>(parts),
            HashKind::Sha384 => run::<Sha384>(parts),
            HashKind::Sha512 => run::<Sha512>(parts),
        }
    }

    /// The keyed hash of `data` under `key`.
    fn hmac(self, key: &[u8], data: &[u8]) -> Vec<u8> {
        fn run<M: Mac + KeyInit>(key: &[u8], data: &[u8]) -> Vec<u8> {
            // An HMAC takes a key of any length, so making one cannot fail.
            let mut m = <M as KeyInit>::new_from_slice(key).unwrap_or_else(|_| unreachable!());
            m.update(data);
            m.finalize().into_bytes().to_vec()
        }
        match self {
            HashKind::Sha1 => run::<Hmac<Sha1>>(key, data),
            HashKind::Sha256 => run::<Hmac<Sha256>>(key, data),
            HashKind::Sha384 => run::<Hmac<Sha384>>(key, data),
            HashKind::Sha512 => run::<Hmac<Sha512>>(key, data),
        }
    }
}

/// An AES key of 128, 192 or 256 bits.
enum Cipher {
    Aes128(aes::Aes128),
    Aes192(aes::Aes192),
    Aes256(aes::Aes256),
}

impl Cipher {
    fn new(key: &[u8]) -> Result<Self, CryptoError> {
        let bad = |_| damaged("AES key of a wrong length");
        Ok(match key.len() {
            16 => Cipher::Aes128(aes::Aes128::new_from_slice(key).map_err(bad)?),
            24 => Cipher::Aes192(aes::Aes192::new_from_slice(key).map_err(bad)?),
            32 => Cipher::Aes256(aes::Aes256::new_from_slice(key).map_err(bad)?),
            n => return Err(CryptoError::Unsupported(format!("AES key of {n} bytes"))),
        })
    }

    fn decrypt_block(&self, block: &mut [u8]) {
        let mut b = aes::Block::default();
        b.copy_from_slice(block);
        match self {
            Cipher::Aes128(c) => c.decrypt_block(&mut b),
            Cipher::Aes192(c) => c.decrypt_block(&mut b),
            Cipher::Aes256(c) => c.decrypt_block(&mut b),
        }
        block.copy_from_slice(&b);
    }

    fn encrypt_block(&self, block: &mut [u8]) {
        let mut b = aes::Block::default();
        b.copy_from_slice(block);
        match self {
            Cipher::Aes128(c) => c.encrypt_block(&mut b),
            Cipher::Aes192(c) => c.encrypt_block(&mut b),
            Cipher::Aes256(c) => c.encrypt_block(&mut b),
        }
        block.copy_from_slice(&b);
    }

    /// Decrypts `data`, whole 16-byte blocks, in CBC mode from `iv`.
    fn decrypt_cbc(&self, iv: &[u8], data: &mut [u8]) -> Result<(), CryptoError> {
        if !data.len().is_multiple_of(16) || iv.len() != 16 {
            return Err(damaged("CBC data is not whole blocks"));
        }
        let mut previous = [0u8; 16];
        previous.copy_from_slice(iv);
        for block in data.as_chunks_mut::<16>().0 {
            let mut cipher_text = [0u8; 16];
            cipher_text.copy_from_slice(block);
            self.decrypt_block(block);
            for (b, p) in block.iter_mut().zip(previous) {
                *b ^= p;
            }
            previous = cipher_text;
        }
        Ok(())
    }

    /// Encrypts `data`, whole 16-byte blocks, in CBC mode from `iv`.
    fn encrypt_cbc(&self, iv: &[u8], data: &mut [u8]) {
        let mut previous = [0u8; 16];
        previous.copy_from_slice(&iv[..16]);
        for block in data.as_chunks_mut::<16>().0 {
            for (b, p) in block.iter_mut().zip(previous) {
                *b ^= p;
            }
            self.encrypt_block(block);
            previous.copy_from_slice(block);
        }
    }

    /// Decrypts `data`, whole 16-byte blocks, in ECB mode.
    fn decrypt_ecb(&self, data: &mut [u8]) -> Result<(), CryptoError> {
        if !data.len().is_multiple_of(16) {
            return Err(damaged("ECB data is not whole blocks"));
        }
        for block in data.as_chunks_mut::<16>().0 {
            self.decrypt_block(block);
        }
        Ok(())
    }
}

/// The password as the key derivation reads it: UTF-16 little endian, at most 255 code units.
fn password_bytes(password: &str) -> Vec<u8> {
    password
        .encode_utf16()
        .take(MAX_PASSWORD)
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// `bytes` cut or padded with `pad` to `len` bytes (MS-OFFCRYPTO 2.3.4.11).
fn fit(mut bytes: Vec<u8>, len: usize, pad: u8) -> Vec<u8> {
    bytes.resize(len, pad);
    bytes
}

/// The hash the password and `salt` are spun into: `H0 = H(salt + password)`, then
/// `Hn = H(n - 1 + Hn-1)` `spins` times (MS-OFFCRYPTO 2.3.4.7 and 2.3.4.11).
fn spun(hash: HashKind, salt: &[u8], password: &str, spins: u32) -> Vec<u8> {
    let mut h = hash.hash(&[salt, &password_bytes(password)]);
    for i in 0..spins {
        h = hash.hash(&[&i.to_le_bytes(), &h]);
    }
    h
}

/// What an agile descriptor's `keyData` element states.
#[derive(Debug, Default)]
struct KeyData {
    salt: Vec<u8>,
    block_size: usize,
    key_bits: usize,
    hash: Option<HashKind>,
}

/// What its password key encryptor states.
#[derive(Debug, Default)]
struct PasswordKey {
    spins: u32,
    salt: Vec<u8>,
    block_size: usize,
    key_bits: usize,
    hash: Option<HashKind>,
    verifier_input: Vec<u8>,
    verifier_value: Vec<u8>,
    key_value: Vec<u8>,
}

/// An agile descriptor, read.
#[derive(Debug, Default)]
struct Agile {
    key_data: KeyData,
    hmac_key: Vec<u8>,
    hmac_value: Vec<u8>,
    password: Option<PasswordKey>,
    /// Whether a key encryptor of another kind (a certificate) is present.
    other_encryptor: bool,
}

fn attribute(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes()
        .with_checks(false)
        .flatten()
        .find(|a| a.key.local_name().as_ref() == name)
        .map(|a| a.value.into_owned())
}

fn base64_attribute(e: &BytesStart<'_>, name: &str) -> Result<Vec<u8>, CryptoError> {
    let text =
        attribute(e, name).ok_or_else(|| damaged(format!("agile descriptor lacks {}", name)))?;
    BASE64
        .decode(text.trim())
        .map_err(|e| damaged(format!("agile descriptor base64: {e}")))
}

fn number_attribute(e: &BytesStart<'_>, name: &str) -> Result<usize, CryptoError> {
    attribute(e, name)
        .and_then(|v| v.trim().parse().ok())
        .ok_or_else(|| damaged(format!("agile descriptor lacks {}", name)))
}

/// The key size an element states, in bits: one of AES's three sizes, or the element is refused
/// before any key is made from it.
fn key_bits_attribute(e: &BytesStart<'_>) -> Result<usize, CryptoError> {
    match number_attribute(e, "keyBits")? {
        bits @ (128 | 192 | 256) => Ok(bits),
        other => Err(CryptoError::Unsupported(format!("AES key of {other} bits"))),
    }
}

/// The hash an element names, checked against the `hashSize` it states.
fn hash_attribute(e: &BytesStart<'_>) -> Result<HashKind, CryptoError> {
    let hash = HashKind::named(&attribute(e, "hashAlgorithm").unwrap_or_default())?;
    if number_attribute(e, "hashSize")? != hash.size() {
        return Err(damaged(format!("hashSize disagrees with {}", hash.name())));
    }
    Ok(hash)
}

/// The salt an element holds, checked against the `saltSize` it states. MS-OFFCRYPTO bounds a
/// salt at 1 to 65536 bytes.
fn salt_attribute(e: &BytesStart<'_>) -> Result<Vec<u8>, CryptoError> {
    let salt = base64_attribute(e, "saltValue")?;
    if number_attribute(e, "saltSize")? != salt.len() || !(1..=65_536).contains(&salt.len()) {
        return Err(damaged("saltSize disagrees with the salt"));
    }
    Ok(salt)
}

/// Checks the cipher an element names: reading implements AES in CBC mode only.
fn check_cipher(e: &BytesStart<'_>) -> Result<(), CryptoError> {
    let algorithm = attribute(e, "cipherAlgorithm").unwrap_or_default();
    let chaining = attribute(e, "cipherChaining").unwrap_or_default();
    if algorithm != "AES" {
        return Err(CryptoError::Unsupported(format!(
            "cipher algorithm {algorithm}"
        )));
    }
    if chaining != "ChainingModeCBC" {
        return Err(CryptoError::Unsupported(format!(
            "cipher chaining {chaining}"
        )));
    }
    Ok(())
}

/// The password key encryptor's namespace.
const PASSWORD_ENCRYPTOR: &str = "http://schemas.microsoft.com/office/2006/keyEncryptor/password";

fn read_agile(xml: &[u8]) -> Result<Agile, CryptoError> {
    let mut reader = Reader::from_reader(xml);
    let mut agile = Agile::default();
    let mut encryptor_uri: Option<String> = None;
    loop {
        let event = reader
            .read_event()
            .map_err(|e| damaged(format!("agile descriptor: {e}")))?;
        match event {
            Event::Start(e) | Event::Empty(e) => match e.local_name().as_ref() {
                "keyData" => {
                    check_cipher(&e)?;
                    agile.key_data = KeyData {
                        salt: salt_attribute(&e)?,
                        block_size: number_attribute(&e, "blockSize")?,
                        key_bits: key_bits_attribute(&e)?,
                        hash: Some(hash_attribute(&e)?),
                    };
                }
                "dataIntegrity" => {
                    agile.hmac_key = base64_attribute(&e, "encryptedHmacKey")?;
                    agile.hmac_value = base64_attribute(&e, "encryptedHmacValue")?;
                }
                "keyEncryptor" => {
                    encryptor_uri = attribute(&e, "uri");
                    if encryptor_uri.as_deref() != Some(PASSWORD_ENCRYPTOR) {
                        agile.other_encryptor = true;
                    }
                }
                "encryptedKey" if encryptor_uri.as_deref() == Some(PASSWORD_ENCRYPTOR) => {
                    check_cipher(&e)?;
                    let spins = number_attribute(&e, "spinCount")?;
                    // MS-OFFCRYPTO bounds the spin count at ten million.
                    if spins > 10_000_000 {
                        return Err(damaged("spin count above 10000000"));
                    }
                    agile.password = Some(PasswordKey {
                        spins: u32::try_from(spins).map_err(|_| damaged("spin count"))?,
                        salt: salt_attribute(&e)?,
                        block_size: number_attribute(&e, "blockSize")?,
                        key_bits: key_bits_attribute(&e)?,
                        hash: Some(hash_attribute(&e)?),
                        verifier_input: base64_attribute(&e, "encryptedVerifierHashInput")?,
                        verifier_value: base64_attribute(&e, "encryptedVerifierHashValue")?,
                        key_value: base64_attribute(&e, "encryptedKeyValue")?,
                    });
                }
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(agile)
}

fn decrypt_agile(
    info: &[u8],
    package: &[u8],
    password: &str,
    open_unverified: bool,
) -> Result<Decrypted, CryptoError> {
    let xml = info
        .get(8..)
        .ok_or_else(|| damaged("EncryptionInfo is cut short"))?;
    let agile = read_agile(xml)?;
    let Some(key) = &agile.password else {
        return Err(CryptoError::Unsupported(if agile.other_encryptor {
            "the package's key is held by a certificate".into()
        } else {
            "the package names no key encryptor".into()
        }));
    };
    let key_hash = key
        .hash
        .ok_or_else(|| damaged("password key names no hash"))?;
    let data_hash = agile
        .key_data
        .hash
        .ok_or_else(|| damaged("keyData names no hash"))?;
    if key.block_size != 16 || agile.key_data.block_size != 16 {
        return Err(damaged("AES block size other than 16"));
    }
    // Each encrypted value is its plain size padded to whole blocks: the verifier input the
    // salt's, the verifier hash the hash's, the key the key bits'.
    let padded = |n: usize| n.next_multiple_of(16);
    if key.verifier_input.len() != padded(key.salt.len())
        || key.verifier_value.len() != padded(key_hash.size())
        || key.key_value.len() != padded(agile.key_data.key_bits / 8)
    {
        return Err(damaged("an encrypted value of the wrong length"));
    }
    let h = spun(key_hash, &key.salt, password, key.spins);
    let key_bytes = key.key_bits / 8;
    let derived = |block: &[u8; 8]| fit(key_hash.hash(&[&h, block]), key_bytes, 0x36);
    let iv = fit(key.salt.clone(), 16, 0x36);

    let mut input = key.verifier_input.clone();
    Cipher::new(&derived(&VERIFIER_INPUT_BLOCK))?.decrypt_cbc(&iv, &mut input)?;
    let mut value = key.verifier_value.clone();
    Cipher::new(&derived(&VERIFIER_VALUE_BLOCK))?.decrypt_cbc(&iv, &mut value)?;
    let input = input
        .get(..key.salt.len())
        .ok_or_else(|| damaged("verifier input shorter than the salt"))?;
    let expected = key_hash.hash(&[input]);
    if value.get(..expected.len()) != Some(expected.as_slice()) {
        return Err(CryptoError::WrongPassword);
    }

    let mut secret = key.key_value.clone();
    Cipher::new(&derived(&KEY_VALUE_BLOCK))?.decrypt_cbc(&iv, &mut secret)?;
    let secret = secret
        .get(..agile.key_data.key_bits / 8)
        .ok_or_else(|| damaged("package key shorter than its key bits"))?
        .to_vec();
    let cipher = Cipher::new(&secret)?;

    // A missing integrity check and one that does not match take the same question in
    // PowerPoint 16.114: it asks whether to open a file that may have been changed or damaged.
    let verified = !agile.hmac_key.is_empty() && {
        let size = data_hash.size();
        let salt = &agile.key_data.salt;
        let mut hmac_key = agile.hmac_key.clone();
        cipher.decrypt_cbc(
            &fit(data_hash.hash(&[salt, &HMAC_KEY_BLOCK]), 16, 0x36),
            &mut hmac_key,
        )?;
        let mut hmac_value = agile.hmac_value.clone();
        cipher.decrypt_cbc(
            &fit(data_hash.hash(&[salt, &HMAC_VALUE_BLOCK]), 16, 0x36),
            &mut hmac_value,
        )?;
        let hmac_key = hmac_key
            .get(..size)
            .ok_or_else(|| damaged("HMAC key shorter than the hash"))?;
        hmac_value.get(..size) == Some(data_hash.hmac(hmac_key, package).as_slice())
    };
    if !verified && !open_unverified {
        return Err(CryptoError::Integrity);
    }

    let size = package_size(package)?;
    let mut out = Vec::with_capacity(size);
    for (index, segment) in package[8..].chunks(SEGMENT).enumerate() {
        let index = u32::try_from(index).map_err(|_| damaged("too many segments"))?;
        let iv = fit(
            data_hash.hash(&[&agile.key_data.salt, &index.to_le_bytes()]),
            16,
            0x36,
        );
        let mut segment = segment.to_vec();
        // The last segment is padded to whole blocks; a stream cut inside a block is damaged.
        cipher.decrypt_cbc(&iv, &mut segment)?;
        out.extend_from_slice(&segment);
        if out.len() >= size {
            break;
        }
    }
    Ok(Decrypted {
        zip: finish(out, size)?,
        integrity: if verified {
            Integrity::Verified
        } else {
            Integrity::Failed
        },
    })
}

/// The package's size, the first eight bytes of `EncryptedPackage`, checked against the stream.
fn package_size(package: &[u8]) -> Result<usize, CryptoError> {
    let raw: [u8; 8] = package
        .get(..8)
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| damaged("EncryptedPackage is cut short"))?;
    let size = usize::try_from(u64::from_le_bytes(raw))
        .map_err(|_| damaged("package size past the address space"))?;
    if size > package.len() - 8 {
        return Err(damaged("package size past the encrypted stream"));
    }
    Ok(size)
}

fn finish(mut out: Vec<u8>, size: usize) -> Result<Vec<u8>, CryptoError> {
    if out.len() < size {
        return Err(damaged("encrypted stream shorter than the package size"));
    }
    out.truncate(size);
    Ok(out)
}

fn decrypt_standard(info: &[u8], package: &[u8], password: &str) -> Result<Vec<u8>, CryptoError> {
    let cut = || damaged("EncryptionInfo is cut short");
    let flags = u32_at(info, 4).ok_or_else(cut)?;
    if flags & FLAG_EXTERNAL != 0 {
        return Err(CryptoError::Unsupported(
            "extensible encryption names no password key".into(),
        ));
    }
    if flags & FLAG_CRYPTOAPI == 0 || flags & FLAG_AES == 0 {
        return Err(CryptoError::Unsupported(
            "standard encryption other than AES".into(),
        ));
    }
    let header_size = usize::try_from(u32_at(info, 8).ok_or_else(cut)?).map_err(|_| cut())?;
    let header_end = header_size.checked_add(12).ok_or_else(cut)?;
    let header = info.get(12..header_end).ok_or_else(cut)?;
    let algorithm = u32_at(header, 8).ok_or_else(cut)?;
    let key_bits = u32_at(header, 16).ok_or_else(cut)?;
    let expected_bits = match algorithm {
        ALG_AES_128 => 128,
        ALG_AES_192 => 192,
        ALG_AES_256 => 256,
        other => {
            return Err(CryptoError::Unsupported(format!(
                "algorithm identifier {other:#x}"
            )));
        }
    };
    if key_bits != expected_bits {
        return Err(damaged("key size disagrees with the algorithm"));
    }
    let verifier = info.get(header_end..).ok_or_else(cut)?;
    let salt_size = usize::try_from(u32_at(verifier, 0).ok_or_else(cut)?).map_err(|_| cut())?;
    if salt_size != 16 {
        return Err(damaged("standard encryption salt other than 16 bytes"));
    }
    let salt = verifier.get(4..20).ok_or_else(cut)?;
    let mut encrypted_verifier = verifier.get(20..36).ok_or_else(cut)?.to_vec();
    let hash_size = usize::try_from(u32_at(verifier, 36).ok_or_else(cut)?).map_err(|_| cut())?;
    let mut encrypted_hash = verifier.get(40..72).ok_or_else(cut)?.to_vec();

    let key = standard_key(salt, password, key_bits as usize / 8);
    let cipher = Cipher::new(&key)?;
    cipher.decrypt_ecb(&mut encrypted_verifier)?;
    cipher.decrypt_ecb(&mut encrypted_hash)?;
    let expected = HashKind::Sha1.hash(&[&encrypted_verifier]);
    if hash_size != expected.len() || encrypted_hash.get(..hash_size) != Some(expected.as_slice()) {
        return Err(CryptoError::WrongPassword);
    }

    let size = package_size(package)?;
    let body = &package[8..];
    let whole = body.len() - body.len() % 16;
    let mut out = body[..whole].to_vec();
    cipher.decrypt_ecb(&mut out)?;
    finish(out, size)
}

/// The AES key standard encryption derives from the password (MS-OFFCRYPTO 2.3.4.7).
fn standard_key(salt: &[u8], password: &str, key_bytes: usize) -> Vec<u8> {
    let h = spun(HashKind::Sha1, salt, password, STANDARD_SPINS);
    let h_final = HashKind::Sha1.hash(&[&h, &0u32.to_le_bytes()]);
    let mut buffer1 = [0x36u8; 64];
    let mut buffer2 = [0x5Cu8; 64];
    for (i, b) in h_final.iter().enumerate() {
        buffer1[i] ^= b;
        buffer2[i] ^= b;
    }
    let mut x = HashKind::Sha1.hash(&[&buffer1]);
    x.extend(HashKind::Sha1.hash(&[&buffer2]));
    x.truncate(key_bytes);
    x
}

/// Encrypts the package `zip` with `password` into a compound file, with agile encryption under
/// AES-256 and SHA-512 at PowerPoint's spin count. `random` fills the salts and keys it is
/// handed: the package's key, the password key's salt, the data salt, the verifier and the
/// integrity key.
pub fn encrypt(
    zip: &[u8],
    password: &str,
    random: &mut dyn FnMut(&mut [u8]),
) -> Result<Vec<u8>, CryptoError> {
    let hash = HashKind::Sha512;
    let mut secret = vec![0u8; 32];
    let mut key_salt = vec![0u8; 16];
    let mut data_salt = vec![0u8; 16];
    let mut verifier = vec![0u8; 16];
    let mut hmac_key = vec![0u8; hash.size()];
    random(&mut secret);
    random(&mut key_salt);
    random(&mut data_salt);
    random(&mut verifier);
    random(&mut hmac_key);

    let cipher = Cipher::new(&secret)?;
    let mut package = (zip.len() as u64).to_le_bytes().to_vec();
    for (index, segment) in zip.chunks(SEGMENT).enumerate() {
        let index = u32::try_from(index).map_err(|_| damaged("too many segments"))?;
        let iv = fit(hash.hash(&[&data_salt, &index.to_le_bytes()]), 16, 0x36);
        let mut segment = segment.to_vec();
        segment.resize(segment.len().next_multiple_of(16), 0);
        cipher.encrypt_cbc(&iv, &mut segment);
        package.extend_from_slice(&segment);
    }

    let encrypt_padded = |key: &Cipher, iv: &[u8], data: &[u8]| {
        let mut data = data.to_vec();
        data.resize(data.len().next_multiple_of(16), 0);
        key.encrypt_cbc(iv, &mut data);
        data
    };
    let hmac_value = hash.hmac(&hmac_key, &package);
    let encrypted_hmac_key = encrypt_padded(
        &cipher,
        &fit(hash.hash(&[&data_salt, &HMAC_KEY_BLOCK]), 16, 0x36),
        &hmac_key,
    );
    let encrypted_hmac_value = encrypt_padded(
        &cipher,
        &fit(hash.hash(&[&data_salt, &HMAC_VALUE_BLOCK]), 16, 0x36),
        &hmac_value,
    );

    let h = spun(hash, &key_salt, password, WRITE_SPINS);
    let derived = |block: &[u8; 8]| fit(hash.hash(&[&h, block]), 32, 0x36);
    let iv = fit(key_salt.clone(), 16, 0x36);
    let verifier_input = encrypt_padded(
        &Cipher::new(&derived(&VERIFIER_INPUT_BLOCK))?,
        &iv,
        &verifier,
    );
    let verifier_value = encrypt_padded(
        &Cipher::new(&derived(&VERIFIER_VALUE_BLOCK))?,
        &iv,
        &hash.hash(&[&verifier]),
    );
    let key_value = encrypt_padded(&Cipher::new(&derived(&KEY_VALUE_BLOCK))?, &iv, &secret);

    let b = |v: &[u8]| BASE64.encode(v);
    let descriptor = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\r\n\
         <encryption xmlns=\"http://schemas.microsoft.com/office/2006/encryption\" \
         xmlns:p=\"{PASSWORD_ENCRYPTOR}\" \
         xmlns:c=\"http://schemas.microsoft.com/office/2006/keyEncryptor/certificate\">\
         <keyData saltSize=\"16\" blockSize=\"16\" keyBits=\"256\" hashSize=\"{size}\" \
         cipherAlgorithm=\"AES\" cipherChaining=\"ChainingModeCBC\" hashAlgorithm=\"{name}\" \
         saltValue=\"{data_salt}\"/>\
         <dataIntegrity encryptedHmacKey=\"{hmac_key}\" encryptedHmacValue=\"{hmac_value}\"/>\
         <keyEncryptors><keyEncryptor uri=\"{PASSWORD_ENCRYPTOR}\">\
         <p:encryptedKey spinCount=\"{WRITE_SPINS}\" saltSize=\"16\" blockSize=\"16\" \
         keyBits=\"256\" hashSize=\"{size}\" cipherAlgorithm=\"AES\" \
         cipherChaining=\"ChainingModeCBC\" hashAlgorithm=\"{name}\" saltValue=\"{key_salt}\" \
         encryptedVerifierHashInput=\"{input}\" encryptedVerifierHashValue=\"{value}\" \
         encryptedKeyValue=\"{key_value}\"/></keyEncryptor></keyEncryptors></encryption>",
        size = hash.size(),
        name = hash.name(),
        data_salt = b(&data_salt),
        hmac_key = b(&encrypted_hmac_key),
        hmac_value = b(&encrypted_hmac_value),
        key_salt = b(&key_salt),
        input = b(&verifier_input),
        value = b(&verifier_value),
        key_value = b(&key_value),
    );
    let mut info = vec![4, 0, 4, 0, 0x40, 0, 0, 0];
    info.extend_from_slice(descriptor.as_bytes());

    let mut file = cfb::CompoundFile::create(Cursor::new(Vec::new()))
        .map_err(|e| damaged(format!("compound file: {e}")))?;
    write_data_spaces(&mut file)?;
    for (name, data) in [(ENCRYPTION_INFO, &info), (ENCRYPTED_PACKAGE, &package)] {
        let mut stream = file
            .create_stream(format!("/{name}"))
            .map_err(|e| damaged(format!("{name}: {e}")))?;
        stream
            .write_all(data)
            .map_err(|e| damaged(format!("{name}: {e}")))?;
    }
    file.flush()
        .map_err(|e| damaged(format!("compound file: {e}")))?;
    Ok(file.into_inner().into_inner())
}

/// Writes the `\u{6}DataSpaces` storage MS-OFFCRYPTO 2.1 requires beside the encryption streams:
/// the version, the map that puts `EncryptedPackage` in the `StrongEncryptionDataSpace`, that data
/// space's definition, which names the `StrongEncryptionTransform`, and the transform's
/// description.
fn write_data_spaces<F: Read + Write + Seek>(
    file: &mut cfb::CompoundFile<F>,
) -> Result<(), CryptoError> {
    let space = "StrongEncryptionDataSpace";
    let transform = "StrongEncryptionTransform";
    let storage = |e: io::Error| damaged(format!("DataSpaces: {e}"));
    file.create_storage("/\u{6}DataSpaces").map_err(storage)?;
    file.create_storage("/\u{6}DataSpaces/DataSpaceInfo")
        .map_err(storage)?;
    file.create_storage("/\u{6}DataSpaces/TransformInfo")
        .map_err(storage)?;
    file.create_storage(format!("/\u{6}DataSpaces/TransformInfo/{transform}"))
        .map_err(storage)?;

    let mut version = Vec::new();
    unicode_string(&mut version, "Microsoft.Container.DataSpaces");
    for _ in 0..3 {
        version.extend_from_slice(&1u16.to_le_bytes());
        version.extend_from_slice(&0u16.to_le_bytes());
    }

    let mut entry = Vec::new();
    entry.extend_from_slice(&1u32.to_le_bytes());
    entry.extend_from_slice(&0u32.to_le_bytes());
    unicode_string(&mut entry, ENCRYPTED_PACKAGE);
    unicode_string(&mut entry, space);
    let mut map = Vec::new();
    map.extend_from_slice(&8u32.to_le_bytes());
    map.extend_from_slice(&1u32.to_le_bytes());
    map.extend_from_slice(&(entry.len() as u32 + 4).to_le_bytes());
    map.extend_from_slice(&entry);

    let mut definition = Vec::new();
    definition.extend_from_slice(&8u32.to_le_bytes());
    definition.extend_from_slice(&1u32.to_le_bytes());
    unicode_string(&mut definition, transform);

    let mut header = Vec::new();
    header.extend_from_slice(&1u32.to_le_bytes());
    unicode_string(&mut header, "{FF9A3F03-56EF-4613-BDD5-5A41C1D07246}");
    let mut primary = Vec::new();
    primary.extend_from_slice(&(header.len() as u32 + 4).to_le_bytes());
    primary.extend_from_slice(&header);
    unicode_string(&mut primary, "Microsoft.Container.EncryptionTransform");
    for _ in 0..3 {
        primary.extend_from_slice(&1u16.to_le_bytes());
        primary.extend_from_slice(&0u16.to_le_bytes());
    }
    primary.extend_from_slice(&0u32.to_le_bytes());
    primary.extend_from_slice(&0u32.to_le_bytes());
    primary.extend_from_slice(&0u32.to_le_bytes());
    primary.extend_from_slice(&4u32.to_le_bytes());

    for (path, data) in [
        ("/\u{6}DataSpaces/Version".to_string(), version),
        ("/\u{6}DataSpaces/DataSpaceMap".to_string(), map),
        (
            format!("/\u{6}DataSpaces/DataSpaceInfo/{space}"),
            definition,
        ),
        (
            format!("/\u{6}DataSpaces/TransformInfo/{transform}/\u{6}Primary"),
            primary,
        ),
    ] {
        let mut stream = file.create_stream(&path).map_err(storage)?;
        stream.write_all(&data).map_err(storage)?;
    }
    Ok(())
}

/// Appends a length-prefixed UTF-16 string padded to four bytes (MS-OFFCRYPTO 2.1.2).
fn unicode_string(out: &mut Vec<u8>, text: &str) {
    let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    out.extend_from_slice(&(units.len() as u32).to_le_bytes());
    out.extend_from_slice(&units);
    out.resize(out.len().next_multiple_of(4), 0);
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counter() -> impl FnMut(&mut [u8]) {
        let mut n = 0u8;
        move |buf: &mut [u8]| {
            for b in buf {
                n = n.wrapping_mul(31).wrapping_add(7);
                *b = n;
            }
        }
    }

    #[test]
    fn a_package_encrypted_comes_back_with_its_password_only() {
        let zip: Vec<u8> = (0..10_000u32).map(|i| (i % 251) as u8).collect();
        let file = encrypt(&zip, "pässwörd", &mut counter()).unwrap();
        assert_eq!(
            decrypt(&file, "pässwörd", false).unwrap(),
            Decrypted {
                zip,
                integrity: Integrity::Verified
            }
        );
        assert_eq!(
            decrypt(&file, "password", false),
            Err(CryptoError::WrongPassword)
        );
    }

    #[test]
    fn a_changed_encrypted_stream_fails_its_integrity_check() {
        let zip = vec![5u8; 5000];
        let file = encrypt(&zip, "x", &mut counter()).unwrap();
        let mut compound = cfb::CompoundFile::open(Cursor::new(file)).unwrap();
        let mut package = read_stream(&mut compound, ENCRYPTED_PACKAGE).unwrap();
        let last = package.len() - 1;
        package[last] ^= 1;
        compound
            .create_stream("/EncryptedPackage")
            .unwrap()
            .write_all(&package)
            .unwrap();
        compound.flush().unwrap();
        let bytes = compound.into_inner().into_inner();
        assert_eq!(decrypt(&bytes, "x", false), Err(CryptoError::Integrity));
        assert_eq!(
            decrypt(&bytes, "x", true).unwrap().integrity,
            Integrity::Failed
        );
    }

    /// `file` with its agile descriptor rewritten by `edit`.
    fn with_descriptor(file: &[u8], edit: impl Fn(&str) -> String) -> Vec<u8> {
        let mut compound = cfb::CompoundFile::open(Cursor::new(file.to_vec())).unwrap();
        let info = read_stream(&mut compound, ENCRYPTION_INFO).unwrap();
        let mut out = info[..8].to_vec();
        out.extend_from_slice(edit(std::str::from_utf8(&info[8..]).unwrap()).as_bytes());
        compound
            .create_stream("/EncryptionInfo")
            .unwrap()
            .write_all(&out)
            .unwrap();
        compound.flush().unwrap();
        compound.into_inner().into_inner()
    }

    #[test]
    fn a_package_without_an_integrity_check_opens_only_when_told_to() {
        let zip = vec![3u8; 7000];
        let file = encrypt(&zip, "x", &mut counter()).unwrap();
        let bare = with_descriptor(&file, |x| {
            let at = x.find("<dataIntegrity").unwrap();
            let end = at + x[at..].find("/>").unwrap() + 2;
            format!("{}{}", &x[..at], &x[end..])
        });
        assert_eq!(decrypt(&bare, "x", false), Err(CryptoError::Integrity));
        assert_eq!(
            decrypt(&bare, "x", true).unwrap(),
            Decrypted {
                zip,
                integrity: Integrity::Failed
            }
        );
    }

    #[test]
    fn a_key_size_aes_does_not_have_is_refused_before_a_key_is_made() {
        let file = encrypt(&[1u8; 100], "x", &mut counter()).unwrap();
        for (nth, bits) in [
            (0, "18446744073709551608"),
            (1, "18446744073709551608"),
            (0, "64"),
            (1, "200"),
        ] {
            let edited = with_descriptor(&file, |x| {
                let at = x.match_indices("keyBits=\"256\"").nth(nth).unwrap().0;
                format!(
                    "{}keyBits=\"{bits}\"{}",
                    &x[..at],
                    &x[at + "keyBits=\"256\"".len()..]
                )
            });
            assert!(
                matches!(
                    decrypt(&edited, "x", true),
                    Err(CryptoError::Unsupported(_))
                ),
                "element {nth}, {bits} bits"
            );
        }
    }

    #[test]
    fn an_encrypted_value_of_the_wrong_length_is_damage() {
        let file = encrypt(&[1u8; 100], "x", &mut counter()).unwrap();
        for name in [
            "encryptedVerifierHashInput",
            "encryptedVerifierHashValue",
            "encryptedKeyValue",
        ] {
            let edited = with_descriptor(&file, |x| {
                let key = format!("{name}=\"");
                let at = x.find(&key).unwrap() + key.len();
                let end = at + x[at..].find('"').unwrap();
                let mut value = BASE64.decode(&x[at..end]).unwrap();
                value.extend_from_slice(&[0; 16]);
                format!("{}{}{}", &x[..at], BASE64.encode(&value), &x[end..])
            });
            assert!(
                matches!(decrypt(&edited, "x", true), Err(CryptoError::Damaged(_))),
                "{name}"
            );
        }
    }

    #[test]
    fn a_hash_or_salt_size_that_contradicts_its_value_is_damage() {
        let file = encrypt(&[1u8; 100], "x", &mut counter()).unwrap();
        for (from, to) in [
            ("hashSize=\"64\"", "hashSize=\"20\""),
            ("saltSize=\"16\"", "saltSize=\"99999\""),
        ] {
            for nth in 0..2 {
                let edited = with_descriptor(&file, |x| {
                    let at = x.match_indices(from).nth(nth).unwrap().0;
                    format!("{}{to}{}", &x[..at], &x[at + from.len()..])
                });
                assert!(
                    matches!(decrypt(&edited, "x", true), Err(CryptoError::Damaged(_))),
                    "{to} on element {nth}"
                );
            }
        }
    }

    #[test]
    fn the_standard_key_follows_the_derivation_of_ms_offcrypto() {
        // MS-OFFCRYPTO 2.3.4.7 for a fixed salt: the key is the first 16 bytes of
        // SHA1(0x36 pad XOR Hfinal) + SHA1(0x5C pad XOR Hfinal).
        let salt = [1u8; 16];
        let key = standard_key(&salt, "tika", 16);
        let h = spun(HashKind::Sha1, &salt, "tika", STANDARD_SPINS);
        let h_final = HashKind::Sha1.hash(&[&h, &[0, 0, 0, 0]]);
        let mut pad = [0x36u8; 64];
        for (p, b) in pad.iter_mut().zip(&h_final) {
            *p ^= b;
        }
        assert_eq!(key, HashKind::Sha1.hash(&[&pad])[..16].to_vec());
    }
}

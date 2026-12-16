//! Who signed an APK: the signer certificate from its APK Signing Block.
//!
//! This reads the certificate; it does not verify the signature. The phone's
//! package manager does that when it installs, and it refuses an update not
//! signed like the installed app. The CLI reads the certificate to catch a
//! wrong file early and to compare it with the release certificate compiled
//! into release builds of the CLI (docs/src/dev/building.md).
//!
//! Format: <https://source.android.com/docs/security/features/apksigning/v2>
//! and the v3 page next to it.

use sha2::{Digest, Sha256};

const EOCD_MAGIC: u32 = 0x0605_4b50;
const EOCD_SIZE: usize = 22;
const BLOCK_MAGIC: &[u8; 16] = b"APK Sig Block 42";
const V2_ID: u32 = 0x7109_871a;
const V3_ID: u32 = 0xf053_68c0;

/// SHA-256 of the release signing certificate, when this CLI was built with
/// one (`QUITLOCK_RELEASE_CERT_SHA256` at build time). Development builds of
/// the CLI have none.
pub fn release_cert_sha256() -> Option<[u8; 32]> {
    let text = option_env!("QUITLOCK_RELEASE_CERT_SHA256")?;
    let mut out = [0u8; 32];
    hex::decode_to_slice(text.trim().to_ascii_lowercase(), &mut out).ok()?;
    Some(out)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// Not a ZIP file, or a damaged one.
    NotZip,
    /// A ZIP without an APK Signature Scheme v2 or v3 signature.
    Unsigned,
    /// The signing block is there but cannot be read.
    BadBlock,
    /// No readable compiled AndroidManifest.xml.
    BadManifest,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NotZip => "not an APK (not a readable ZIP file)",
            Error::Unsigned => "the APK has no v2 or v3 signature",
            Error::BadBlock => "the APK's signing block is damaged",
            Error::BadManifest => "the APK has no readable AndroidManifest.xml",
        })
    }
}

impl std::error::Error for Error {}

/// SHA-256 of the signer certificate (the first certificate of the first
/// signer), from the v3 block if present, else the v2 block. The same value
/// `apksigner verify --print-certs` shows.
pub fn signer_cert_sha256(apk: &[u8]) -> Result<[u8; 32], Error> {
    let cd_offset = central_directory_offset(apk)?;
    let pairs = signing_block(apk, cd_offset)?;
    let block = pairs
        .iter()
        .find(|(id, _)| *id == V3_ID)
        .or_else(|| pairs.iter().find(|(id, _)| *id == V2_ID))
        .map(|(_, value)| *value)
        .ok_or(Error::Unsigned)?;
    let cert = first_certificate(block).ok_or(Error::BadBlock)?;
    Ok(Sha256::digest(cert).into())
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn u64_at(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_le_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

/// Find the End of Central Directory record and read the central directory offset.
fn central_directory_offset(apk: &[u8]) -> Result<usize, Error> {
    if apk.len() < EOCD_SIZE {
        return Err(Error::NotZip);
    }
    // The record is at the end, followed by a comment of at most 65535 bytes.
    let lowest = apk.len().saturating_sub(EOCD_SIZE + 0xffff);
    let mut at = apk.len() - EOCD_SIZE;
    loop {
        if u32_at(apk, at) == Some(EOCD_MAGIC)
            && u16_at(apk, at + 20).map(usize::from) == Some(apk.len() - at - EOCD_SIZE)
        {
            let offset = u32_at(apk, at + 16).ok_or(Error::NotZip)? as usize;
            if offset > at {
                return Err(Error::NotZip);
            }
            return Ok(offset);
        }
        if at == lowest {
            return Err(Error::NotZip);
        }
        at -= 1;
    }
}

/// The ID-value pairs of the APK Signing Block, which ends where the central directory starts.
fn signing_block(apk: &[u8], cd_offset: usize) -> Result<Vec<(u32, &[u8])>, Error> {
    // Footer: size (u64), then the 16-byte magic, right before the central directory.
    let footer = cd_offset.checked_sub(24).ok_or(Error::Unsigned)?;
    if apk.get(footer + 8..cd_offset) != Some(BLOCK_MAGIC.as_slice()) {
        return Err(Error::Unsigned);
    }
    let size = u64_at(apk, footer).ok_or(Error::BadBlock)?;
    // The size counts everything after the leading size field.
    let size = usize::try_from(size).map_err(|_| Error::BadBlock)?;
    let start = cd_offset
        .checked_sub(size)
        .and_then(|s| s.checked_sub(8))
        .ok_or(Error::BadBlock)?;
    if u64_at(apk, start) != Some(size as u64) {
        return Err(Error::BadBlock);
    }
    let mut pairs = Vec::new();
    let mut at = start + 8;
    while at < footer {
        let len = u64_at(apk, at).ok_or(Error::BadBlock)?;
        let len = usize::try_from(len).map_err(|_| Error::BadBlock)?;
        let value_end = (at + 8).checked_add(len).ok_or(Error::BadBlock)?;
        if len < 4 || value_end > footer {
            return Err(Error::BadBlock);
        }
        let id = u32_at(apk, at + 8).ok_or(Error::BadBlock)?;
        pairs.push((id, &apk[at + 12..value_end]));
        at = value_end;
    }
    Ok(pairs)
}

/// A u32-length-prefixed slice at the front of `data`, and what follows it.
fn prefixed(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let len = u32_at(data, 0)? as usize;
    let end = 4usize.checked_add(len)?;
    Some((data.get(4..end)?, data.get(end..)?))
}

/// signers → first signer → signed data → (digests, certificates) → first certificate.
/// The layout up to the certificates is the same in v2 and v3.
fn first_certificate(block: &[u8]) -> Option<&[u8]> {
    let (signers, _) = prefixed(block)?;
    let (signer, _) = prefixed(signers)?;
    let (signed_data, _) = prefixed(signer)?;
    let (_digests, rest) = prefixed(signed_data)?;
    let (certificates, _) = prefixed(rest)?;
    let (certificate, _) = prefixed(certificates)?;
    (!certificate.is_empty()).then_some(certificate)
}

/// The package name in the APK's binary `AndroidManifest.xml`, read before
/// installing it to tell a release build from a dev build.
pub fn package_name(apk: &[u8]) -> Result<String, Error> {
    Ok(manifest(apk)?.package)
}

/// What the APK's manifest says it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub package: String,
    /// `android:versionCode`; Android refuses to update to a lower one.
    pub version_code: Option<u32>,
    /// `android:versionName`, such as `1.2.3`.
    pub version_name: Option<String>,
}

/// The package and version in the APK's binary `AndroidManifest.xml`.
pub fn manifest(apk: &[u8]) -> Result<Manifest, Error> {
    let xml = zip_entry(apk, "AndroidManifest.xml")?;
    manifest_info(&xml).ok_or(Error::BadManifest)
}

const CENTRAL_MAGIC: u32 = 0x0201_4b50;
const LOCAL_MAGIC: u32 = 0x0403_4b50;
/// A compiled manifest is a few KiB; this bounds the inflated size.
const MAX_MANIFEST: usize = 1 << 20;

/// One file from a ZIP, stored or deflated.
fn zip_entry(zip: &[u8], wanted: &str) -> Result<Vec<u8>, Error> {
    let mut at = central_directory_offset(zip)?;
    while u32_at(zip, at) == Some(CENTRAL_MAGIC) {
        let field = |offset: usize| {
            u16_at(zip, at + offset)
                .map(usize::from)
                .ok_or(Error::NotZip)
        };
        let method = field(10)?;
        let compressed = u32_at(zip, at + 20).ok_or(Error::NotZip)? as usize;
        let (name_len, extra_len, comment_len) = (field(28)?, field(30)?, field(32)?);
        let local = u32_at(zip, at + 42).ok_or(Error::NotZip)? as usize;
        let name = zip.get(at + 46..at + 46 + name_len).ok_or(Error::NotZip)?;
        if name == wanted.as_bytes() {
            if u32_at(zip, local) != Some(LOCAL_MAGIC) {
                return Err(Error::NotZip);
            }
            let local_name = u16_at(zip, local + 26).ok_or(Error::NotZip)? as usize;
            let local_extra = u16_at(zip, local + 28).ok_or(Error::NotZip)? as usize;
            let start = local + 30 + local_name + local_extra;
            let data = zip
                .get(start..start.checked_add(compressed).ok_or(Error::NotZip)?)
                .ok_or(Error::NotZip)?;
            return match method {
                0 => Ok(data.to_vec()),
                8 => miniz_oxide::inflate::decompress_to_vec_with_limit(data, MAX_MANIFEST)
                    .map_err(|_| Error::BadManifest),
                _ => Err(Error::BadManifest),
            };
        }
        at += 46 + name_len + extra_len + comment_len;
    }
    Err(Error::BadManifest)
}

/// Android's binary XML: a string pool, a resource map, then elements. The
/// first element is `<manifest>`; its `package` attribute is the package
/// name, and `android:versionCode` and `android:versionName` the version.
/// The android attributes are matched by resource ID, as Android does, since
/// a build may rename them in the string pool.
fn manifest_info(xml: &[u8]) -> Option<Manifest> {
    const XML: u16 = 0x0003;
    const STRING_POOL: u16 = 0x0001;
    const RESOURCE_MAP: u16 = 0x0180;
    const START_ELEMENT: u16 = 0x0102;
    const TYPE_STRING: u8 = 0x03;
    const TYPE_INT_DEC: u8 = 0x10;
    const TYPE_INT_HEX: u8 = 0x11;
    const VERSION_CODE: u32 = 0x0101_021b;
    const VERSION_NAME: u32 = 0x0101_021c;
    if u16_at(xml, 0)? != XML {
        return None;
    }
    let mut at = usize::from(u16_at(xml, 2)?);
    let mut strings: Option<Vec<String>> = None;
    let mut resource_ids: Vec<u32> = Vec::new();
    while at + 8 <= xml.len() {
        let kind = u16_at(xml, at)?;
        let header = usize::from(u16_at(xml, at + 2)?);
        let size = u32_at(xml, at + 4)? as usize;
        if size < 8 || at.checked_add(size)? > xml.len() {
            return None;
        }
        let chunk = &xml[at..at + size];
        match kind {
            STRING_POOL => strings = Some(string_pool(chunk)?),
            RESOURCE_MAP => {
                resource_ids = (header..size)
                    .step_by(4)
                    .map_while(|n| u32_at(chunk, n))
                    .collect()
            }
            START_ELEMENT => {
                let strings = strings.as_ref()?;
                if strings.get(u32_at(chunk, 20)? as usize)? != "manifest" {
                    return None;
                }
                let start = header + usize::from(u16_at(chunk, 24)?);
                let width = usize::from(u16_at(chunk, 26)?);
                let count = usize::from(u16_at(chunk, 28)?);
                let mut found = Manifest {
                    package: String::new(),
                    version_code: None,
                    version_name: None,
                };
                for n in 0..count {
                    let attr = start + n * width;
                    let name = u32_at(chunk, attr + 4)? as usize;
                    let id = resource_ids.get(name).copied();
                    let raw = u32_at(chunk, attr + 8)?;
                    let kind = *chunk.get(attr + 15)?;
                    let data = u32_at(chunk, attr + 16)?;
                    let text = || {
                        let index = if raw != u32::MAX {
                            raw
                        } else if kind == TYPE_STRING {
                            data
                        } else {
                            return None;
                        };
                        strings.get(index as usize).cloned()
                    };
                    if id == Some(VERSION_CODE) {
                        found.version_code =
                            matches!(kind, TYPE_INT_DEC | TYPE_INT_HEX).then_some(data);
                    } else if id == Some(VERSION_NAME) {
                        found.version_name = text();
                    } else if id.is_none() && strings.get(name)? == "package" {
                        found.package = text()?;
                    }
                }
                return (!found.package.is_empty()).then_some(found);
            }
            _ => {}
        }
        at += size;
    }
    None
}

fn string_pool(chunk: &[u8]) -> Option<Vec<String>> {
    const UTF8: u32 = 0x100;
    let header = usize::from(u16_at(chunk, 2)?);
    let count = u32_at(chunk, 8)? as usize;
    let utf8 = u32_at(chunk, 16)? & UTF8 != 0;
    let data = u32_at(chunk, 20)? as usize;
    if count > chunk.len() / 4 {
        return None;
    }
    (0..count)
        .map(|n| {
            let at = data.checked_add(u32_at(chunk, header + n * 4)? as usize)?;
            if utf8 {
                // Length in characters, then in bytes; each one or two bytes.
                let skip = |at: usize| -> Option<(usize, usize)> {
                    let first = usize::from(*chunk.get(at)?);
                    if first & 0x80 == 0 {
                        Some((first, at + 1))
                    } else {
                        Some((
                            (first & 0x7f) << 8 | usize::from(*chunk.get(at + 1)?),
                            at + 2,
                        ))
                    }
                };
                let (_, at) = skip(at)?;
                let (bytes, at) = skip(at)?;
                String::from_utf8(chunk.get(at..at + bytes)?.to_vec()).ok()
            } else {
                let first = usize::from(u16_at(chunk, at)?);
                let (units, at) = if first & 0x8000 == 0 {
                    (first, at + 2)
                } else {
                    (
                        (first & 0x7fff) << 16 | usize::from(u16_at(chunk, at + 2)?),
                        at + 4,
                    )
                };
                let raw = chunk.get(at..at.checked_add(units * 2)?)?;
                let units: Vec<u16> = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .collect();
                String::from_utf16(&units).ok()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(format!(
            "{}/tests/fixtures/{name}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap()
    }

    #[test]
    fn reads_the_signer_certificate_like_apksigner() {
        // Expected values from `apksigner verify --print-certs` (tests/fixtures/README.md).
        assert_eq!(
            hex::encode(signer_cert_sha256(&fixture("signed-v2.apk.bin")).unwrap()),
            "fbffa6e2d6b7c354b2b820f76c4939b33d002ede232e5b5cf3d44c62f05637d4"
        );
        assert_eq!(
            hex::encode(signer_cert_sha256(&fixture("signed-v3.apk.bin")).unwrap()),
            "92e54621c3c16b1c1b38c293c71b3a65156c4218d2030aa58d714cee1199387f"
        );
    }

    #[test]
    fn refuses_unsigned_and_broken_files() {
        assert_eq!(
            signer_cert_sha256(&fixture("unsigned.zip.bin")),
            Err(Error::Unsigned)
        );
        assert_eq!(signer_cert_sha256(b"hello"), Err(Error::NotZip));
        assert_eq!(signer_cert_sha256(&[0u8; 100]), Err(Error::NotZip));

        let apk = fixture("signed-v2.apk.bin");
        // Cut anywhere: never a panic, never a certificate.
        for cut in (0..apk.len()).step_by(97) {
            assert!(signer_cert_sha256(&apk[..cut]).is_err(), "cut at {cut}");
        }
        // Flip each byte of the signing block's size fields and pair headers in turn.
        let cd = central_directory_offset(&apk).unwrap();
        for at in cd.saturating_sub(4200)..cd {
            let mut broken = apk.clone();
            broken[at] ^= 0xff;
            // May still parse (a flipped certificate byte gives another hash); must not panic.
            let _ = signer_cert_sha256(&broken);
        }
    }

    #[test]
    fn release_certificate_is_absent_in_development_builds() {
        if option_env!("QUITLOCK_RELEASE_CERT_SHA256").is_none() {
            assert_eq!(release_cert_sha256(), None);
        }
    }

    #[test]
    fn reads_the_package_name_like_aapt2() {
        // Expected values from `aapt2 dump packagename` on the APKs these
        // manifests were taken from (tests/fixtures/README.md).
        assert_eq!(
            package_name(&fixture("dev-manifest.zip.bin")).unwrap(),
            "org.quitlock.dev"
        );
        assert_eq!(
            package_name(&fixture("release-manifest.zip.bin")).unwrap(),
            "org.quitlock"
        );
    }

    #[test]
    fn reads_the_version_like_aapt2() {
        // Expected values from `aapt2 dump badging` on the APKs these
        // manifests were taken from (tests/fixtures/README.md).
        assert_eq!(
            manifest(&fixture("release-1.2.3-manifest.zip.bin")).unwrap(),
            Manifest {
                package: "org.quitlock".into(),
                version_code: Some(1_002_003),
                version_name: Some("1.2.3".into()),
            }
        );
        let dev = manifest(&fixture("dev-manifest.zip.bin")).unwrap();
        assert_eq!(
            (dev.version_code, dev.version_name.as_deref()),
            (Some(1), Some("0.0.0"))
        );
    }

    #[test]
    fn a_missing_or_damaged_manifest_is_an_error_not_a_panic() {
        // The signing fixtures carry a plain-text manifest.
        assert_eq!(
            package_name(&fixture("signed-v2.apk.bin")),
            Err(Error::BadManifest)
        );
        assert_eq!(package_name(b"hello"), Err(Error::NotZip));
        let zip = fixture("dev-manifest.zip.bin");
        for at in 0..zip.len() {
            let mut broken = zip.clone();
            broken[at] ^= 0x5a;
            let _ = package_name(&broken);
        }
        let xml = zip_entry(&zip, "AndroidManifest.xml").unwrap();
        for cut in 0..xml.len() {
            assert!(manifest_info(&xml[..cut]).is_none_or(|m| m.package == "org.quitlock.dev"));
        }
    }
}

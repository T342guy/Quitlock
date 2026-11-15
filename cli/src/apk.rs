//! Who signed an APK: the signer certificate from its APK Signing Block.
//!
//! This reads the certificate; it does not verify the signature. The phone's
//! package manager does that when it installs, and it refuses an update not
//! signed like the installed app. The CLI reads the certificate to catch a
//! wrong file early and to compare it with the release certificate compiled
//! into release builds of the CLI (QUITLOCK_SPEC.md section 13).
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
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Error::NotZip => "not an APK (not a readable ZIP file)",
            Error::Unsigned => "the APK has no v2 or v3 signature",
            Error::BadBlock => "the APK's signing block is damaged",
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
}

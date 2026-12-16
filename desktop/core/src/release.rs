//! QuitLock's APK: from a GitHub release or a file, and what it is
//! (docs/src/dev/releasing.md). The download is one of the only two
//! network calls on the desktop; nothing fetched is trusted until the phone
//! checks the signer, the owner's signature and the delay.

use std::path::Path;

use sha2::Digest;

use crate::github::{self, Client, checksum_for};
use crate::preflight::{DEV_PACKAGE, RELEASE_PACKAGE};
use crate::{Error, apk, files};

/// An APK and where it came from, for display.
pub struct ApkSource {
    pub apk: Vec<u8>,
    pub label: String,
}

/// How a GitHub download is going.
pub enum Progress<'a> {
    Asking {
        repo: &'a str,
        tag: Option<&'a str>,
    },
    /// No release matches this program's version; the latest is used.
    NoMatch {
        tag: &'a str,
    },
    PreRelease {
        tag: &'a str,
    },
    Downloading {
        name: &'a str,
        size: u64,
    },
    Verified {
        name: &'a str,
    },
}

impl Progress<'_> {
    pub fn text(&self) -> String {
        match self {
            Progress::Asking { repo, tag } => format!(
                "Asking GitHub for {} of {repo}...",
                tag.map_or("the latest release".to_string(), |t| format!("release {t}"))
            ),
            Progress::NoMatch { tag } => format!(
                "There is no release {tag}, the version of this program, so the latest release is used. Update this program to the same version afterwards."
            ),
            Progress::PreRelease { tag } => format!("{tag} is marked as a pre-release."),
            Progress::Downloading { name, size } => format!("Downloading {name} ({size} bytes)..."),
            Progress::Verified { name } => format!("{name} matches the release's SHA256SUMS."),
        }
    }
}

/// The token for GitHub's API, if one is set (`GH_TOKEN` or `GITHUB_TOKEN`).
pub fn github_token() -> Option<String> {
    let set = |name| {
        std::env::var(name)
            .ok()
            .filter(|v: &String| !v.trim().is_empty())
    };
    set("GH_TOKEN").or_else(|| set("GITHUB_TOKEN"))
}

/// Download the APK of a release (the latest, or `tag`) and check it
/// against the release's SHA256SUMS, which catches only a damaged download.
pub fn fetch_from_github(
    repo: &str,
    tag: Option<&str>,
    progress: &mut dyn FnMut(Progress),
) -> Result<ApkSource, Error> {
    let client = Client::new(repo, github_token())?;
    progress(Progress::Asking { repo, tag });
    let release = client.release(tag)?;
    download_checked(&client, repo, release, progress)
}

/// Download the APK of the release that matches this program's version (tag
/// `v` and the version), for setting a phone up: the app and this program
/// then speak the same protocol and settings. With no such release (a
/// development build of this program, or a release taken down), the latest
/// is used, and [`Progress::NoMatch`] says so.
pub fn fetch_matching(repo: &str, progress: &mut dyn FnMut(Progress)) -> Result<ApkSource, Error> {
    let tag = matching_tag();
    let client = Client::new(repo, github_token())?;
    progress(Progress::Asking {
        repo,
        tag: Some(&tag),
    });
    let release = match client.release(Some(&tag)) {
        Err(github::Error::NotFound { .. }) => {
            tracing::warn!(%tag, "no release matches this program; using the latest");
            progress(Progress::NoMatch { tag: &tag });
            client.release(None)?
        }
        other => other?,
    };
    download_checked(&client, repo, release, progress)
}

/// The tag of the release of this program's version, as release.yml tags them.
fn matching_tag() -> String {
    format!("v{}", env!("CARGO_PKG_VERSION"))
}

/// Download [release]'s APK and check it against its SHA256SUMS.
fn download_checked(
    client: &Client,
    repo: &str,
    release: github::Release,
    progress: &mut dyn FnMut(Progress),
) -> Result<ApkSource, Error> {
    tracing::info!(
        tag = %release.tag,
        prerelease = release.prerelease,
        apk = %release.apk.name,
        size = release.apk.size,
        "release found"
    );
    if release.prerelease {
        progress(Progress::PreRelease { tag: &release.tag });
    }
    progress(Progress::Downloading {
        name: &release.apk.name,
        size: release.apk.size,
    });
    let sums = client.download(&release.sums)?;
    let apk = client.download(&release.apk)?;
    let listed =
        checksum_for(&String::from_utf8_lossy(&sums), &release.apk.name).ok_or_else(|| {
            format!(
                "SHA256SUMS in release {} does not list {}",
                release.tag, release.apk.name
            )
        })?;
    let got: [u8; 32] = sha2::Sha256::digest(&apk).into();
    if got != listed {
        tracing::warn!(apk = %release.apk.name, "the download does not match SHA256SUMS");
        return Err(format!(
            "the downloaded {} does not match SHA256SUMS; it was damaged on the way. Try again.",
            release.apk.name
        )
        .into());
    }
    progress(Progress::Verified {
        name: &release.apk.name,
    });
    Ok(ApkSource {
        apk,
        label: format!(
            "GitHub release {} of {repo}{}, file {}",
            release.tag,
            if release.published_at.is_empty() {
                String::new()
            } else {
                format!(" (published {})", release.published_at)
            },
            release.apk.name
        ),
    })
}

/// An APK from a file.
pub fn from_file(path: &Path) -> Result<ApkSource, Error> {
    Ok(ApkSource {
        apk: files::read(path)?,
        label: path.display().to_string(),
    })
}

/// Which QuitLock build an APK is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// Signed with the release certificate.
    Release,
    /// Removable at once; for development and testing (its tester mode
    /// behaves as a release otherwise).
    Dev,
}

impl Build {
    pub fn package(self) -> &'static str {
        match self {
            Build::Release => RELEASE_PACKAGE,
            Build::Dev => DEV_PACKAGE,
        }
    }

    /// A warning for builds that are not for real use.
    pub fn warning(self) -> Option<&'static str> {
        match self {
            Build::Release => None,
            Build::Dev => Some(
                "this is a DEV build of QuitLock. It can be removed instantly and is not for real use; use the release build from a QuitLock release for that.",
            ),
        }
    }
}

/// Check an APK is a QuitLock build this program may set a phone up with.
pub fn check_apk(apk: &[u8]) -> Result<Build, Error> {
    let package = apk::package_name(apk)?;
    let signer = apk::signer_cert_sha256(apk)?;
    match package.as_str() {
        RELEASE_PACKAGE => match apk::release_cert_sha256() {
            Some(release) if release == signer => Ok(Build::Release),
            Some(_) => Err("this APK claims to be QuitLock but is NOT signed with the release certificate. Do not install it.".into()),
            None => Err("this program was built without the release certificate, so it cannot check a release APK and \
                provisions dev builds only. Use one from a QuitLock release."
                .into()),
        },
        DEV_PACKAGE => Ok(Build::Dev),
        other => Err(format!("this APK is {other}, not QuitLock").into()),
    }
}

/// What an update's APK is, for the person signing it.
#[derive(Debug, Clone)]
pub struct UpdateFacts {
    pub sha256: [u8; 32],
    pub signer: [u8; 32],
    /// Whether it is signed with the release certificate; None when this
    /// program was built without it and cannot tell.
    pub release_signed: Option<bool>,
}

/// Check an update's APK before signing it: its size, hash and signer.
pub fn update_facts(apk: &[u8]) -> Result<UpdateFacts, Error> {
    if apk.len() as u64 > github::MAX_APK {
        return Err(format!(
            "the APK is {} bytes; the phone accepts at most {}",
            apk.len(),
            github::MAX_APK
        )
        .into());
    }
    let signer = apk::signer_cert_sha256(apk)?;
    Ok(UpdateFacts {
        sha256: sha2::Sha256::digest(apk).into(),
        signer,
        release_signed: apk::release_cert_sha256().map(|r| r == signer),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_matching_tag_is_one_github_is_asked_for() {
        // A tag refused before asking would fail setup instead of falling
        // back to the latest release.
        let tag = matching_tag();
        assert!(github::valid_tag(&tag), "{tag}");
        assert_eq!(tag, format!("v{}", env!("CARGO_PKG_VERSION")));
    }
}

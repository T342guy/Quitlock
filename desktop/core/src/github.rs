//! Fetch a release APK from GitHub, for `quitlock update --github`.
//!
//! This and the DNS filter check (dnscheck.rs) are QuitLock's only network
//! code, both on the computer; the phone's own code opens no network
//! connection (docs/src/design/overview.md, "No third-party services").
//! What it downloads is not trusted for anything: the SHA256SUMS file from
//! the same release only catches a damaged download. Who signed the APK is
//! checked against the release certificate, and the phone refuses any APK
//! not signed like the installed app. The user's own key signs the update
//! bundle, and the update waits out the phone's delay like any loosening.
//!
//! Release layout this expects (written by the release workflow): one asset
//! named `quitlock-<version>.apk` and one named `SHA256SUMS`, in the format
//! `sha256sum` writes.

use std::time::Duration;

/// The repository releases come from, unless `--repo` says otherwise.
pub const DEFAULT_REPO: &str = match option_env!("QUITLOCK_GITHUB_REPO") {
    Some(repo) => repo,
    None => "T342guy/Quitlock",
};

/// The phone refuses larger APKs (docs/src/protocol/bundles.md, "update").
pub const MAX_APK: u64 = 64 * 1024 * 1024;
const MAX_SUMS: u64 = 64 * 1024;
const API: &str = "https://api.github.com";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub id: u64,
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub tag: String,
    pub published_at: String,
    pub prerelease: bool,
    pub apk: Asset,
    pub sums: Asset,
}

#[derive(Debug)]
pub enum Error {
    BadArgument(String),
    NotFound { private_hint: bool },
    Denied(u16),
    Http(String),
    BadRelease(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::BadArgument(text) | Error::BadRelease(text) => f.write_str(text),
            Error::NotFound { private_hint: true } => f.write_str(
                "GitHub found no such release. If the repository is private, set GH_TOKEN (or GITHUB_TOKEN) to a token that can read it.",
            ),
            Error::NotFound { private_hint: false } => {
                f.write_str("GitHub found no such release, or the token cannot read the repository")
            }
            Error::Denied(code) => write!(
                f,
                "GitHub refused the request (HTTP {code}): the token is not valid, or the rate limit was reached"
            ),
            Error::Http(text) => write!(f, "could not reach GitHub: {text}"),
        }
    }
}

impl std::error::Error for Error {}

fn valid_repo(repo: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.len() <= 100
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
            && p != "."
            && p != ".."
    };
    matches!(repo.split_once('/'), Some((owner, name)) if part(owner) && part(name))
}

pub(crate) fn valid_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 100
        && tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.+".contains(&b))
}

/// Read a release description from the GitHub API's JSON.
pub fn parse_release(json: &str) -> Result<Release, Error> {
    let bad = |what: &str| Error::BadRelease(format!("unexpected answer from GitHub: {what}"));
    let value: serde_json::Value = serde_json::from_str(json).map_err(|_| bad("not JSON"))?;
    let text =
        |v: &serde_json::Value, key: &str| v.get(key).and_then(|s| s.as_str()).map(str::to_owned);
    let tag = text(&value, "tag_name").ok_or_else(|| bad("no tag"))?;
    let assets = value
        .get("assets")
        .and_then(|a| a.as_array())
        .ok_or_else(|| bad("no assets"))?
        .iter()
        .map(|a| {
            Some(Asset {
                id: a.get("id")?.as_u64()?,
                name: text(a, "name")?,
                size: a.get("size")?.as_u64()?,
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| bad("an asset without id, name or size"))?;

    let apks: Vec<&Asset> = assets
        .iter()
        .filter(|a| a.name.starts_with("quitlock-") && a.name.ends_with(".apk"))
        .collect();
    let apk = match apks.as_slice() {
        [one] => (*one).clone(),
        [] => {
            return Err(Error::BadRelease(format!(
                "release {tag} has no app (no asset named quitlock-<version>.apk)"
            )));
        }
        _ => {
            return Err(Error::BadRelease(format!(
                "release {tag} has more than one app file; expected exactly one quitlock-<version>.apk"
            )));
        }
    };
    let sums = assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .cloned()
        .ok_or_else(|| Error::BadRelease(format!("release {tag} has no SHA256SUMS file")))?;
    if apk.size > MAX_APK {
        return Err(Error::BadRelease(format!(
            "the app file in release {tag} is {} bytes; the phone accepts at most {MAX_APK}",
            apk.size
        )));
    }
    Ok(Release {
        tag,
        published_at: text(&value, "published_at").unwrap_or_default(),
        prerelease: value
            .get("prerelease")
            .and_then(|p| p.as_bool())
            .unwrap_or(false),
        apk,
        sums,
    })
}

/// The hash `SHA256SUMS` lists for `name`, in `sha256sum` format
/// (`<64 hex>  <name>`, or `*<name>` in binary mode).
pub fn checksum_for(sums: &str, name: &str) -> Option<[u8; 32]> {
    sums.lines().find_map(|line| {
        let (hash, file) = line.trim_end().split_once(' ')?;
        let file = file.trim_start_matches(' ').trim_start_matches('*');
        if file != name {
            return None;
        }
        let mut out = [0u8; 32];
        hex::decode_to_slice(hash.to_ascii_lowercase(), &mut out).ok()?;
        Some(out)
    })
}

/// A GitHub API client. The token, if any, goes only to api.github.com;
/// it is not sent on to the host a download redirects to.
pub struct Client {
    agent: ureq::Agent,
    repo: String,
    token: Option<String>,
}

impl Client {
    pub fn new(repo: &str, token: Option<String>) -> Result<Client, Error> {
        if !valid_repo(repo) {
            return Err(Error::BadArgument(format!(
                "--repo must look like owner/name, got {repo:?}"
            )));
        }
        let agent = ureq::Agent::config_builder()
            .https_only(true)
            .user_agent(concat!("quitlock-cli/", env!("CARGO_PKG_VERSION")))
            .redirect_auth_headers(ureq::config::RedirectAuthHeaders::Never)
            .timeout_connect(Some(Duration::from_secs(20)))
            .timeout_global(Some(Duration::from_secs(600)))
            // ring, as the DNS check uses (dnscheck::tls_provider says why),
            // and the bundled web roots, which are ureq's default.
            .tls_config(
                ureq::tls::TlsConfig::builder()
                    .provider(ureq::tls::TlsProvider::Rustls)
                    .unversioned_rustls_crypto_provider(crate::dnscheck::tls_provider())
                    .build(),
            )
            .build()
            .into();
        Ok(Client {
            agent,
            repo: repo.to_owned(),
            token: token.filter(|t| !t.trim().is_empty()),
        })
    }

    fn get(&self, url: &str, accept: &str, limit: u64) -> Result<Vec<u8>, Error> {
        let mut request = self
            .agent
            .get(url)
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28");
        if let Some(token) = &self.token {
            request = request.header("Authorization", format!("Bearer {token}"));
        }
        // The URL only, never the headers: they may carry the token.
        let started = std::time::Instant::now();
        let answer = request.call();
        let ms = started.elapsed().as_millis() as u64;
        match &answer {
            Ok(r) => tracing::debug!(url, status = r.status().as_u16(), ms, "GitHub answered"),
            Err(e) => tracing::warn!(url, ms, error = %e, "GitHub request failed"),
        }
        let mut response = answer.map_err(|e| match e {
            ureq::Error::StatusCode(404) => Error::NotFound {
                private_hint: self.token.is_none(),
            },
            ureq::Error::StatusCode(code @ (401 | 403 | 429)) => Error::Denied(code),
            ureq::Error::StatusCode(code) => Error::Http(format!("HTTP {code}")),
            // Never echo the request: it may carry the token.
            other => Error::Http(other.to_string()),
        })?;
        response
            .body_mut()
            .with_config()
            .limit(limit)
            .read_to_vec()
            .map_err(|e| Error::Http(e.to_string()))
    }

    /// The release with this tag, or the latest full release.
    pub fn release(&self, tag: Option<&str>) -> Result<Release, Error> {
        let url = match tag {
            Some(tag) if !valid_tag(tag) => {
                return Err(Error::BadArgument(format!("not a valid tag: {tag:?}")));
            }
            Some(tag) => format!("{API}/repos/{}/releases/tags/{tag}", self.repo),
            None => format!("{API}/repos/{}/releases/latest", self.repo),
        };
        let body = self.get(&url, "application/vnd.github+json", 1024 * 1024)?;
        parse_release(&String::from_utf8_lossy(&body))
    }

    /// Download an asset, refusing more than its listed size.
    pub fn download(&self, asset: &Asset) -> Result<Vec<u8>, Error> {
        let url = format!("{API}/repos/{}/releases/assets/{}", self.repo, asset.id);
        let limit = if asset.name == "SHA256SUMS" {
            MAX_SUMS
        } else {
            MAX_APK
        };
        let bytes = self.get(&url, "application/octet-stream", limit.min(asset.size))?;
        if bytes.len() as u64 != asset.size {
            return Err(Error::Http(format!(
                "{}: got {} bytes, GitHub listed {}",
                asset.name,
                bytes.len(),
                asset.size
            )));
        }
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RELEASE: &str = r#"{
        "tag_name": "v0.2.0", "published_at": "2026-12-01T10:00:00Z", "prerelease": false,
        "assets": [
            {"id": 11, "name": "quitlock-0.2.0.apk", "size": 2048000, "url": "x"},
            {"id": 12, "name": "quitlock-linux-x86_64", "size": 5000000},
            {"id": 13, "name": "SHA256SUMS", "size": 300}
        ]
    }"#;

    #[test]
    fn picks_the_app_and_checksums_from_a_release() {
        let release = parse_release(RELEASE).unwrap();
        assert_eq!(release.tag, "v0.2.0");
        assert_eq!(release.apk.id, 11);
        assert_eq!(release.apk.name, "quitlock-0.2.0.apk");
        assert_eq!(release.sums.id, 13);
        assert!(!release.prerelease);
    }

    #[test]
    fn refuses_releases_without_exactly_one_app_or_without_checksums() {
        let none = RELEASE.replace("quitlock-0.2.0.apk", "other.zip");
        assert!(
            parse_release(&none)
                .unwrap_err()
                .to_string()
                .contains("no app")
        );
        let two = RELEASE.replace("quitlock-linux-x86_64", "quitlock-0.2.0-extra.apk");
        assert!(
            parse_release(&two)
                .unwrap_err()
                .to_string()
                .contains("more than one")
        );
        let no_sums = RELEASE.replace("SHA256SUMS", "README");
        assert!(
            parse_release(&no_sums)
                .unwrap_err()
                .to_string()
                .contains("SHA256SUMS")
        );
        let huge = RELEASE.replace("2048000", "999999999");
        assert!(
            parse_release(&huge)
                .unwrap_err()
                .to_string()
                .contains("at most")
        );
        assert!(parse_release("not json").is_err());
        assert!(parse_release(r#"{"tag_name":"v1"}"#).is_err());
    }

    #[test]
    fn reads_sha256sum_output() {
        let a = "ab".repeat(32);
        let b = "CD".repeat(32);
        let sums = format!("{a}  quitlock-0.2.0.apk\n{b} *quitlock-linux-x86_64\n");
        assert_eq!(checksum_for(&sums, "quitlock-0.2.0.apk"), Some([0xab; 32]));
        assert_eq!(
            checksum_for(&sums, "quitlock-linux-x86_64"),
            Some([0xcd; 32])
        );
        assert_eq!(checksum_for(&sums, "quitlock-0.2.0"), None);
        assert_eq!(
            checksum_for("zz  quitlock-0.2.0.apk", "quitlock-0.2.0.apk"),
            None
        );
    }

    /// Talks to GitHub: run with `cargo test -- --ignored`. Downloads a small
    /// asset from a public release through the asset API, which answers with
    /// a redirect to another host, the path `download` takes.
    #[test]
    #[ignore = "needs the network"]
    fn downloads_a_public_release_asset() {
        let client = Client::new("cli/cli", None).unwrap();
        let body = client
            .get(
                &format!("{API}/repos/cli/cli/releases/latest"),
                "application/vnd.github+json",
                1 << 20,
            )
            .unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let asset = value["assets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["name"].as_str().unwrap().ends_with("checksums.txt"))
            .unwrap();
        let asset = Asset {
            id: asset["id"].as_u64().unwrap(),
            // Any name but SHA256SUMS gets the APK size limit, which is plenty.
            name: asset["name"].as_str().unwrap().to_owned(),
            size: asset["size"].as_u64().unwrap(),
        };
        let bytes = client.download(&asset).unwrap();
        assert_eq!(bytes.len() as u64, asset.size);
        assert!(String::from_utf8_lossy(&bytes).contains("linux_amd64"));
    }

    #[test]
    fn rejects_odd_repositories_and_tags() {
        assert!(valid_repo("T342guy/Quitlock"));
        assert!(valid_repo("a-b/c.d_e"));
        for bad in [
            "", "noslash", "a/b/c", "../x", "a/..", "a /b", "a/b?x=1", "a/b#c",
        ] {
            assert!(!valid_repo(bad), "{bad}");
        }
        assert!(valid_tag("v0.2.0"));
        assert!(valid_tag("v1.0.0-rc.1"));
        for bad in ["", "v1/../x", "v1?x", "v 1", "v1#"] {
            assert!(!valid_tag(bad), "{bad}");
        }
        assert!(Client::new("bad repo", None).is_err());
    }
}

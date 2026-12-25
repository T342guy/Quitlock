//! Whether an APK may update the phone, worked out the same way for the CLI
//! and the desktop app (docs/src/guide/everyday.md, "Updating the app").
//!
//! The phone checks everything again when the update arrives and when it
//! installs. This only spares the user a refusal, or on a phone that makes
//! updates wait a delay that ends in one, and says why before anything is
//! signed.

use std::cmp::Ordering;
use std::fmt;

use crate::Error;
use crate::apk::{self, Manifest};
use crate::preflight::{DEV_PACKAGE, RELEASE_PACKAGE};
use crate::release::{self, UpdateFacts};
use crate::session::Hello;

/// A version name as releases number them (docs/src/dev/releasing.md):
/// `1.2.3`, or `1.2.3-rc4` for a release candidate, which comes before
/// `1.2.3`, as its versionCode does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
    /// The release candidate's number, from 1; `None` for the release itself.
    pub rc: Option<u32>,
}

impl Version {
    /// `1.2.3` or `1.2.3-rc4`, with or without a leading `v`. Anything else
    /// is not a release version.
    pub fn parse(text: &str) -> Option<Version> {
        let text = text.strip_prefix('v').unwrap_or(text);
        let (release, rc) = match text.split_once("-rc") {
            Some((release, rc)) => (release, Some(number(rc).filter(|&n| n >= 1)?)),
            None => (text, None),
        };
        let mut parts = release.split('.');
        let mut next = || number(parts.next()?);
        let (major, minor, patch) = (next()?, next()?, next()?);
        parts.next().is_none().then_some(Version {
            major,
            minor,
            patch,
            rc,
        })
    }

    /// This desktop program's own version.
    pub fn this_program() -> Option<Version> {
        Version::parse(env!("CARGO_PKG_VERSION"))
    }

    /// What orders versions: a release candidate's number, else above any.
    fn key(&self) -> (u32, u32, u32, u32) {
        let stage = self.rc.unwrap_or(u32::MAX);
        (self.major, self.minor, self.patch, stage)
    }
}

/// Digits only: `str::parse` would also take a leading `+`.
fn number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        match self.rc {
            Some(rc) => write!(f, "-rc{rc}"),
            None => Ok(()),
        }
    }
}

/// The last release whose phones treat an app update as loosening: on an
/// armed phone it waits out the delay, and in partner mode it needs the
/// partners. Phones on later versions install it at once with the owner's
/// key (docs/src/dev/decisions.md, "App updates apply at once (2026-12-19)").
const LAST_LOOSENING_RELEASE: Version = Version {
    major: 1,
    minor: 0,
    patch: 0,
    rc: Some(1),
};

/// Whether a phone whose app is `phone_version` treats an update as
/// loosening. A version that is not a release number counts as one, the
/// careful answer: the user is told it may wait.
pub fn update_loosens(phone_version: &str) -> bool {
    Version::parse(phone_version).is_none_or(|v| v <= LAST_LOOSENING_RELEASE)
}

/// How the APK's version compares with the app on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Compared {
    Newer,
    /// The same version again: Android allows it, but it changes nothing.
    Same,
    /// One of the two is not a release version number.
    Unknown,
}

/// An update that may be sent, and what to tell the user about it.
#[derive(Debug, Clone)]
pub struct Plan {
    pub facts: UpdateFacts,
    /// The APK's version name, or `?`.
    pub apk_version: String,
    pub phone_version: String,
    pub compared: Compared,
    /// The APK is a later version than this desktop program, whose own
    /// update is then due too.
    pub ahead_of_this_program: bool,
    /// The phone treats the update as loosening ([update_loosens]): an old
    /// release, which makes it wait on an armed phone and asks the partners.
    pub loosens: bool,
}

impl Plan {
    /// "1.0.0 to 1.0.1", for display.
    pub fn versions(&self) -> String {
        format!("{} to {}", self.phone_version, self.apk_version)
    }
}

/// Check [apk] against the phone that said [hello]. An error says, in plain
/// words, why the phone would refuse the update or could not use it.
pub fn plan(apk: &[u8], hello: &Hello) -> Result<Plan, Error> {
    judge(release::update_facts(apk)?, apk::manifest(apk)?, hello)
}

/// [plan], once the APK has been read.
fn judge(facts: UpdateFacts, manifest: Manifest, hello: &Hello) -> Result<Plan, Error> {
    if hello.state == "not_owner" || hello.mode == "none" {
        return Err("this phone has no keys enrolled; there is nothing to sign an update for. Enrol it first.".into());
    }
    let wanted = if hello.build == "release" {
        RELEASE_PACKAGE
    } else {
        DEV_PACKAGE
    };
    if manifest.package != wanted {
        let what = match manifest.package.as_str() {
            RELEASE_PACKAGE => "the release build of QuitLock",
            DEV_PACKAGE => "a dev build of QuitLock",
            _ => "not QuitLock",
        };
        return Err(format!(
            "this APK is {what}, but the phone runs the {} build. Android only updates an app with the same app.",
            hello.build
        )
        .into());
    }
    if hello.build == "release" && facts.release_signed == Some(false) {
        return Err("the phone runs the release build, and this APK is not signed with the release certificate. The phone would refuse it.".into());
    }
    if hello.build == "dev" {
        return Err("the phone runs a dev build, which Android does not let update itself, so the update would fail. To update a dev build, use `adb install -t -r` instead.".into());
    }
    let apk_version = manifest.version_name.unwrap_or_else(|| "?".into());
    let theirs = Version::parse(&apk_version);
    let compared = match (Version::parse(&hello.app_version), theirs) {
        (Some(phone), Some(apk)) if apk < phone => {
            return Err(format!(
                "this APK is version {apk_version}, older than the phone's {}. The phone refuses an older version.",
                hello.app_version
            )
            .into());
        }
        (Some(phone), Some(apk)) if apk == phone => Compared::Same,
        (Some(_), Some(_)) => Compared::Newer,
        _ => Compared::Unknown,
    };
    let ahead_of_this_program = matches!(
        (theirs, Version::this_program()),
        (Some(apk), Some(here)) if apk > here
    );
    tracing::info!(
        apk = %apk_version,
        phone = %hello.app_version,
        ?compared,
        ahead_of_this_program,
        "update planned"
    );
    Ok(Plan {
        facts,
        apk_version,
        phone_version: hello.app_version.clone(),
        compared,
        ahead_of_this_program,
        loosens: update_loosens(&hello.app_version),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text} should parse"))
    }

    #[test]
    fn versions_parse_and_order_like_releases() {
        assert_eq!(
            Version::parse("v10.0.1"),
            Some(Version {
                major: 10,
                minor: 0,
                patch: 1,
                rc: None
            })
        );
        assert_eq!(v("1.0.0-rc2").rc, Some(2));
        for bad in [
            "",
            "1.2",
            "1.2.3.4",
            "1.2.x",
            "1.2.3-beta",
            " 1.2.3",
            "1.+2.3",
            "1.2.3-rc",
            "1.2.3-rc0",
            "1.2.3-rc+1",
            "1.2-rc1",
            "1.2.3-rc1-rc2",
        ] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(v("1.10.0") > v("1.9.9"));
        // A release candidate comes before its release, as its versionCode does.
        let ordered = [
            "0.9.9",
            "1.0.0-rc1",
            "1.0.0-rc2",
            "1.0.0-rc10",
            "1.0.0",
            "1.0.1-rc1",
        ];
        for pair in ordered.windows(2) {
            assert!(v(pair[0]) < v(pair[1]), "{} < {}", pair[0], pair[1]);
        }
        for text in ["1.0.0", "1.0.0-rc1"] {
            assert_eq!(v(text).to_string(), text);
        }
        assert!(Version::this_program().is_some());
    }

    #[test]
    fn a_release_candidate_updates_to_its_release_and_never_back() {
        let release = judge(
            facts(Some(true)),
            release_apk("1.0.0"),
            &hello("release", "1.0.0-rc1"),
        )
        .unwrap();
        assert_eq!(release.compared, Compared::Newer);
        let back = refusal(judge(
            facts(Some(true)),
            release_apk("1.0.0-rc2"),
            &hello("release", "1.0.0"),
        ));
        assert!(back.contains("older"), "{back}");
    }

    #[test]
    fn only_phones_up_to_1_0_0_rc1_make_an_update_wait() {
        for old in ["0.9.0", "1.0.0-rc1", "0.0.0", "not a version"] {
            assert!(update_loosens(old), "{old}");
        }
        for new in ["1.0.0-rc2", "1.0.0", "1.1.0"] {
            assert!(!update_loosens(new), "{new}");
        }
        let plan = |phone: &str| {
            judge(
                facts(Some(true)),
                release_apk("1.0.1"),
                &hello("release", phone),
            )
            .unwrap()
        };
        assert!(plan("1.0.0-rc1").loosens);
        assert!(!plan("1.0.0-rc2").loosens);
    }

    fn hello(build: &str, version: &str) -> Hello {
        Hello {
            app_version: version.into(),
            build: build.into(),
            device_id: "00".repeat(16),
            state: "armed".into(),
            mode: "solo".into(),
            last_seq: 1,
            pairing: false,
            partner_ready: false,
            apps: false,
        }
    }

    fn facts(release_signed: Option<bool>) -> UpdateFacts {
        UpdateFacts {
            sha256: [1; 32],
            signer: [2; 32],
            release_signed,
        }
    }

    fn release_apk(version: &str) -> Manifest {
        Manifest {
            package: RELEASE_PACKAGE.into(),
            version_code: Some(1),
            version_name: Some(version.into()),
        }
    }

    fn refusal(result: Result<Plan, Error>) -> String {
        result.expect_err("should be refused").to_string()
    }

    #[test]
    fn a_newer_release_is_planned_and_the_same_one_is_flagged() {
        let plan = judge(
            facts(Some(true)),
            release_apk("1.0.1"),
            &hello("release", "1.0.0"),
        )
        .unwrap();
        assert_eq!(plan.compared, Compared::Newer);
        assert_eq!(plan.versions(), "1.0.0 to 1.0.1");
        let same = judge(
            facts(Some(true)),
            release_apk("1.0.0"),
            &hello("release", "1.0.0"),
        )
        .unwrap();
        assert_eq!(same.compared, Compared::Same);
        // A program built without the release certificate cannot tell; the phone can.
        let unknown = judge(
            facts(None),
            release_apk("1.0.1"),
            &hello("release", "1.0.0"),
        )
        .unwrap();
        assert_eq!(unknown.compared, Compared::Newer);
        let odd = judge(
            facts(Some(true)),
            release_apk("1.1"),
            &hello("release", "1.0.0"),
        )
        .unwrap();
        assert_eq!(odd.compared, Compared::Unknown);
    }

    #[test]
    fn what_the_phone_would_refuse_is_refused_first() {
        let older = refusal(judge(
            facts(Some(true)),
            release_apk("0.9.0"),
            &hello("release", "1.0.0"),
        ));
        assert!(older.contains("older"), "{older}");
        let unsigned = refusal(judge(
            facts(Some(false)),
            release_apk("1.0.1"),
            &hello("release", "1.0.0"),
        ));
        assert!(unsigned.contains("release certificate"), "{unsigned}");
        let dev_apk = Manifest {
            package: DEV_PACKAGE.into(),
            ..release_apk("1.0.1")
        };
        let other = refusal(judge(
            facts(None),
            dev_apk.clone(),
            &hello("release", "1.0.0"),
        ));
        assert!(other.contains("a dev build"), "{other}");
        let dev_phone = refusal(judge(facts(None), dev_apk, &hello("dev", "0.0.0")));
        assert!(dev_phone.contains("adb install -t -r"), "{dev_phone}");
        let mut empty = hello("release", "1.0.0");
        empty.mode = "none".into();
        assert!(refusal(judge(facts(Some(true)), release_apk("1.0.1"), &empty)).contains("Enrol"));
    }

    #[test]
    fn a_real_apk_is_read_and_planned() {
        // tests/fixtures/README.md: a release manifest, version 1.2.3, signed.
        let apk = std::fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/signed-release-1.2.3.apk.bin"
        ))
        .unwrap();
        assert_eq!(
            hex::encode(release::update_facts(&apk).unwrap().signer),
            "f516ba6ee2de7892829262a2cf6b24eea638de50acad379fa582191ad37f0246"
        );
        // The release workflow runs the tests with the release certificate's
        // hash compiled in; this APK is signed with a test key, so such a
        // build refuses it, as a release program must.
        if apk::release_cert_sha256().is_some() {
            let refused = refusal(plan(&apk, &hello("release", "1.2.2")));
            assert!(refused.contains("release certificate"), "{refused}");
            return;
        }
        let planned = plan(&apk, &hello("release", "1.2.2")).unwrap();
        assert_eq!(
            (planned.apk_version.as_str(), planned.compared),
            ("1.2.3", Compared::Newer)
        );
        assert!(refusal(plan(&apk, &hello("release", "1.3.0"))).contains("older"));
    }

    #[test]
    fn an_update_ahead_of_this_program_is_noticed() {
        let far = judge(
            facts(Some(true)),
            release_apk("999.0.0"),
            &hello("release", "0.0.1"),
        )
        .unwrap();
        assert!(far.ahead_of_this_program);
        let here = Version::this_program().unwrap().to_string();
        let same = judge(
            facts(Some(true)),
            release_apk(&here),
            &hello("release", "0.0.0"),
        )
        .unwrap();
        assert!(!same.ahead_of_this_program);
    }
}

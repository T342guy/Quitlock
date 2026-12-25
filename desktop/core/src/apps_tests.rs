use super::*;
use crate::fake_phone;
use crate::session::FrameType;
use crate::status::SuspendedApp;

const DEVICE: &str = "00112233445566778899aabbccddeeff";

/// The same text as android/core's `AppsReplyTest`.
const APPS: &str = r#"{"apps":[{"blockable":false,"browser":false,"package":"com.example.notes","source":"Unknown source"},{"blockable":true,"browser":true,"needs":["browser_allowlist"],"package":"org.mozilla.firefox","source":"Play Store","title":"Firefox","why":"browser"}]}"#;

fn hello_with_apps() -> String {
    fake_phone::hello(DEVICE).replacen(r#""build""#, r#""apps":true,"build""#, 1)
}

/// What [`fetch`] makes of `answer`, and what the phone was sent.
fn fetched(answer: &str) -> (Result<Vec<InstalledApp>, Error>, usize) {
    let (mut link, phone) = fake_phone::connect(&[
        (FrameType::Hello, hello_with_apps()),
        (FrameType::Response, answer.into()),
    ]);
    let apps = fetch(&mut link.session);
    drop(link);
    (apps, phone.join().unwrap().len())
}

fn config() -> Config {
    Config::default_config()
}

fn app(package: &str) -> InstalledApp {
    InstalledApp::by_id(package)
}

#[test]
fn the_phones_answer_is_read() {
    let (apps, _) = fetched(APPS);
    let apps = apps.unwrap();
    // By name: "com.example.notes" has none of its own.
    let names: Vec<_> = apps.iter().map(InstalledApp::name).collect();
    assert_eq!(names, ["com.example.notes", "Firefox"]);
    assert!(!apps[0].blockable && apps[0].why.is_none());
    let firefox = &apps[1];
    assert_eq!(firefox.source, "Play Store");
    assert_eq!(firefox.why.as_deref(), Some("browser"));
    assert!(firefox.needs_browser_allowlist && !firefox.needs_allowlist);
    assert!(firefox.offered(true) && !firefox.offered(false));
}

#[test]
fn an_odd_answer_does_no_harm() {
    let (apps, _) = fetched(
        &r#"{"apps":[7,{"title":"No package"},{"package":"not a package"},{"package":"com.a.b"},{"package":"com.a.b","title":"Twice"},{"package":"com.a.c","title":"RLOevilC1[2J  name"}]}"#
            .replace("RLO", "\u{202e}")
            .replace("C1", "\u{85}"),
    );
    let apps = apps.unwrap();
    assert_eq!(apps.len(), 2, "{apps:?}");
    let name = |package: &str| apps.iter().find(|a| a.package == package).unwrap().name();
    assert_eq!(name("com.a.c"), "evil [2J name");
    assert!(!apps[0].blockable, "not said, so not offered");
    assert!(fetched(r#"{"apps":"none"}"#).0.is_err());
}

#[test]
fn a_phone_that_does_not_say_it_can_is_never_asked() {
    // As every release up to 1.0.0-rc4: it would end the connection.
    let (mut link, phone) = fake_phone::connect(&[(FrameType::Hello, fake_phone::hello(DEVICE))]);
    assert!(fetch(&mut link.session).is_err());
    let none = icons(&mut link.session, &["com.a.b".into()]).unwrap();
    assert!(none.is_empty());
    drop(link);
    assert!(phone.join().unwrap().is_empty(), "nothing was sent");
}

#[test]
fn icons_are_asked_for_a_few_at_a_time() {
    let big = "00".repeat(MAX_ICON_BYTES + 1);
    let answer = format!(
        r#"{{"icons":[{{"package":"com.a0.b","png":"0102"}},{{"package":"com.a1.b","png":"zz"}},{{"package":"com.a2.b","png":"{big}"}},{{"package":"com.not.asked","png":"01"}}]}}"#
    );
    let (mut link, phone) = fake_phone::connect(&[
        (FrameType::Hello, hello_with_apps()),
        (FrameType::Response, answer),
    ]);
    let names: Vec<String> = (0..20).map(|i| format!("com.a{i}.b")).collect();
    let got = icons(&mut link.session, &names).unwrap();
    assert_eq!(
        got.into_iter().collect::<Vec<_>>(),
        [("com.a0.b".into(), vec![1, 2])]
    );
    drop(link);
    let sent = phone.join().unwrap();
    let asked = Value::parse(&sent[0].1).unwrap();
    assert_eq!(session::strings(&asked, "packages"), names[..MAX_ICONS]);
}

#[test]
fn choices_edit_the_lists_as_on_the_phone() {
    let current = config();
    let mut draft = current.clone();
    block(&mut draft, "com.reddit.frontpage");
    assert!(blocks(&draft, &current, "com.reddit.frontpage"));
    assert!(config::is_tightening(&current, &draft));

    let firefox = app("org.mozilla.firefox");
    allow(&mut draft, &firefox);
    assert!(allows(&draft, &current, &firefox.package));
    assert!(draft.browser_allowlist.contains(&firefox.package));
    assert!(!draft.app_allowlist.contains(&firefox.package));
    assert!(!config::is_tightening(&current, &draft));

    // Blocking wins over a list that allows it.
    block(&mut draft, &firefox.package);
    assert!(!allows(&draft, &current, &firefox.package));

    undo(&mut draft, &current, &firefox.package);
    undo(&mut draft, &current, "com.reddit.frontpage");
    assert_eq!(draft, current);
}

#[test]
fn a_blocked_app_is_allowed_by_taking_it_off_the_blocklist() {
    let mut current = config();
    block(&mut current, "com.reddit.frontpage");
    let known = known(&PhoneStatus::default(), &current);
    let reddit = known.iter().find(|a| a.name() == "Reddit").unwrap();
    assert!(reddit.offered(true));
    let mut draft = current.clone();
    allow(&mut draft, reddit);
    assert!(allows(&draft, &current, &reddit.package));
    assert_eq!(draft, config(), "it is on no other list");
}

#[test]
fn an_older_phone_offers_what_is_known_of_it() {
    let suspended = |package: &str, reason: &str| SuspendedApp {
        package: package.into(),
        reason: reason.into(),
        label: None,
    };
    let status = PhoneStatus {
        suspended: vec![
            suspended("org.mozilla.firefox", "browser"),
            suspended("org.example.notes", "untrusted_source"),
        ],
        ..PhoneStatus::default()
    };
    let apps = known(&status, &config());
    let find = |package: &str| apps.iter().find(|a| a.package == package).unwrap();
    let firefox = find("org.mozilla.firefox");
    assert_eq!(
        (firefox.name(), firefox.needs_browser_allowlist),
        ("Firefox", true)
    );
    assert!(find("org.example.notes").needs_allowlist);
    assert!(find("com.reddit.frontpage").offered(false));
    assert!(!app("com.android.settings").blockable, "the phone needs it");
}

#[test]
fn what_others_changed_meanwhile_is_kept() {
    let mut from = config();
    allow(&mut from, &app("com.was.here"));
    let mut to = from.clone();
    block(&mut to, "com.now.blocked");
    undo(&mut to, &config(), "com.was.here");
    // While choosing, the phone's own settings came to block another app.
    let mut onto = from.clone();
    block(&mut onto, "com.meanwhile.blocked");
    onto.safe_sites = !onto.safe_sites;
    let safe_sites = onto.safe_sites;
    carry(&from, &to, &mut onto);
    assert!(onto.app_blocklist.contains("com.now.blocked"));
    assert!(onto.app_blocklist.contains("com.meanwhile.blocked"));
    assert!(!onto.app_allowlist.contains("com.was.here"));
    assert_eq!(onto.safe_sites, safe_sites);
}

#[test]
fn two_apps_of_one_name_show_their_package_ids() {
    let mut notes = app("com.example.notes");
    assert_eq!(
        line(&notes, false),
        "",
        "its name is its package ID already"
    );
    notes.title = Some("Notes".into());
    assert_eq!(line(&notes, false), "com.example.notes");
    notes.source = "Play Store".into();
    assert_eq!(line(&notes, false), "Play Store");
    notes.why = Some("untrusted_source".into());
    assert_eq!(
        line(&notes, true),
        "Play Store · not from a trusted store · com.example.notes"
    );
}

#[test]
fn titles_are_safe_to_show() {
    assert_eq!(clean_title("  Notes\n2 "), Some("Notes 2".into()));
    assert_eq!(clean_title("\u{202e}\u{200b}\t"), None);
    let long = clean_title(&"é".repeat(200)).unwrap();
    assert_eq!(long.chars().count(), MAX_TITLE);
    assert!(long.ends_with('…'));
}

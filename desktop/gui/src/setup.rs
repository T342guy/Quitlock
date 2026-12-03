//! The Set up page: the same five steps as `quitlock setup`. A key, the
//! phone ready, the app, the settings, then QuitLock installed, made device
//! owner and given the key and settings, read back to check.

use std::path::PathBuf;

use eframe::egui::{self, RichText, ScrollArea, TextEdit};
use quitlock_core::config::{self, Config};
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::{self, Reach, Transport};
use quitlock_core::phone::{self, Enrolled};
use quitlock_core::preflight::{self, Finding};
use quitlock_core::provision::{self, Preflight};
use quitlock_core::release::{self, Build};
use quitlock_core::{github, phrase};
use zeroize::Zeroizing;

use crate::app::{Intent, Opening, Page as Nav, Shared};
use crate::settings::Editor;
use crate::task::{Progress, Reporter, Task};
use crate::theme;

/// A key made or restored, and a new key's recovery phrase.
type MadeKey = Result<(Signer, Option<Zeroizing<String>>), String>;

/// Step 5 running: its progress lines and its outcome.
type Running = (Progress<Line>, Task<Result<String, String>>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd)]
enum Step {
    Key,
    Phone,
    App,
    Settings,
    Go,
}

const STEPS: [(Step, &str); 5] = [
    (Step::Key, "Your key"),
    (Step::Phone, "The phone"),
    (Step::App, "The app"),
    (Step::Settings, "Settings"),
    (Step::Go, "Set up"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum KeyMode {
    Existing,
    New,
    Restore,
}

/// What can be done here about a finding.
#[derive(Clone)]
enum Fix {
    RemoveUser { id: u32, name: String },
    OpenAccounts,
}

/// The phone as the preflight found it.
struct PhoneView {
    android: String,
    maker: String,
    installed: Vec<String>,
    /// What, the advice, whether it blocks, and what can be done here.
    findings: Vec<(String, &'static str, bool, Option<Fix>)>,
    notes: Vec<&'static str>,
    /// QuitLock is already the device owner.
    owner: Option<String>,
}

impl PhoneView {
    fn blockers(&self) -> usize {
        self.findings.iter().filter(|f| f.2).count()
    }
}

fn look_at_phone() -> Result<PhoneView, String> {
    let adb = provision::find_phone(None).map_err(|e| e.to_string())?;
    let pre = Preflight::read(&adb).map_err(|e| e.to_string())?;
    let findings = pre
        .findings
        .iter()
        .flat_map(|f| {
            let (what, advice) = provision::describe(f);
            let fixes: Vec<Option<Fix>> = match f {
                Finding::ExtraUsers(users) => users
                    .iter()
                    .map(|u| {
                        Some(Fix::RemoveUser {
                            id: u.id,
                            name: u.name.clone(),
                        })
                    })
                    .collect(),
                Finding::Accounts(_) => vec![Some(Fix::OpenAccounts)],
                _ => vec![None],
            };
            let first = fixes.first().cloned().flatten();
            let mut rows = vec![(what, advice, f.blocks(), first)];
            for fix in fixes.into_iter().skip(1) {
                rows.push((String::new(), "", false, fix));
            }
            rows
        })
        .collect();
    Ok(PhoneView {
        android: pre.android(),
        maker: pre.facts.manufacturer.clone(),
        installed: pre.facts.installed.clone(),
        notes: preflight::manufacturer_notes(&pre.facts.manufacturer),
        owner: pre.quitlock_owner().map(str::to_string),
        findings,
    })
}

fn do_fix(fix: Fix) -> Result<String, String> {
    let adb = provision::find_phone(None).map_err(|e| e.to_string())?;
    match fix {
        Fix::RemoveUser { id, .. } => provision::remove_user(&adb, id)
            .map(|()| format!("Removed user {id}."))
            .map_err(|e| e.to_string()),
        Fix::OpenAccounts => {
            provision::open_accounts(&adb);
            Ok("The accounts screen is open on the phone: remove every account listed there, then look again.".into())
        }
    }
}

/// A line of the final step's progress.
enum Line {
    Doing(String),
    Done(String),
    Warn(String),
}

/// Where the APK comes from.
#[derive(Clone, PartialEq, Eq)]
enum ApkFrom {
    GitHub,
    File(Option<PathBuf>),
}

pub struct Page {
    store: KeyStore,
    step: Step,
    keys_changed: bool,
    // Step 1
    mode: KeyMode,
    existing: usize,
    name: String,
    secret: Zeroizing<String>,
    again: Zeroizing<String>,
    words: Zeroizing<String>,
    key_task: Option<Task<MadeKey>>,
    key_error: Option<String>,
    /// A new key's recovery phrase, until its copy is checked.
    phrase: Option<Zeroizing<String>>,
    check_positions: Vec<usize>,
    check_answers: [String; 3],
    check_wrong: bool,
    /// The key chosen; unlocked when made here.
    key: Option<Entry>,
    signer: Option<Signer>,
    // Step 2
    holding: bool,
    look: Option<Task<Result<PhoneView, String>>>,
    phone: Option<Result<PhoneView, String>>,
    fixing: Option<Task<Result<String, String>>>,
    fix_note: Option<Result<String, String>>,
    confirm_remove: Option<Fix>,
    // Step 3
    apk: ApkFrom,
    // Step 4
    editor: Editor,
    // Step 5
    run: Option<Running>,
    lines: Vec<Line>,
    outcome: Option<Result<String, String>>,
}

impl Page {
    pub fn new(store: &KeyStore) -> Page {
        let has_keys = store.list().map(|k| !k.is_empty()).unwrap_or(false);
        Page {
            store: KeyStore::at(store.dir()),
            step: Step::Key,
            keys_changed: false,
            mode: if has_keys {
                KeyMode::Existing
            } else {
                KeyMode::New
            },
            existing: 0,
            name: "my-key".into(),
            secret: Zeroizing::new(String::new()),
            again: Zeroizing::new(String::new()),
            words: Zeroizing::new(String::new()),
            key_task: None,
            key_error: None,
            phrase: None,
            check_positions: Vec::new(),
            check_answers: Default::default(),
            check_wrong: false,
            key: None,
            signer: None,
            holding: false,
            look: None,
            phone: None,
            fixing: None,
            fix_note: None,
            confirm_remove: None,
            apk: ApkFrom::GitHub,
            editor: Editor::new(Config::default_config()),
            run: None,
            lines: Vec::new(),
            outcome: None,
        }
    }

    /// A key was made or restored here: the window should list it.
    pub fn take_keys_changed(&mut self) -> bool {
        std::mem::take(&mut self.keys_changed)
    }

    pub fn apk_chosen(&mut self, path: PathBuf) {
        self.apk = ApkFrom::File(Some(path));
    }

    /// The key was unlocked in the window's dialog: go.
    pub fn unlocked(&mut self, ctx: &egui::Context, signer: Signer) {
        self.signer = Some(signer);
        self.start(ctx);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        self.poll();
        ui.heading("Set up a phone");
        ui.add_space(4.0);
        self.stepper(ui);
        ui.add_space(10.0);
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(820.0);
            match self.step {
                Step::Key => self.key_step(ui, shared),
                Step::Phone => self.phone_step(ui, &mut intents),
                Step::App => self.app_step(ui, &mut intents),
                Step::Settings => {
                    theme::muted(ui, "These go to the phone with your key. The recommended ones are filled in; change what you like. You can change them later from Settings, and loosening then waits out the delay.");
                    ui.add_space(6.0);
                    self.editor.ui(ui);
                    ui.add_space(10.0);
                    let host = self.editor.draft.dns_host.clone();
                    self.nav(ui, config::host_is_valid(&host), &mut intents);
                    // Arming is where the phone first tries the host: find out now.
                    if self.step == Step::Go
                        && self.editor.dns.answer(&host).is_none()
                        && !self.editor.dns.running()
                    {
                        self.editor.dns.start(ui.ctx(), &host);
                    }
                }
                Step::Go => self.go_step(ui, &mut intents),
            }
        });
        intents
    }

    fn poll(&mut self) {
        if let Some(task) = &self.key_task {
            if let Some(result) = task.poll() {
                self.key_task = None;
                match result {
                    Ok((signer, phrase)) => {
                        self.keys_changed = true;
                        self.key = Some(signer.entry.clone());
                        self.signer = Some(signer);
                        if let Some(words) = phrase {
                            let count = words.split(' ').count();
                            self.check_positions = keys::check_positions(count).unwrap_or_default();
                            self.phrase = Some(words);
                        }
                    }
                    Err(e) => self.key_error = Some(e),
                }
            }
        }
        if let Some(task) = &self.look {
            if let Some(result) = task.poll() {
                self.look = None;
                self.phone = Some(result);
            }
        }
        if let Some(task) = &self.fixing {
            if let Some(result) = task.poll() {
                self.fixing = None;
                self.fix_note = Some(result);
            }
        }
        if let Some((progress, task)) = &self.run {
            self.lines.extend(progress.drain());
            if let Some(result) = task.poll() {
                self.lines.extend(progress.drain());
                self.outcome = Some(result);
                self.run = None;
                // The key is no longer needed in memory.
                self.signer = None;
            }
        }
    }

    fn stepper(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.horizontal_wrapped(|ui| {
            for (i, (step, name)) in STEPS.iter().enumerate() {
                let current = *step == self.step;
                let done = *step < self.step;
                let (fg, bg) = if current {
                    (p.on_accent, p.accent)
                } else if done {
                    (p.armed, p.armed_soft)
                } else {
                    (p.muted, p.outline)
                };
                let mark = if done {
                    "✔".to_string()
                } else {
                    (i + 1).to_string()
                };
                theme::pill(ui, &format!("{mark}  {name}"), fg, bg);
                if i + 1 < STEPS.len() {
                    ui.label(RichText::new("›").color(p.muted));
                }
            }
        });
    }

    fn nav(&mut self, ui: &mut egui::Ui, ready: bool, _intents: &mut [Intent]) {
        ui.horizontal(|ui| {
            if self.step != Step::Key && theme::secondary(ui, "Back", self.run.is_none()) {
                self.step = match self.step {
                    Step::Phone => Step::Key,
                    Step::App => Step::Phone,
                    Step::Settings => Step::App,
                    _ => Step::Settings,
                };
            }
            if self.step != Step::Go && theme::primary(ui, "Next", ready) {
                self.step = match self.step {
                    Step::Key => Step::Phone,
                    Step::Phone => Step::App,
                    Step::App => Step::Settings,
                    _ => Step::Go,
                };
            }
        });
    }

    fn key_step(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let p = theme::palette(ui.ctx());
        if let Some(words) = &self.phrase {
            self.phrase_card(ui, &words.clone());
            return;
        }
        theme::card(ui, |ui| {
            theme::title(ui, "Your key");
            ui.label("Your key signs every change to the phone. It stays on this computer, locked by a PIN or password; its recovery phrase rebuilds it anywhere.");
            ui.add_space(6.0);
            let has = !shared.keys.is_empty();
            ui.add_enabled_ui(self.key_task.is_none(), |ui| {
                if has {
                    ui.radio_value(
                        &mut self.mode,
                        KeyMode::Existing,
                        "Use a key on this computer",
                    );
                }
                ui.radio_value(&mut self.mode, KeyMode::New, "Make a new key");
                ui.radio_value(
                    &mut self.mode,
                    KeyMode::Restore,
                    "Restore a key from its recovery phrase",
                );
            });
            ui.add_space(8.0);
            match self.mode {
                KeyMode::Existing => {
                    if self.existing >= shared.keys.len() {
                        self.existing = 0;
                    }
                    for (i, entry) in shared.keys.iter().enumerate() {
                        ui.radio_value(&mut self.existing, i, keys::label(entry));
                    }
                }
                KeyMode::New | KeyMode::Restore => {
                    ui.horizontal(|ui| {
                        ui.label("Name");
                        ui.add(TextEdit::singleline(&mut self.name).desired_width(200.0));
                    });
                    if self.mode == KeyMode::Restore {
                        ui.label("Recovery phrase (24 words)");
                        ui.add(
                            TextEdit::multiline(&mut *self.words)
                                .password(true)
                                .desired_rows(2)
                                .desired_width(f32::INFINITY),
                        );
                    }
                    ui.label("PIN or password for it on this computer");
                    theme::muted(ui, "A password of at least 10 characters is best; a PIN needs at least 8 digits.");
                    ui.add(
                        TextEdit::singleline(&mut *self.secret)
                            .password(true)
                            .hint_text("PIN or password")
                            .desired_width(280.0),
                    );
                    ui.add(
                        TextEdit::singleline(&mut *self.again)
                            .password(true)
                            .hint_text("Again")
                            .desired_width(280.0),
                    );
                    match phrase::check_new(&self.secret) {
                        _ if self.secret.is_empty() => {}
                        Err(why) => {
                            ui.label(RichText::new(why).color(p.danger));
                        }
                        Ok(phrase::Unlock::Pin) => {
                            ui.label(
                                RichText::new(phrase::PIN_WARNING.replace("\n  ", " "))
                                    .color(p.unarmed),
                            );
                        }
                        Ok(phrase::Unlock::Password) => {}
                    }
                    if !self.again.is_empty() && *self.again != *self.secret {
                        ui.label(RichText::new("The two differ.").color(p.danger));
                    }
                }
            }
            if let Some(error) = &self.key_error {
                ui.label(RichText::new(error).color(p.danger));
            }
            if self.key_task.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    theme::muted(ui, "Locking the key under your PIN or password…");
                });
            }
        });
        ui.add_space(10.0);
        let ready = match self.mode {
            KeyMode::Existing => !shared.keys.is_empty(),
            _ => {
                phrase::check_new(&self.secret).is_ok()
                    && *self.secret == *self.again
                    && !self.name.trim().is_empty()
                    && (self.mode == KeyMode::New || !self.words.trim().is_empty())
            }
        } && self.key_task.is_none();
        ui.horizontal(|ui| {
            if theme::primary(ui, "Next", ready) {
                self.key_error = None;
                match self.mode {
                    KeyMode::Existing => {
                        let entry = shared.keys[self.existing].clone();
                        if self.key.as_ref() != Some(&entry) {
                            self.signer = None;
                        }
                        self.key = Some(entry);
                        self.step = Step::Phone;
                    }
                    KeyMode::New | KeyMode::Restore => self.make_key(ui.ctx()),
                }
            }
        });
    }

    fn make_key(&mut self, ctx: &egui::Context) {
        let store = KeyStore::at(self.store.dir());
        let name = self.name.trim().to_string();
        let secret = std::mem::replace(&mut self.secret, Zeroizing::new(String::new()));
        self.again = Zeroizing::new(String::new());
        let words = std::mem::replace(&mut self.words, Zeroizing::new(String::new()));
        let restore = self.mode == KeyMode::Restore;
        self.key_task = Some(Task::spawn(ctx, move || {
            (|| -> Result<(Signer, Option<Zeroizing<String>>), quitlock_core::Error> {
                if restore {
                    let key = keys::from_phrase(&words)?;
                    let entry = keys::restore(&store, &name, &key, secret.as_bytes())?;
                    Ok((Signer { entry, key }, None))
                } else {
                    let (entry, key) = keys::create(&store, &name, secret.as_bytes())?;
                    let words = phrase::of(&key);
                    Ok((Signer { entry, key }, Some(words)))
                }
            })()
            .map_err(|e| e.to_string())
        }));
    }

    fn phrase_card(&mut self, ui: &mut egui::Ui, words: &str) {
        let p = theme::palette(ui.ctx());
        let list: Vec<&str> = words.split(' ').collect();
        theme::card(ui, |ui| {
            theme::title(ui, "Write down your recovery phrase");
            ui.label("These words are the key itself. With them, the key can be rebuilt on any computer, even if this one or its PIN or password is lost. Anyone who has them can sign as you: write them on paper or keep them in a password manager, never in a photo or a chat.");
            ui.add_space(8.0);
            egui::Grid::new("phrase")
                .num_columns(6)
                .spacing([18.0, 8.0])
                .show(ui, |ui| {
                    for (i, word) in list.iter().enumerate() {
                        ui.label(
                            RichText::new(format!("{:>2}  {word}", i + 1))
                                .monospace()
                                .strong(),
                        );
                        if i % 6 == 5 {
                            ui.end_row();
                        }
                    }
                });
            ui.add_space(10.0);
            ui.label(
                RichText::new("Check your copy: type these words from what you wrote down.")
                    .strong(),
            );
            for (n, position) in self.check_positions.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [70.0, 20.0],
                        egui::Label::new(format!("Word {}", position + 1)),
                    );
                    ui.add(TextEdit::singleline(&mut self.check_answers[n]).desired_width(160.0));
                });
            }
            if self.check_wrong {
                ui.label(
                    RichText::new("That does not match. Check your copy against the words above.")
                        .color(p.danger),
                );
            }
        });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, "My copy is right", true) {
                let right = self
                    .check_positions
                    .iter()
                    .enumerate()
                    .all(|(n, pos)| keys::word_matches(&list, *pos, &self.check_answers[n]));
                if right {
                    self.phrase = None;
                    self.check_answers = Default::default();
                    self.step = Step::Phone;
                } else {
                    self.check_wrong = true;
                }
            }
        });
    }

    fn phone_step(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "Get the phone ready");
            ui.label("1.  On the phone, open Settings > About phone and tap Build number seven times to turn on developer options.");
            ui.label("2.  In Settings > Developer options, turn on USB debugging.");
            ui.label("3.  Plug the phone into this computer and unlock it. When it asks \"Allow USB debugging?\", tick Always allow and tap Allow.");
            ui.add_space(8.0);
            let busy = self.look.is_some() || self.fixing.is_some();
            ui.horizontal(|ui| {
                if theme::primary(
                    ui,
                    if self.phone.is_some() {
                        "Look again"
                    } else {
                        "Look for the phone"
                    },
                    !busy,
                ) {
                    if !self.holding {
                        self.holding = true;
                        intents.push(Intent::Hold(true));
                    }
                    self.fix_note = None;
                    self.look = Some(Task::spawn(ui.ctx(), look_at_phone));
                }
                if busy {
                    ui.spinner();
                }
            });
        });
        ui.add_space(10.0);
        let mut ready = false;
        match &self.phone {
            None => {}
            Some(Err(why)) => {
                theme::notice(ui, p.unarmed, p.unarmed_soft, |ui| {
                    ui.label(
                        RichText::new("The phone is not ready yet")
                            .color(p.unarmed)
                            .strong(),
                    );
                    ui.add(egui::Label::new(why.as_str()).wrap());
                });
            }
            Some(Ok(phone)) => {
                let blockers = phone.blockers();
                ready = blockers == 0;
                let mut fix = None;
                theme::card(ui, |ui| {
                    theme::title(ui, "The phone");
                    theme::field(ui, "Android", &phone.android);
                    theme::field(
                        ui,
                        "Maker",
                        if phone.maker.is_empty() {
                            "(not reported)"
                        } else {
                            &phone.maker
                        },
                    );
                    theme::field(
                        ui,
                        "QuitLock",
                        if phone.installed.is_empty() {
                            "not installed".to_string()
                        } else {
                            phone.installed.join(", ")
                        },
                    );
                    ui.add_space(6.0);
                    if phone.findings.is_empty() {
                        ui.label(RichText::new("✔ Nothing stops setup.").color(p.armed));
                    }
                    for (what, advice, blocks, action) in &phone.findings {
                        if !what.is_empty() {
                            let (mark, color) = if what.contains("already the device owner")
                                && phone.owner.is_some()
                            {
                                ("✔", p.armed)
                            } else if *blocks {
                                ("✖", p.danger)
                            } else {
                                ("!", p.unarmed)
                            };
                            ui.label(RichText::new(format!("{mark}  {what}")).color(color));
                            if !advice.is_empty() {
                                theme::muted(ui, *advice);
                            }
                        }
                        match action {
                            Some(Fix::RemoveUser { id, name }) => {
                                if theme::secondary(
                                    ui,
                                    &format!("Remove user {id} \"{name}\"…"),
                                    self.fixing.is_none(),
                                ) {
                                    fix = Some(Fix::RemoveUser {
                                        id: *id,
                                        name: name.clone(),
                                    });
                                }
                            }
                            Some(Fix::OpenAccounts) => {
                                theme::muted(ui, provision::ACCOUNTS_ADVICE);
                                if theme::secondary(
                                    ui,
                                    "Open the accounts screen on the phone",
                                    self.fixing.is_none(),
                                ) {
                                    self.fixing =
                                        Some(Task::spawn(ui.ctx(), || do_fix(Fix::OpenAccounts)));
                                }
                            }
                            None => {}
                        }
                    }
                    if !phone.notes.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Good to know").strong());
                        for note in &phone.notes {
                            theme::muted(ui, format!("•  {note}"));
                        }
                    }
                });
                if let Some(fix) = fix {
                    self.confirm_remove = Some(fix);
                }
            }
        }
        if let Some(note) = &self.fix_note {
            let (text, color) = match note {
                Ok(t) => (t.clone(), p.armed),
                Err(e) => (e.clone(), p.danger),
            };
            ui.label(RichText::new(text).color(color));
        }
        if let Some(Fix::RemoveUser { id, name }) = self.confirm_remove.clone() {
            match crate::dialogs::confirm(
                ui.ctx(),
                "remove-user",
                &format!("Remove user {id} \"{name}\"?"),
                "Everything in it is deleted from the phone: its apps, files and accounts. This cannot be undone.",
                "Remove it",
            ) {
                Some(true) => {
                    self.confirm_remove = None;
                    self.fixing = Some(Task::spawn(ui.ctx(), move || do_fix(Fix::RemoveUser { id, name })));
                }
                Some(false) => self.confirm_remove = None,
                None => {}
            }
        }
        ui.add_space(10.0);
        self.nav(ui, ready, intents);
        if self.holding {
            ui.add_space(6.0);
            if ui
                .link("Stop setting up and give the phone back to the Phone page")
                .clicked()
            {
                self.holding = false;
                intents.push(Intent::Hold(false));
            }
        }
    }

    fn app_step(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        let owner = self
            .phone
            .as_ref()
            .and_then(|p| p.as_ref().ok())
            .and_then(|p| p.owner.clone());
        theme::card(ui, |ui| {
            theme::title(ui, "The QuitLock app");
            if let Some(owner) = &owner {
                ui.label(format!("QuitLock ({owner}) is already the phone's device owner, so it is kept as it is. Next come your key and settings."));
                return;
            }
            ui.radio_value(
                &mut self.apk,
                ApkFrom::GitHub,
                "Download the latest release from GitHub",
            );
            theme::muted(
                ui,
                format!(
                    "From github.com/{}; checked against the release's SHA256SUMS.",
                    github::DEFAULT_REPO
                ),
            );
            let file = matches!(self.apk, ApkFrom::File(_));
            if ui.radio(file, "Use an APK file on this computer").clicked() && !file {
                self.apk = ApkFrom::File(None);
            }
            if let ApkFrom::File(path) = &self.apk {
                ui.horizontal(|ui| {
                    theme::muted(
                        ui,
                        path.as_ref()
                            .map_or("No file chosen".to_string(), |p| p.display().to_string()),
                    );
                    if ui.button("Choose…").clicked() {
                        intents.push(Intent::Open(Opening::Apk));
                    }
                });
            }
        });
        ui.add_space(10.0);
        let ready = owner.is_some() || !matches!(self.apk, ApkFrom::File(None));
        self.nav(ui, ready, intents);
    }

    fn go_step(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::card(ui, |ui| {
            theme::title(ui, "Ready to set up");
            if let Some(key) = &self.key {
                theme::field(ui, "Key", keys::label(key));
            }
            let owner = self
                .phone
                .as_ref()
                .and_then(|p| p.as_ref().ok())
                .and_then(|p| p.owner.clone());
            theme::field(
                ui,
                "App",
                match (&owner, &self.apk) {
                    (Some(o), _) => format!("{o}, already the device owner"),
                    (None, ApkFrom::GitHub) => "the latest release from GitHub".into(),
                    (None, ApkFrom::File(Some(p))) => p.display().to_string(),
                    (None, ApkFrom::File(None)) => "(none chosen)".into(),
                },
            );
            self.editor.dns.poll();
            let host = &self.editor.draft.dns_host;
            match self.editor.dns.answer(host) {
                Some(Ok(())) => theme::field(
                    ui,
                    "DNS filter",
                    RichText::new(format!("{host}  ✔ answers")).color(p.armed),
                ),
                Some(Err(why)) => {
                    theme::field(
                        ui,
                        "DNS filter",
                        RichText::new(format!("{host}  ✖ {why}")).color(p.danger),
                    );
                    ui.label(RichText::new("It did not answer from this computer. The phone would refuse to arm with it, and an armed phone would have no working internet. Go back and choose another, unless this computer blocks port 853.").color(p.unarmed));
                }
                None => theme::field(ui, "DNS filter", format!("{host}  (checking…)")),
            }
            theme::field(ui, "Delay", self.editor.draft.delay_text());
            ui.add_space(6.0);
            ui.label("QuitLock is installed and made the phone's device owner, then your key and settings are sent and read back. Nothing is enforced until you tap Arm on the phone.");
        });
        ui.add_space(10.0);
        if !self.lines.is_empty() || self.run.is_some() {
            theme::card(ui, |ui| {
                for line in &self.lines {
                    match line {
                        Line::Doing(t) => theme::muted(ui, format!("…  {t}")),
                        Line::Done(t) => {
                            ui.label(RichText::new(format!("✔  {t}")).color(p.armed));
                        }
                        Line::Warn(t) => {
                            ui.label(RichText::new(format!("!  {t}")).color(p.unarmed));
                        }
                    }
                }
                if self.run.is_some() {
                    ui.spinner();
                }
            });
            ui.add_space(10.0);
        }
        match &self.outcome {
            Some(Ok(text)) => {
                theme::notice(ui, p.armed, p.armed_soft, |ui| {
                    ui.label(RichText::new("Done").color(p.armed).strong().size(17.0));
                    ui.label(text);
                    ui.label("Next: sign back in to your accounts on the phone (Settings > Accounts), then tap Arm in QuitLock when you are ready.");
                    ui.label("Before arming, set your phone PIN or password in QuitLock (People). It lets you request exit on the phone itself, so leaving never depends on this computer, its key or the cable.");
                });
                ui.add_space(8.0);
                if theme::primary(ui, "Go to the phone", true) {
                    self.holding = false;
                    intents.push(Intent::Hold(false));
                    intents.push(Intent::Go(Nav::Phone));
                    *self = Page::new(&self.store);
                }
                return;
            }
            Some(Err(why)) => {
                theme::notice(ui, p.danger, p.danger_soft, |ui| {
                    ui.label(RichText::new("Setup stopped").color(p.danger).strong());
                    ui.add(egui::Label::new(why.as_str()).wrap());
                });
                ui.add_space(8.0);
            }
            None => {}
        }
        ui.horizontal(|ui| {
            let running = self.run.is_some();
            if self.step != Step::Key && theme::secondary(ui, "Back", !running) {
                self.step = Step::Settings;
            }
            let label = if self.outcome.is_some() {
                "Try again"
            } else {
                "Set up the phone"
            };
            if theme::primary(ui, label, !running && self.key.is_some()) {
                if !self.holding {
                    self.holding = true;
                    intents.push(Intent::Hold(true));
                }
                if self.signer.is_some() {
                    self.start(ui.ctx());
                } else if let Some(key) = self.key.clone() {
                    intents.push(Intent::UnlockForSetup { key });
                }
            }
        });
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some(signer) = self.signer.take() else {
            return;
        };
        let (reporter, progress) = Progress::channel(ctx);
        let config = self.editor.draft.clone();
        let apk = self.apk.clone();
        self.lines.clear();
        self.outcome = None;
        let task = Task::spawn(ctx, move || set_up(&reporter, signer, apk, config));
        self.run = Some((progress, task));
    }
}

/// The whole of step 5, on its own thread.
fn set_up(
    say: &Reporter<Line>,
    signer: Signer,
    apk: ApkFrom,
    config: Config,
) -> Result<String, String> {
    let done = |t: &str| say.send(Line::Done(t.into()));
    let doing = |t: &str| say.send(Line::Doing(t.into()));
    let run = || -> Result<String, quitlock_core::Error> {
        doing("Looking for the phone over adb");
        let adb = provision::find_phone(None)?;
        let pre = Preflight::read(&adb)?;
        let package = match pre.quitlock_owner() {
            Some(package) => {
                done("QuitLock is already the device owner; it is kept as it is.");
                package.to_string()
            }
            None => {
                let blockers = pre.blockers();
                if let Some(first) = blockers.first() {
                    return Err(format!(
                        "something still stops setup: {} Go back to The phone and look again.",
                        provision::describe(first).0
                    )
                    .into());
                }
                let source = match apk {
                    ApkFrom::GitHub => {
                        release::fetch_from_github(github::DEFAULT_REPO, None, &mut |p| {
                            say.send(Line::Doing(p.text()))
                        })?
                    }
                    ApkFrom::File(Some(path)) => release::from_file(&path)?,
                    ApkFrom::File(None) => return Err("no APK file was chosen".into()),
                };
                let build = release::check_apk(&source.apk)?;
                match build.warning() {
                    Some(w) => say.send(Line::Warn(capital(w))),
                    None => done("The APK is the QuitLock release build, signed with the release certificate."),
                }
                doing("Installing QuitLock");
                provision::install(&adb, &source.apk, build)?;
                done("Installed.");
                doing("Making QuitLock the device owner");
                provision::set_device_owner(&adb, build)?;
                done("QuitLock is the device owner.");
                if build == Build::Dev {
                    say.send(Line::Warn(
                        "A dev build can be removed at once and is not for real use.".into(),
                    ));
                }
                build.package().to_string()
            }
        };
        provision::start_app(&adb, &package);
        doing("Connecting to QuitLock on the phone");
        let over_adb = Reach {
            adb: None,
            transport: Transport::Adb,
            file_fallback: false,
        };
        let mut link = link::connect(
            &over_adb,
            &mut |w| say.send(Line::Doing(w.instruction())),
            &|| false,
        )?;
        doing("Sending your key and settings");
        let enrolled = phone::enrol(&mut link, &signer, None, &config);
        link.finish();
        Ok(match enrolled? {
            Enrolled::Fresh { .. } => {
                done("Your key and settings are on the phone, and read back the same.");
                "QuitLock is set up with your key and settings.".into()
            }
            Enrolled::RePaired { .. } => {
                done("Your key replaced the phone's old keys; the phone kept its settings.");
                "Your new key is paired.".into()
            }
            Enrolled::Updated(sent) => {
                let text = match &sent.effect {
                    None => {
                        "Your key was already enrolled, and the phone already has these settings."
                            .to_string()
                    }
                    Some(effect) => format!(
                        "Your key was already enrolled, so the settings went as a change. {}",
                        phone::effect_text(effect)
                    ),
                };
                done(&text);
                text
            }
        })
    };
    run().map_err(|e| e.to_string())
}

fn capital(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default()
}

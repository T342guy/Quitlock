//! The Set up page: the same five steps as `quitlock setup`. A key, the
//! phone ready, the app, the settings, then QuitLock installed, made device
//! owner and given the key and settings, read back to check.

use std::path::PathBuf;

use eframe::egui::{self, RichText};
use quitlock_core::config::{self, Config};
use quitlock_core::github;
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::provision;
use quitlock_core::wifi::links::Links;

use crate::app::{Intent, Opening, Page as Nav, Shared, Then};
use crate::dialogs::PhoneHash;
use crate::keymaker::KeyMaker;
use crate::people::Guide;
use crate::settings::Editor;
use crate::task::{Progress, Task};
use crate::theme::{self, Weight};

mod work;

use work::{ApkFrom, Fix, Line, PhoneView, do_fix, look_at_phone, set_up};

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

pub struct Page {
    store: KeyStore,
    step: Step,
    keys_changed: bool,
    // Step 1
    mode: KeyMode,
    existing: usize,
    maker: KeyMaker,
    /// A key was just made: choose it when the list shows it.
    choose_made: bool,
    /// The key chosen; unlocked when made here.
    key: Option<Entry>,
    signer: Option<Signer>,
    /// The key's PIN or password hashed for the phone: sent as the owner's
    /// phone PIN or password right after enrolling.
    phone_secret: Option<PhoneHash>,
    // Step 2
    holding: bool,
    look: Option<Task<Result<PhoneView, String>>>,
    phone: Option<Result<PhoneView, String>>,
    fixing: Option<Task<Result<String, String>>>,
    fix_note: Option<Result<String, String>>,
    confirm_remove: Option<Fix>,
    /// The person says they have saved what they want from browsers that
    /// will be suspended.
    browsers_saved: bool,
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
            maker: KeyMaker::new(store, false, "my-key"),
            choose_made: false,
            key: None,
            signer: None,
            phone_secret: None,
            holding: false,
            look: None,
            phone: None,
            fixing: None,
            fix_note: None,
            confirm_remove: None,
            browsers_saved: false,
            apk: ApkFrom::GitHub,
            editor: Editor::new(Config::default_config()).offering_wifi(),
            run: None,
            lines: Vec::new(),
            outcome: None,
        }
    }

    /// As if setup had just finished, for tests of what comes after.
    #[cfg(test)]
    pub fn finished(&mut self, text: &str) {
        self.step = Step::Go;
        self.outcome = Some(Ok(text.into()));
    }

    /// A key was made or restored here: the window should list it.
    pub fn take_keys_changed(&mut self) -> bool {
        std::mem::take(&mut self.keys_changed)
    }

    pub fn apk_chosen(&mut self, path: PathBuf) {
        self.apk = ApkFrom::File(Some(path));
    }

    /// The key was unlocked in the window's dialog: go.
    pub fn unlocked(
        &mut self,
        ctx: &egui::Context,
        signer: Signer,
        phone_secret: Option<PhoneHash>,
    ) {
        self.signer = Some(signer);
        self.phone_secret = phone_secret;
        self.start(ctx);
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        self.poll();
        theme::page(ui, |ui| {
            // Someone helping another person set up starts elsewhere.
            let helping = self.step == Step::Key && !self.maker.started();
            let actions = |ui: &mut egui::Ui| {
                if helping {
                    if theme::secondary(ui, "Be someone's partner…", true) {
                        intents.push(Intent::Guide(Guide::BePartner));
                    }
                    theme::muted(ui, "Helping someone else?");
                }
            };
            theme::page_header_with(ui, "Set up a phone", actions, |ui| {
                ui.add_space(10.0);
                self.stepper(ui);
                ui.add_space(4.0);
            });
            match self.step {
                Step::Key => self.key_step(ui, shared),
                Step::Phone => self.phone_step(ui, &mut intents),
                Step::App => self.app_step(ui, &mut intents),
                Step::Settings => {
                    theme::muted(
                        ui,
                        "These go to the phone with your key. The recommended ones are filled in; change what you like. You can change them later from Settings, and loosening then waits out the delay.",
                    );
                    ui.add_space(6.0);
                    self.editor.ui(ui, |_| {});
                    ui.add_space(10.0);
                    let host = self.editor.draft.dns_host.clone();
                    self.nav(
                        ui,
                        config::host_is_valid(&host)
                            && self.editor.draft.fallback_problem().is_none(),
                    );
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

    /// Setup is working on the phone: looking at it, fixing something or
    /// setting it up. Takes in finished work first.
    pub fn busy(&mut self) -> bool {
        self.poll();
        self.using()
    }

    fn using(&self) -> bool {
        self.run.is_some() || self.look.is_some() || self.fixing.is_some()
    }

    fn poll(&mut self) {
        if let Some(task) = &self.look
            && let Some(result) = task.poll()
        {
            self.look = None;
            self.phone = Some(result);
        }
        if let Some(task) = &self.fixing
            && let Some(result) = task.poll()
        {
            self.fixing = None;
            self.fix_note = Some(result);
        }
        if let Some((progress, task)) = &self.run {
            self.lines.extend(progress.drain());
            if let Some(result) = task.poll() {
                self.lines.extend(progress.drain());
                self.outcome = Some(result);
                self.run = None;
                // The key is no longer needed in memory.
                self.signer = None;
                self.phone_secret = None;
            }
        }
    }

    fn stepper(&mut self, ui: &mut egui::Ui) {
        let names: Vec<&str> = STEPS.iter().map(|(_, name)| *name).collect();
        let current = STEPS
            .iter()
            .position(|(step, _)| *step == self.step)
            .unwrap_or(0);
        theme::stepper(ui, &names, current);
    }

    fn nav(&mut self, ui: &mut egui::Ui, ready: bool) {
        ui.horizontal(|ui| {
            if self.step != Step::Key && theme::secondary(ui, "Back", self.run.is_none()) {
                self.step = match self.step {
                    Step::Phone => Step::Key,
                    Step::App => Step::Phone,
                    Step::Settings => Step::App,
                    _ => Step::Settings,
                };
            }
            // Next on the right, where the eye ends up.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.step != Step::Go && theme::primary(ui, "Next", ready) {
                    self.step = match self.step {
                        Step::Key => Step::Phone,
                        Step::Phone => Step::App,
                        Step::App => Step::Settings,
                        _ => Step::Go,
                    };
                }
            });
        });
    }

    fn key_step(&mut self, ui: &mut egui::Ui, shared: &Shared) {
        let has = !shared.keys.is_empty();
        theme::island(ui, |ui| {
            if self.maker.started() {
                // Making the key, or checking its recovery phrase.
                let made = self.maker.ui(ui, "Next");
                if let Some(signer) = made {
                    self.phone_secret = self.maker.take_phone_secret();
                    self.keys_changed = true;
                    self.key = Some(signer.entry.clone());
                    self.signer = Some(signer);
                    self.maker = KeyMaker::new(&self.store, false, "my-key");
                    self.mode = KeyMode::Existing;
                    self.choose_made = true;
                    self.step = Step::Phone;
                }
                return;
            }
            theme::title(ui, "Your key");
            theme::prose(
                ui,
                "Your key signs every change to the phone. It stays on this computer, locked by a PIN or password; its recovery phrase rebuilds it anywhere.",
            );
            ui.add_space(6.0);
            if has {
                theme::radio(
                    ui,
                    &mut self.mode,
                    KeyMode::Existing,
                    "Use a key on this computer",
                );
            }
            theme::radio(ui, &mut self.mode, KeyMode::New, "Make a new key");
            theme::radio(
                ui,
                &mut self.mode,
                KeyMode::Restore,
                "Restore a key from its recovery phrase",
            );
            ui.add_space(8.0);
            match self.mode {
                KeyMode::Existing if has => {
                    if self.choose_made
                        && let Some(i) = shared
                            .keys
                            .iter()
                            .position(|e| Some(e) == self.key.as_ref())
                    {
                        self.existing = i;
                        self.choose_made = false;
                    }
                    if self.existing >= shared.keys.len() {
                        self.existing = 0;
                    }
                    for (i, entry) in shared.keys.iter().enumerate() {
                        theme::radio(ui, &mut self.existing, i, &keys::label(entry));
                    }
                    ui.add_space(8.0);
                    if theme::primary(ui, "Next", true) {
                        let entry = shared.keys[self.existing].clone();
                        if self.key.as_ref() != Some(&entry) {
                            self.signer = None;
                            self.phone_secret = None;
                        }
                        self.key = Some(entry);
                        self.step = Step::Phone;
                    }
                }
                KeyMode::Existing => self.mode = KeyMode::New,
                KeyMode::New | KeyMode::Restore => {
                    let restore = self.mode == KeyMode::Restore;
                    if self.maker.restoring() != restore {
                        let name = self.maker.name.clone();
                        self.maker = KeyMaker::new(&self.store, restore, &name);
                    }
                    if let Some(signer) = self.maker.ui(ui, "Next") {
                        self.phone_secret = self.maker.take_phone_secret();
                        // Restored: no phrase to check.
                        self.keys_changed = true;
                        self.key = Some(signer.entry.clone());
                        self.signer = Some(signer);
                        self.maker = KeyMaker::new(&self.store, false, "my-key");
                        self.mode = KeyMode::Existing;
                        self.choose_made = true;
                        self.step = Step::Phone;
                    }
                }
            }
        });
    }

    fn phone_step(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::island(ui, |ui| {
            theme::title(ui, "Get the phone ready");
            theme::prose(
                ui,
                "1.  On the phone, open Settings > About phone and tap Build number seven times to turn on developer options.",
            );
            theme::prose(
                ui,
                "2.  In Settings > Developer options, turn on USB debugging.",
            );
            theme::prose(
                ui,
                "3.  Plug the phone into this computer and unlock it. When it asks \"Allow USB debugging?\", tick Always allow and tap Allow.",
            );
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
                    theme::spinner(ui);
                }
            });
        });
        ui.add_space(10.0);
        let mut ready = false;
        match &self.phone {
            None => {}
            Some(Err(why)) => {
                theme::notice(ui, p.waiting, |ui| {
                    ui.label(
                        RichText::new("The phone is not ready yet")
                            .color(p.waiting.text)
                            .semibold(),
                    );
                    ui.add(egui::Label::new(why.as_str()).wrap());
                });
            }
            Some(Ok(phone)) => {
                let blockers = phone.blockers();
                ready = blockers == 0;
                let mut fix = None;
                theme::island(ui, |ui| {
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
                        ui.label(RichText::new("✔ Nothing stops setup.").color(p.held.text));
                    }
                    for (what, advice, blocks, action) in &phone.findings {
                        if !what.is_empty() {
                            let (mark, color) = if what.contains("already the device owner")
                                && phone.owner.is_some()
                            {
                                ("✔", p.held.text)
                            } else if *blocks {
                                ("✖", p.loosening.text)
                            } else {
                                ("!", p.waiting.text)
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
                        ui.label(RichText::new("Good to know").semibold());
                        for note in &phone.notes {
                            theme::muted(ui, format!("•  {note}"));
                        }
                    }
                });
                if let Some(fix) = fix {
                    self.confirm_remove = Some(fix);
                }
                if phone.browsers {
                    theme::notice(ui, p.waiting, |ui| {
                        ui.label(
                            RichText::new("Save your browser data first")
                                .color(p.waiting.text)
                                .semibold(),
                        );
                        ui.add(
                            egui::Label::new(
                                "The browsers named above cannot be opened while QuitLock is armed. \
                                 Export any bookmarks, passwords or other data you want to keep from them now.",
                            )
                            .wrap(),
                        );
                        theme::tick(
                            ui,
                            &mut self.browsers_saved,
                            "I have saved what I want to keep from these browsers",
                        );
                    });
                    ready = ready && self.browsers_saved;
                }
            }
        }
        if let Some(note) = &self.fix_note {
            let (text, color) = match note {
                Ok(t) => (t.clone(), p.held.text),
                Err(e) => (e.clone(), p.loosening.text),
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
                    self.fixing = Some(Task::spawn(ui.ctx(), move || {
                        do_fix(Fix::RemoveUser { id, name })
                    }));
                }
                Some(false) => self.confirm_remove = None,
                None => {}
            }
        }
        self.nav(ui, ready);
        self.give_back(ui, intents);
    }

    /// While setup holds the phone and is not using it right now, a way to
    /// let the Phone page have it again (after a failed setup too).
    fn give_back(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        if self.holding && !self.using() {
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
        theme::island(ui, |ui| {
            theme::title(ui, "The QuitLock app");
            if let Some(owner) = &owner {
                ui.label(format!("QuitLock ({owner}) is already the phone's device owner, so it is kept as it is. Next come your key and settings."));
                return;
            }
            theme::radio(
                ui,
                &mut self.apk,
                ApkFrom::GitHub,
                "Download it from GitHub: the release of this app's version",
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
                    if theme::small(ui, "Choose…", true).clicked() {
                        intents.push(Intent::Open(Opening::Apk));
                    }
                });
            }
        });
        ui.add_space(10.0);
        let ready = owner.is_some() || !matches!(self.apk, ApkFrom::File(None));
        self.nav(ui, ready);
    }

    fn go_step(&mut self, ui: &mut egui::Ui, intents: &mut Vec<Intent>) {
        let p = theme::palette(ui.ctx());
        theme::island(ui, |ui| {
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
                    (None, ApkFrom::GitHub) => {
                        "the release of this app's version, from GitHub".into()
                    }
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
                    RichText::new(format!("{host}  ✔ answers")).color(p.held.text),
                ),
                Some(Err(why)) => {
                    theme::field(
                        ui,
                        "DNS filter",
                        RichText::new(format!("{host}  ✖ {why}")).color(p.loosening.text),
                    );
                    ui.label(RichText::new("It did not answer from this computer. The phone would refuse to arm with it, and an armed phone would have no working internet. Go back and choose another, unless this computer blocks port 853.").color(p.waiting.text));
                }
                None => theme::field(ui, "DNS filter", format!("{host}  (checking…)")),
            }
            theme::field(
                ui,
                "Fallback filter",
                self.editor
                    .draft
                    .dns_fallback
                    .clone()
                    .unwrap_or_else(|| "none".into()),
            );
            theme::field(ui, "Delay", self.editor.draft.delay_text());
            if self.editor.draft.wifi {
                theme::field(ui, "Wi-Fi", "on, for this computer too");
            }
            ui.add_space(6.0);
            theme::prose(
                ui,
                "QuitLock is installed and made the phone's device owner, then your key and settings are sent and read back. Nothing is enforced until you tap Arm on the phone.",
            );
        });
        ui.add_space(10.0);
        if !self.lines.is_empty() || self.run.is_some() {
            theme::island(ui, |ui| {
                for line in &self.lines {
                    match line {
                        Line::Doing(t) => theme::muted(ui, format!("…  {t}")),
                        Line::Done(t) => {
                            ui.label(RichText::new(format!("✔  {t}")).color(p.held.text));
                        }
                        Line::Warn(t) => {
                            ui.label(RichText::new(format!("!  {t}")).color(p.waiting.text));
                        }
                    }
                }
                if self.run.is_some() {
                    theme::spinner(ui);
                }
            });
            ui.add_space(10.0);
        }
        match &self.outcome {
            Some(Ok(text)) => {
                theme::notice(ui, p.held, |ui| {
                    ui.label(
                        RichText::new("Done")
                            .color(p.held.text)
                            .semibold()
                            .size(17.0),
                    );
                    theme::prose(ui, text);
                    theme::prose(
                        ui,
                        "Next: sign back in to your accounts on the phone (Settings > Accounts), then tap Arm in QuitLock when you are ready.",
                    );
                    theme::prose(
                        ui,
                        "On the phone, your key's PIN or password is your phone PIN or password too. It approves changes and requests exit on the phone itself, so leaving never depends on this computer, its key or the cable.",
                    );
                    theme::prose(
                        ui,
                        "If you like, add a partner: someone you trust who must approve with you before protection loosens. Now or later, from People.",
                    );
                });
                ui.add_space(8.0);
                let mut next = None;
                ui.horizontal(|ui| {
                    if theme::primary(ui, "Go to the phone", true) {
                        next = Some(Intent::Go(Nav::Phone));
                    }
                    if theme::secondary(ui, "Add a partner…", true) {
                        next = Some(Intent::Guide(Guide::AddPartner));
                    }
                });
                if let Some(next) = next {
                    self.holding = false;
                    intents.push(Intent::Hold(false));
                    intents.push(next);
                    *self = Page::new(&self.store);
                }
                return;
            }
            Some(Err(why)) => {
                theme::notice(ui, p.loosening, |ui| {
                    ui.label(
                        RichText::new("Setup stopped")
                            .color(p.loosening.text)
                            .semibold(),
                    );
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
                    intents.push(Intent::Unlock {
                        keys: vec![key],
                        title: "Unlock your key".into(),
                        explain:
                            "Your key signs the enrolment that makes it the phone's owner key."
                                .into(),
                        then: Then::Setup,
                    });
                }
            }
        });
        self.give_back(ui, intents);
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some(signer) = self.signer.take() else {
            return;
        };
        let phone_secret = self.phone_secret.take();
        let (reporter, progress) = Progress::channel(ctx);
        let config = self.editor.draft.clone();
        let apk = self.apk.clone();
        self.lines.clear();
        self.outcome = None;
        let links = Links::beside(&self.store);
        let task = Task::spawn(ctx, move || {
            set_up(&reporter, signer, phone_secret, apk, config, &links)
        });
        self.run = Some((progress, task));
    }
}

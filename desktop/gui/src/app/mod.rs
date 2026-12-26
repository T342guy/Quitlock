//! The window: a rail of pages, the connection at the top, and the work
//! the pages ask for (signing, sending, files).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Vec2};
use quitlock_core::bundle::Role;
use quitlock_core::config::Config;
use quitlock_core::invite::Invite;
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::{Reach, Via};
use quitlock_core::phrase;
use quitlock_core::status::PhoneStatus;
use quitlock_core::watch::{Snapshot, Update, Watch};
use quitlock_core::wifi::links::Links;
use zeroize::Zeroizing;

use crate::dialogs::{FileAnswer, FilePicker, KeyAnswer, KeyDialog, PhoneHash};
use crate::jobs::{self, Answer, Deliver, FileOut};
use crate::theme::icons::Icon;
use crate::{approvals, history, people, phone, settings, setup, theme};

mod choosing;
mod closing;
mod frame;
pub use frame::{logo, protections};
mod images;
mod search;
mod unlock;
mod wifi;

use images::egui_extras_install;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Phone,
    Settings,
    Approvals,
    People,
    History,
    Setup,
}

const PAGES: [(Page, Icon, &str); 6] = [
    (Page::Phone, Icon::Phone, "Phone"),
    (Page::Settings, Icon::Settings, "Settings"),
    (Page::Approvals, Icon::Approvals, "Approvals"),
    (Page::People, Icon::People, "People"),
    (Page::History, Icon::History, "History"),
    (Page::Setup, Icon::Setup, "Set up"),
];

/// The connection, as the window shows it.
pub enum Conn {
    Idle,
    /// Connecting; the text is what the phone waits for, if anything.
    Connecting(Option<String>),
    Connected(Via),
    Lost(String),
}

/// A message across the top of a page.
pub struct Banner {
    pub good: bool,
    pub text: String,
}

/// What an unlocked key is for.
pub enum Then {
    /// Sign and send these settings; or, when true, save them for the partners to sign.
    SendConfig(Config, bool),
    /// Approve the change waiting on the phone (these bytes) as the partner.
    Approve(Vec<u8>),
    /// Sign a bundle file as the partner, then save it under this name.
    SignFile(Vec<u8>, String),
    /// Set the phone up with it.
    Setup,
    /// Sign and send this change.
    Deliver(Deliver),
    /// As the owner, enrol the partner whose reply this is.
    AcceptPartner(Vec<u8>),
    /// As the partner, in person: give the phone this key; and, when
    /// `phone_pin`, its PIN or password as the partner's phone PIN or password.
    JoinInPerson { phone_pin: bool },
    /// As the partner, far away: write the reply to this invite.
    JoinFromInvite(Box<Invite>),
    /// Show the key's recovery phrase.
    ShowPhrase,
    /// Make the key's PIN or password this role's phone PIN or password.
    PhoneSecret(Role),
    /// Set this computer up to reach the phone over Wi-Fi.
    LinkWifi,
}

impl Then {
    fn verb(&self) -> &'static str {
        match self {
            Then::ShowPhrase => "Unlock and show",
            Then::Setup => "Unlock",
            Then::JoinInPerson { .. } => "Unlock and join",
            Then::JoinFromInvite(_) => "Unlock and write the reply",
            Then::PhoneSecret(_) => "Unlock and send",
            Then::LinkWifi => "Unlock and set up",
            _ => "Unlock and sign",
        }
    }
}

/// What a page asks the window to do.
pub enum Intent {
    Connect,
    /// Connect over Wi-Fi, to the phone at this address.
    ConnectAt(std::net::SocketAddrV4),
    Disconnect,
    Refresh,
    Go(Page),
    /// Open People with this partner guide showing.
    Guide(crate::people::Guide),
    /// Sign (or, as a draft, not) and send these settings.
    SendConfig {
        config: Config,
        draft: bool,
        /// Sign and save it for the partners to sign, instead of sending.
        save: bool,
    },
    /// Read the change waiting for approval.
    ReadWaiting,
    /// Ask for the PIN or password of one of `keys`, then do `then` with it.
    Unlock {
        keys: Vec<Entry>,
        title: String,
        explain: String,
        then: Then,
    },
    /// A key just made, still unlocked: do `then` with it. `hashed` is its
    /// PIN or password hashed for the phone, when `then` needs it.
    Signed {
        signer: Box<Signer>,
        then: Then,
        hashed: Option<PhoneHash>,
    },
    /// Send this change unsigned, to approve on the phone.
    Draft(Deliver),
    /// Write an invite for a partner far away, as this owner key.
    Invite([u8; 32]),
    /// Send a bundle from a file as it is.
    SendFile(Vec<u8>),
    /// Choose a file to open.
    Open(Opening),
    /// Choose where to save these bytes; say `note` once saved.
    Save {
        purpose: String,
        name: String,
        bytes: Vec<u8>,
        note: Option<String>,
    },
    /// Choose where to copy this key's encrypted file.
    ExportKey(Entry),
    /// Leave the phone alone while setup uses adb, or take it back.
    Hold(bool),
    /// A key was made or restored: list the keys again.
    KeysChanged,
    /// Open Settings with this suspended app allowed, to review and send.
    Allow(quitlock_core::status::SuspendedApp),
    /// Open Choose apps.
    ChooseApps,
    /// Open Settings with Wi-Fi turned on, to review and send.
    TurnOnWifi,
    /// Forget the connected phone's Wi-Fi link on this computer.
    ForgetWifi,
}

/// What an opened file is for.
#[derive(Clone, Copy, Debug)]
pub enum Opening {
    Config,
    /// A change in a file: to approve, or to send as it is.
    Bundle,
    Apk,
    /// An APK to update the phone with.
    UpdateApk,
    Invite,
    PartnerReply,
    KeyFile,
}

/// What a chosen file is for.
enum FileUse {
    Open(Opening),
    Save {
        bytes: Vec<u8>,
        note: Option<String>,
    },
    Export(Entry),
}

/// What every page may read.
pub struct Shared<'a> {
    pub snap: Option<&'a Snapshot>,
    pub conn: &'a Conn,
    pub keys: &'a [Entry],
    /// A job is running on the connection.
    pub busy: bool,
    /// Why the last search for the phone stopped by itself.
    pub stopped: Option<&'a str>,
    pub wifi: crate::wifi::Seen,
}

impl Shared<'_> {
    pub fn connected(&self) -> bool {
        matches!(self.conn, Conn::Connected(_))
    }

    /// The phone's owner keys that are on this computer.
    pub fn owner_keys_here(&self) -> Vec<Entry> {
        let Some(snap) = self.snap else {
            return Vec::new();
        };
        self.keys
            .iter()
            .filter(|e| snap.status.owner_keys.contains(&e.public_key))
            .cloned()
            .collect()
    }

    /// The phone's partner keys that are on this computer.
    pub fn partner_keys_here(&self) -> Vec<Entry> {
        let Some(snap) = self.snap else {
            return Vec::new();
        };
        self.keys
            .iter()
            .filter(|e| snap.status.partner_keys.contains(&e.public_key))
            .cloned()
            .collect()
    }
}

pub struct App {
    store: KeyStore,
    keys: Vec<Entry>,
    watch: Watch<Answer>,
    conn: Conn,
    snap: Option<Box<Snapshot>>,
    page: Page,
    banner: Option<Banner>,
    phone: phone::Page,
    settings: settings::Page,
    approvals: approvals::Page,
    people: people::Page,
    history: history::Page,
    setup: setup::Page,
    key_dialog: Option<(KeyDialog, Then)>,
    file_picker: Option<(FilePicker, FileUse)>,
    /// A key's recovery phrase on show: its name and words.
    phrase: Option<(String, Zeroizing<String>)>,
    choosing: Option<choosing::Choosing>,
    jobs: HashSet<u64>,
    /// Setup is using adb: the connection stays off.
    held: bool,
    closing: closing::Closing,
    /// A made-up phone is on show (`--demo`): never connect to a real one.
    demo: bool,
    search: search::Search,
    wifi: crate::wifi::Seen,
}

impl Page {
    /// `--page settings` and the like: the page to open on.
    pub fn named(name: &str) -> Option<Page> {
        PAGES
            .iter()
            .find(|(_, _, title)| title.replace(' ', "").eq_ignore_ascii_case(name))
            .map(|(page, _, _)| *page)
    }
}

/// Any way there is, Wi-Fi included for the phones set up in `store`.
pub fn reach(store: &KeyStore) -> Reach {
    Reach {
        links: Some(Links::beside(store)),
        ..Reach::default()
    }
}

/// A key's name from a file name: `My Key (2).qlkey` → `my-key-2`.
fn key_name_from(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut name: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect();
    while name.contains("--") {
        name = name.replace("--", "-");
    }
    let name: String = name.trim_matches('-').chars().take(32).collect();
    if name.is_empty() {
        "imported".into()
    } else {
        name
    }
}

impl App {
    pub fn new(ctx: &egui::Context, start: Option<Page>) -> App {
        let (dir, no_home) = match KeyStore::default_dir() {
            Ok(dir) => (dir, None),
            Err(e) => (PathBuf::from("."), Some(e)),
        };
        let mut app = App::with_store(ctx, start, KeyStore::at(dir));
        if let Some(e) = no_home {
            app.banner = Some(Banner {
                good: false,
                text: format!(
                    "{e}. Keys are kept in the folder this app was started from for now."
                ),
            });
        }
        app
    }

    /// The window, with keys kept in `store`.
    pub fn with_store(ctx: &egui::Context, start: Option<Page>, store: KeyStore) -> App {
        theme::install(ctx);
        let wake = ctx.clone();
        let keys = store.list().unwrap_or_default();
        let banner = unreadable_keys(&store);
        App {
            watch: Watch::start(reach(&store), false, move || wake.request_repaint()),
            conn: Conn::Idle,
            snap: None,
            page: start.unwrap_or(if keys.is_empty() {
                Page::Setup
            } else {
                Page::Phone
            }),
            banner,
            phone: phone::Page::default(),
            settings: settings::Page::default(),
            approvals: approvals::Page::default(),
            people: people::Page::new(&store),
            history: history::Page::default(),
            setup: setup::Page::new(&store),
            key_dialog: None,
            file_picker: None,
            phrase: None,
            choosing: None,
            jobs: HashSet::new(),
            held: false,
            closing: closing::Closing::No,
            demo: false,
            search: search::Search::default(),
            wifi: crate::wifi::Seen::read(&Links::beside(&store), None),
            keys,
            store,
        }
    }

    /// Show `snap` as if it had just been read over a connection.
    #[cfg(any(test, debug_assertions))]
    pub fn show_phone(&mut self, snap: Box<Snapshot>) {
        self.conn = Conn::Connected(quitlock_core::link::Via::Usb);
        self.settings.phone_read(&snap);
        self.approvals.phone_read(&snap);
        self.snap = Some(snap);
        self.look_at_wifi();
    }

    /// Show a made-up phone and stay away from real ones (`--demo`).
    #[cfg(debug_assertions)]
    pub fn show_demo(&mut self, snap: Box<Snapshot>) {
        self.demo = true;
        self.show_phone(snap);
    }

    fn take_updates(&mut self, ctx: &egui::Context) {
        for update in self.watch.updates() {
            // A made-up phone stays on show: the idle watch's news is not about it.
            let about_phone = matches!(
                update,
                Update::Waiting(_)
                    | Update::Connected(_)
                    | Update::Data(_)
                    | Update::Lost { .. }
                    | Update::Idle
            );
            if self.demo && about_phone {
                continue;
            }
            match update {
                Update::Waiting(w) => self.conn = Conn::Connecting(Some(w.instruction())),
                Update::Connected(via) => self.conn = Conn::Connected(via),
                Update::Data(snap) => {
                    let was_ready = self.snap.as_ref().is_some_and(|s| s.partner_ready());
                    if snap.partner_ready() != was_ready {
                        tracing::info!(ready = !was_ready, "phone waiting for a partner key");
                    }
                    self.settings.phone_read(&snap);
                    self.approvals.phone_read(&snap);
                    self.send_held(&snap);
                    self.snap = Some(snap);
                    self.look_at_wifi();
                }
                Update::Lost { why, retrying } => {
                    self.conn = if retrying {
                        Conn::Lost(why)
                    } else {
                        Conn::Idle
                    };
                }
                Update::Idle => self.conn = Conn::Idle,
                Update::Done { id, answer } => {
                    self.jobs.remove(&id);
                    if let Some(answer) = self.choosing_answer(ctx, id, answer) {
                        self.answer(answer);
                    }
                }
                Update::NotRun { id, why } => {
                    tracing::info!(job = id, %why, "job not run");
                    self.jobs.remove(&id);
                    if self.choosing_failed(ctx, id, &why) {
                        continue;
                    }
                    self.banner = Some(Banner {
                        good: false,
                        text: format!("Nothing was sent: {why}. Connect first."),
                    });
                }
                Update::Failed { id } => {
                    self.jobs.remove(&id);
                    if self.choosing_failed(ctx, id, "an internal error in this program") {
                        continue;
                    }
                    self.banner = Some(Banner {
                        good: false,
                        text: "That stopped on an internal error in this program, so it may or may not have reached the phone. Look at the phone, then try again if it did not.".into(),
                    });
                }
            }
        }
    }

    /// A partner's phone PIN or password held since they joined in person:
    /// send it once the phone shows their key enrolled.
    fn send_held(&mut self, snap: &Snapshot) {
        let now = quitlock_core::files::now_ms().unwrap_or(0);
        match self
            .people
            .take_held(&snap.hello.device_id, &snap.status, now)
        {
            Some(Ok(bytes)) => {
                tracing::info!("sending the partner's phone PIN or password held since joining");
                self.run(move |link| jobs::send_held_secret(link, bytes));
            }
            Some(Err(why)) => {
                tracing::info!(why, "held partner phone PIN or password dropped");
                self.banner = Some(Banner {
                    good: false,
                    text: format!(
                        "Your phone PIN or password was not sent: {why}. Once you are the partner, send it from People, Send the partner's…"
                    ),
                });
            }
            None => {}
        }
    }

    fn answer(&mut self, answer: Answer) {
        match answer {
            Answer::Joined(Ok(joined)) => {
                self.answer(Answer::Sent(Ok(joined.sent)));
                self.people.joined(joined.key, joined.held);
            }
            Answer::Sent(Ok(sent)) => {
                tracing::info!(text = %sent.text, partner_copy = sent.partner_copy.is_some(), "sent");
                self.banner = Some(Banner {
                    good: true,
                    text: sent.text,
                });
                self.settings.sent();
                self.approvals.sent();
                self.people.sent();
                if let Some((name, bytes)) = sent.partner_copy {
                    self.file_picker = Some((
                        FilePicker::save(
                            "Save a copy for your partner to approve",
                            &name.display().to_string(),
                            &["qlb"],
                        ),
                        FileUse::Save {
                            bytes,
                            note: Some("Send it to your partner. In QuitLock on their computer they open Approvals, approve it and send it back; then you send it from Approvals here.".into()),
                        },
                    ));
                }
                self.watch.refresh();
            }
            Answer::Sent(Err(why)) | Answer::File(Err(why)) | Answer::Joined(Err(why)) => {
                tracing::warn!(%why, "not done");
                self.banner = Some(Banner {
                    good: false,
                    text: format!("Not done: {why}"),
                })
            }
            Answer::Waiting(result) => self.approvals.waiting_read(result),
            Answer::Linked(result) => self.wifi_linked(result),
            // `choosing_answer` takes these.
            Answer::Apps(_) | Answer::Icons(_) => {}
            Answer::File(Ok(out)) => {
                tracing::info!(purpose = %out.purpose, "file ready to save");
                self.offer_save(out);
            }
        }
    }

    fn offer_save(&mut self, out: FileOut) {
        let ext = Path::new(&out.name)
            .extension()
            .map(|e| e.to_string_lossy().to_string());
        let extensions: &[&'static str] = match ext.as_deref() {
            Some("qlb") => &["qlb"],
            Some("json") => &["json"],
            _ => &[],
        };
        self.file_picker = Some((
            FilePicker::save(&out.purpose, &out.name, extensions),
            FileUse::Save {
                bytes: out.bytes,
                note: Some(out.note),
            },
        ));
    }

    fn run(&mut self, job: impl FnOnce(&mut quitlock_core::link::Link) -> Answer + Send + 'static) {
        let id = self.watch.run(job);
        self.jobs.insert(id);
    }

    fn reload_keys(&mut self) {
        self.keys = self.store.list().unwrap_or_default();
    }

    fn handle(&mut self, ctx: &egui::Context, intent: Intent) {
        match intent {
            // Setup has the phone: connecting as well would use it twice at once.
            Intent::Connect | Intent::ConnectAt(_) if self.held => {
                self.banner = Some(Banner {
                    good: false,
                    text:
                        "Setup is using the phone. Finish it, or stop it on the Set up page, first."
                            .into(),
                });
            }
            Intent::Connect | Intent::ConnectAt(_) if self.demo => {
                self.banner = Some(Banner {
                    good: false,
                    text: "A made-up phone is on show (--demo), so the app does not connect."
                        .into(),
                });
            }
            Intent::Connect => {
                self.search.restart();
                self.conn = Conn::Connecting(None);
                self.watch.connect();
            }
            Intent::ConnectAt(address) => {
                self.search.restart();
                self.conn = Conn::Connecting(None);
                self.watch.connect_at(Some(address));
            }
            Intent::Disconnect => self.watch.disconnect(),
            Intent::Refresh => self.watch.refresh(),
            Intent::Go(page) => self.page = page,
            Intent::Guide(guide) => {
                self.page = Page::People;
                self.people.open_guide(guide);
            }
            Intent::SendConfig {
                config,
                draft: true,
                ..
            } => {
                self.run(move |link| jobs::send_config(link, None, config));
            }
            Intent::SendConfig {
                config,
                draft: false,
                save,
            } => {
                let mine = self.shared().owner_keys_here();
                if mine.is_empty() {
                    self.banner = Some(Banner {
                        good: false,
                        text: "None of the phone's owner keys is on this computer, so nothing here can sign for it. Send it as a draft to approve on the phone, or import the key (People).".into(),
                    });
                    return;
                }
                self.unlock(
                    mine,
                    "Sign the new settings",
                    "Your key signs the new settings; the phone checks the signature before it changes anything.",
                    Then::SendConfig(config, save),
                );
            }
            Intent::ReadWaiting => {
                let local = keys::local_keys(&self.store).unwrap_or_default();
                self.run(move |link| jobs::read_waiting(link, local));
            }
            Intent::Unlock {
                keys,
                title,
                explain,
                then,
            } => self.unlock(keys, &title, &explain, then),
            Intent::Signed {
                signer,
                then,
                hashed,
            } => self.unlocked(ctx, *signer, then, hashed),
            Intent::Draft(deliver) => self.run(move |link| jobs::deliver(link, None, deliver)),
            Intent::Invite(owner) => self.run(move |link| jobs::invite(link, owner)),
            Intent::SendFile(bytes) => self.run(move |link| jobs::send_file(link, bytes)),
            Intent::Open(opening) => {
                let (purpose, ext): (&str, &[&'static str]) = match opening {
                    Opening::Config => ("Open a settings file", &["toml"]),
                    Opening::Bundle => ("Open a change file", &["qlb"]),
                    Opening::Apk => ("Choose the QuitLock APK", &["apk"]),
                    Opening::UpdateApk => ("Choose the QuitLock APK to update to", &["apk"]),
                    Opening::Invite => ("Open the invite from the owner", &["json"]),
                    Opening::PartnerReply => ("Open your partner's reply", &["qlb"]),
                    Opening::KeyFile => ("Choose a key file to import", &["qlkey"]),
                };
                self.file_picker = Some((FilePicker::open(purpose, ext), FileUse::Open(opening)));
            }
            Intent::Save {
                purpose,
                name,
                bytes,
                note,
            } => {
                self.file_picker = Some((
                    FilePicker::save(&purpose, &name, &[]),
                    FileUse::Save { bytes, note },
                ));
            }
            Intent::ExportKey(entry) => {
                self.file_picker = Some((
                    FilePicker::save(
                        &format!("Save a copy of the key '{}'", entry.name),
                        &format!("{}.{}", entry.name, quitlock_core::keystore::EXTENSION),
                        &["qlkey"],
                    ),
                    FileUse::Export(entry),
                ));
            }
            Intent::Hold(hold) => {
                self.held = hold;
                if hold {
                    self.watch.disconnect();
                } else {
                    self.reload_keys();
                    self.search.restart();
                    self.watch.connect();
                    self.conn = Conn::Connecting(None);
                }
            }
            Intent::KeysChanged => self.reload_keys(),
            Intent::ChooseApps => self.choose_apps(),
            Intent::Allow(app) => {
                let banner = self.settings.allow(&app);
                self.review(banner);
            }
            Intent::TurnOnWifi => {
                let banner = self.settings.turn_on_wifi();
                self.review(banner);
            }
            Intent::ForgetWifi => self.forget_wifi(),
        }
    }

    /// A change was put into Settings: open them to review and send it.
    fn review(&mut self, banner: Banner) {
        if banner.good {
            self.page = Page::Settings;
        }
        self.banner = Some(banner);
    }

    fn shared(&self) -> Shared<'_> {
        Shared {
            snap: self.snap.as_deref(),
            conn: &self.conn,
            keys: &self.keys,
            busy: !self.jobs.is_empty(),
            stopped: self.search.stopped(),
            wifi: self.wifi,
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        self.show_choosing(ctx);
        if let Some((dialog, _)) = &mut self.key_dialog
            && let Some(answer) = dialog.show(ctx)
        {
            let (_, then) = self.key_dialog.take().expect("shown above");
            if let KeyAnswer::Unlocked(signer, hashed) = answer {
                self.unlocked(ctx, *signer, then, hashed);
            }
        }
        if let Some((name, words)) = &self.phrase
            && crate::dialogs::show_phrase(ctx, name, words)
        {
            self.phrase = None;
        }
        if let Some((picker, _)) = &mut self.file_picker
            && let Some(answer) = picker.show(ctx)
        {
            let (_, use_) = self.file_picker.take().expect("shown above");
            if let FileAnswer::Chosen(path) = answer {
                self.chosen(&path, use_);
            }
        }
    }

    fn chosen(&mut self, path: &Path, use_: FileUse) {
        // What kind of file, never its path or a key's name.
        match &use_ {
            FileUse::Save { bytes, .. } => tracing::info!(bytes = bytes.len(), "saving a file"),
            FileUse::Export(_) => tracing::info!("saving a copy of a key"),
            FileUse::Open(opening) => tracing::info!(?opening, "file opened"),
        }
        let banner = match use_ {
            FileUse::Save { bytes, note } => Some(match jobs::save(path, &bytes) {
                Ok(()) => Banner {
                    good: true,
                    text: match note {
                        Some(note) => format!("Saved {}. {note}", path.display()),
                        None => format!("Saved {}.", path.display()),
                    },
                },
                Err(e) => {
                    // The error can name the path: the window shows it, the log does not.
                    tracing::warn!("file not saved");
                    Banner {
                        good: false,
                        text: format!("Not saved: {e}"),
                    }
                }
            }),
            FileUse::Export(entry) => Some(match self.store.export(&entry.name, path) {
                Ok(()) => Banner {
                    good: true,
                    text: format!(
                        "Saved a copy of the key '{}' to {}. It is still locked by its PIN or password. Keep it as a backup or take it to another computer; never send it to anyone.",
                        entry.name,
                        path.display()
                    ),
                },
                Err(e) => Banner {
                    good: false,
                    text: format!("Not saved: {e}"),
                },
            }),
            FileUse::Open(Opening::Config) => self.settings.load_file(path),
            FileUse::Open(Opening::Bundle) => self.approvals.load_file(&self.store, path),
            FileUse::Open(Opening::Apk) => {
                self.setup.apk_chosen(path.to_path_buf());
                None
            }
            FileUse::Open(Opening::UpdateApk) => {
                self.phone.update_apk_chosen(path.to_path_buf());
                None
            }
            FileUse::Open(Opening::Invite) => self.people.invite_opened(path),
            FileUse::Open(Opening::PartnerReply) => self.people.reply_opened(path),
            FileUse::Open(Opening::KeyFile) => Some(self.import_key(path)),
        };
        if let Some(banner) = banner {
            self.banner = Some(banner);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui_extras_install(&ctx);
        self.take_updates(&ctx);
        self.limit_search(&ctx);
        let p = theme::palette(&ctx);
        let mut intents = Vec::new();

        if let Some(intent) = self.around(ui) {
            intents.push(intent);
        }
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.ground))
            .show(ui, |ui| {
                self.banner(ui);
                let shared = Shared {
                    snap: self.snap.as_deref(),
                    conn: &self.conn,
                    keys: &self.keys,
                    busy: !self.jobs.is_empty(),
                    stopped: self.search.stopped(),
                    wifi: self.wifi,
                };
                let page_intents = match self.page {
                    Page::Phone => self.phone.ui(ui, &shared),
                    Page::Settings => self.settings.ui(ui, &shared),
                    Page::Approvals => self.approvals.ui(ui, &shared),
                    Page::People => self.people.ui(ui, &shared),
                    Page::History => self.history.ui(ui, &shared),
                    Page::Setup => self.setup.ui(ui, &shared),
                };
                intents.extend(page_intents);
            });

        for intent in intents {
            self.handle(&ctx, intent);
        }
        if self.setup.take_keys_changed() {
            self.reload_keys();
        }
        self.dialogs(&ctx);
        self.guard_close(&ctx);
        // Countdowns move on between reads.
        if self
            .snap
            .as_ref()
            .is_some_and(|s| s.status.pending.is_some())
        {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }
    }
}

/// A warning naming key files that could not be read, if there are any.
fn unreadable_keys(store: &KeyStore) -> Option<Banner> {
    let bad = store.unreadable().ok()?;
    if bad.is_empty() {
        return None;
    }
    let files = bad
        .iter()
        .map(|(path, why)| format!("{} ({why})", path.display()))
        .collect::<Vec<_>>()
        .join("; ");
    Some(Banner {
        good: false,
        text: format!(
            "These key files could not be read and are left out: {files}. Move them away, or restore the key from its recovery phrase under another name."
        ),
    })
}

#[cfg(test)]
mod choosing_tests;
#[cfg(test)]
mod guide_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wifi_tests;

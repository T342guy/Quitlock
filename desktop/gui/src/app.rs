//! The window: a rail of pages, the connection at the top, and the work
//! the pages ask for (signing, sending, files).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use quitlock_core::bundle::Role;
use quitlock_core::config::Config;
use quitlock_core::invite::Invite;
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::{Reach, Transport, Via};
use quitlock_core::phrase;
use quitlock_core::watch::{Snapshot, Update, Watch};
use zeroize::Zeroizing;

use crate::dialogs::{FileAnswer, FilePicker, KeyAnswer, KeyDialog, PhoneHash};
use crate::jobs::{self, Answer, Deliver, FileOut};
use crate::{approvals, history, people, phone, settings, setup, theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Phone,
    Settings,
    Approvals,
    People,
    History,
    Setup,
}

const PAGES: [(Page, &str, &str); 6] = [
    (Page::Phone, "📱", "Phone"),
    (Page::Settings, "⚙", "Settings"),
    (Page::Approvals, "✔", "Approvals"),
    (Page::People, "👤", "People"),
    (Page::History, "🕘", "History"),
    (Page::Setup, "✚", "Set up"),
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
    /// As the partner, in person: give the phone this key.
    JoinInPerson,
    /// As the partner, far away: write the reply to this invite.
    JoinFromInvite(Box<Invite>),
    /// Show the key's recovery phrase.
    ShowPhrase,
    /// Make the key's PIN or password this role's phone PIN or password.
    PhoneSecret(Role),
}

impl Then {
    fn verb(&self) -> &'static str {
        match self {
            Then::ShowPhrase => "Unlock and show",
            Then::Setup => "Unlock",
            Then::JoinInPerson => "Unlock and join",
            Then::JoinFromInvite(_) => "Unlock and write the reply",
            Then::PhoneSecret(_) => "Unlock and send",
            _ => "Unlock and sign",
        }
    }
}

/// What a page asks the window to do.
pub enum Intent {
    Connect,
    Disconnect,
    Refresh,
    Go(Page),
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
    /// A key just made, still unlocked: do `then` with it.
    Signed {
        signer: Box<Signer>,
        then: Then,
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
}

/// What an opened file is for.
#[derive(Clone, Copy)]
pub enum Opening {
    Config,
    BundleToSign,
    BundleToSend,
    Apk,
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
    jobs: HashSet<u64>,
    /// Setup is using adb: the connection stays off.
    held: bool,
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

pub fn reach() -> Reach {
    Reach {
        adb: None,
        transport: Transport::Auto,
        file_fallback: false,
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
            watch: Watch::start(reach(), false, move || wake.request_repaint()),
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
            jobs: HashSet::new(),
            held: false,
            keys,
            store,
        }
    }

    fn take_updates(&mut self) {
        for update in self.watch.updates() {
            match update {
                Update::Waiting(w) => self.conn = Conn::Connecting(Some(w.instruction())),
                Update::Connected(via) => self.conn = Conn::Connected(via),
                Update::Data(snap) => {
                    self.settings.phone_read(&snap);
                    self.approvals.phone_read(&snap);
                    self.snap = Some(snap);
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
                    self.answer(answer);
                }
                Update::NotRun { id, why } => {
                    self.jobs.remove(&id);
                    self.banner = Some(Banner {
                        good: false,
                        text: format!("Nothing was sent: {why}. Connect first."),
                    });
                }
                Update::Failed { id } => {
                    self.jobs.remove(&id);
                    self.banner = Some(Banner {
                        good: false,
                        text: "That stopped on an internal error in this program, so it may or may not have reached the phone. Look at the phone, then try again if it did not.".into(),
                    });
                }
            }
        }
    }

    fn answer(&mut self, answer: Answer) {
        match answer {
            Answer::Sent(Ok(sent)) => {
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
            Answer::Sent(Err(why)) | Answer::File(Err(why)) => {
                self.banner = Some(Banner {
                    good: false,
                    text: format!("Not done: {why}"),
                })
            }
            Answer::Waiting(result) => self.approvals.waiting_read(result),
            Answer::File(Ok(out)) => self.offer_save(out),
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
            Intent::Connect if self.held => {
                self.banner = Some(Banner {
                    good: false,
                    text:
                        "Setup is using the phone. Finish it, or stop it on the Set up page, first."
                            .into(),
                });
            }
            Intent::Connect => {
                self.conn = Conn::Connecting(None);
                self.watch.connect();
            }
            Intent::Disconnect => self.watch.disconnect(),
            Intent::Refresh => self.watch.refresh(),
            Intent::Go(page) => self.page = page,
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
            Intent::Signed { signer, then } => self.unlocked(ctx, *signer, then, None),
            Intent::Draft(deliver) => self.run(move |link| jobs::deliver(link, None, deliver)),
            Intent::Invite(owner) => self.run(move |link| jobs::invite(link, owner)),
            Intent::SendFile(bytes) => self.run(move |link| jobs::send_file(link, bytes)),
            Intent::Open(opening) => {
                let (purpose, ext): (&str, &[&'static str]) = match opening {
                    Opening::Config => ("Open a settings file", &["toml"]),
                    Opening::BundleToSign => ("Open a change to approve", &["qlb"]),
                    Opening::BundleToSend => ("Open a change to send to the phone", &["qlb"]),
                    Opening::Apk => ("Choose the QuitLock APK", &["apk"]),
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
                    self.watch.connect();
                    self.conn = Conn::Connecting(None);
                }
            }
            Intent::KeysChanged => self.reload_keys(),
        }
    }

    fn shared(&self) -> Shared<'_> {
        Shared {
            snap: self.snap.as_deref(),
            conn: &self.conn,
            keys: &self.keys,
            busy: !self.jobs.is_empty(),
        }
    }

    fn unlock(&mut self, keys: Vec<Entry>, title: &str, explain: &str, then: Then) {
        if keys.is_empty() {
            return;
        }
        let mut dialog = KeyDialog::new(&self.store, keys, title, explain.into()).verb(then.verb());
        // Setup sends the owner's phone PIN or password right after enrolling.
        if matches!(then, Then::PhoneSecret(_) | Then::Setup) {
            dialog = dialog.hashing_for_phone();
        }
        self.key_dialog = Some((dialog, then));
    }

    /// A key is unlocked: use it as asked. It is dropped (and wiped) after.
    /// [hashed] is its PIN or password hashed for the phone, when asked for.
    fn unlocked(
        &mut self,
        ctx: &egui::Context,
        signer: Signer,
        then: Then,
        hashed: Option<PhoneHash>,
    ) {
        match then {
            Then::SendConfig(config, false) => {
                self.run(move |link| jobs::send_config(link, Some(signer), config));
            }
            Then::SendConfig(config, true) => {
                self.run(move |link| jobs::save_config(link, signer, config));
            }
            Then::Approve(bytes) => {
                let local = keys::local_keys(&self.store).unwrap_or_default();
                self.run(move |link| jobs::approve(link, signer, bytes, local));
            }
            Then::SignFile(bytes, name) => {
                match quitlock_core::bundle::add_signature(&bytes, &signer.key) {
                    Ok(signed) => {
                        self.file_picker = Some((
                            FilePicker::save("Save the approved change", &name, &["qlb"]),
                            FileUse::Save {
                                bytes: signed,
                                note: Some("Send it back to the owner, who sends it to the phone (Approvals, Send a change from a file).".into()),
                            },
                        ));
                    }
                    Err(e) => {
                        self.banner = Some(Banner {
                            good: false,
                            text: format!("Could not sign it: {e}"),
                        })
                    }
                }
            }
            Then::Setup => self.setup.unlocked(ctx, signer, hashed),
            Then::PhoneSecret(role) => match hashed {
                Some(Ok(hashed)) => {
                    self.run(move |link| jobs::phone_secret(link, signer, role, hashed))
                }
                Some(Err(why)) => {
                    self.banner = Some(Banner {
                        good: false,
                        text: format!(
                            "Not sent: {why}. Rebuild the key from its recovery phrase under a new PIN or password (People, Restore from a recovery phrase), then send it again."
                        ),
                    })
                }
                None => {}
            },
            Then::Deliver(deliver) => {
                self.run(move |link| jobs::deliver(link, Some(signer), deliver));
            }
            Then::AcceptPartner(reply) => {
                self.run(move |link| jobs::accept_partner(link, signer, reply));
            }
            Then::JoinInPerson => self.run(move |link| jobs::join_in_person(link, signer)),
            Then::JoinFromInvite(invite) => match jobs::reply_to_invite(&signer, &invite) {
                Ok(out) => {
                    self.people.sent();
                    self.offer_save(out);
                }
                Err(why) => {
                    self.banner = Some(Banner {
                        good: false,
                        text: format!("Not done: {why}"),
                    })
                }
            },
            Then::ShowPhrase => {
                self.phrase = Some((signer.entry.name.clone(), phrase::of(&signer.key)));
            }
        }
    }

    fn import_key(&mut self, path: &Path) -> Banner {
        let fail = |text: String| Banner { good: false, text };
        let base = key_name_from(path);
        let name = (1..100)
            .map(|i| {
                if i == 1 {
                    base.clone()
                } else {
                    format!("{base}-{i}")
                }
            })
            .find(|n| keys::name_is_free(&self.store, n).is_ok())
            .unwrap_or(base);
        // Read it first, to refuse a file that is no key or a key already here.
        let header = match std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| {
                quitlock_core::keyfile::Header::parse(&bytes).map_err(|e| e.to_string())
            }) {
            Ok(header) => header,
            Err(e) => return fail(format!("Not imported: {}: {e}", path.display())),
        };
        if let Ok(Some(existing)) = keys::find(&self.store, &header.public_key) {
            return fail(format!(
                "That key is on this computer already, as '{}'.",
                existing.name
            ));
        }
        match self.store.import(&name, path) {
            Ok(entry) => {
                self.reload_keys();
                Banner {
                    good: true,
                    text: format!(
                        "Imported the key as '{}' ({}). It keeps its PIN or password.",
                        entry.name,
                        quitlock_core::inspect::fingerprint(&entry.public_key)
                    ),
                }
            }
            Err(e) => fail(format!("Not imported: {e}")),
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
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
        let banner = match use_ {
            FileUse::Save { bytes, note } => Some(match jobs::save(path, &bytes) {
                Ok(()) => Banner {
                    good: true,
                    text: match note {
                        Some(note) => format!("Saved {}. {note}", path.display()),
                        None => format!("Saved {}.", path.display()),
                    },
                },
                Err(e) => Banner {
                    good: false,
                    text: format!("Not saved: {e}"),
                },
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
            FileUse::Open(Opening::BundleToSign) => self.approvals.load_file(&self.store, path),
            FileUse::Open(Opening::BundleToSend) => {
                self.approvals.load_send_file(&self.store, path)
            }
            FileUse::Open(Opening::Apk) => {
                self.setup.apk_chosen(path.to_path_buf());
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

    fn top_bar(&mut self, ui: &mut egui::Ui) -> Option<Intent> {
        let p = theme::palette(ui.ctx());
        let mut intent = None;
        ui.horizontal(|ui| {
            let (dot, text, color) = match &self.conn {
                Conn::Connected(via) => ("⚫", format!("Connected over {via}"), p.armed),
                Conn::Connecting(Some(w)) => ("○", w.clone(), p.unarmed),
                Conn::Connecting(None) => ("○", "Looking for the phone…".into(), p.unarmed),
                Conn::Lost(why) => ("○", format!("Not connected: {why}"), p.unarmed),
                Conn::Idle if self.held => ("○", "Setup is using the phone".into(), p.idle),
                Conn::Idle => ("○", "Not connected".into(), p.idle),
            };
            ui.label(RichText::new(dot).color(color).size(16.0));
            ui.add(egui::Label::new(RichText::new(text).color(color)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if self.held {
                    return;
                }
                match self.conn {
                    Conn::Connected(_) => {
                        if ui
                            .add(egui::Button::new("Disconnect").min_size(Vec2::new(0.0, 36.0)).corner_radius(CornerRadius::same(8)))
                            .on_hover_text("Lets go of the phone, so the quitlock command or another program can use it.")
                            .clicked()
                        {
                            intent = Some(Intent::Disconnect);
                        }
                        if theme::secondary(ui, "⟳ Refresh", true) {
                            intent = Some(Intent::Refresh);
                        }
                    }
                    Conn::Connecting(_) | Conn::Lost(_) => {
                        ui.spinner();
                        if theme::secondary(ui, "Stop", true) {
                            intent = Some(Intent::Disconnect);
                        }
                    }
                    Conn::Idle => {
                        if theme::primary(ui, "Connect to phone", true) {
                            intent = Some(Intent::Connect);
                        }
                    }
                }
            });
        });
        intent
    }

    fn rail(&mut self, ui: &mut egui::Ui) {
        let p = theme::palette(ui.ctx());
        ui.add_space(14.0);
        ui.horizontal(|ui| {
            ui.add_space(6.0);
            ui.add(
                egui::Image::new(egui::include_image!("../assets/icon-64.png"))
                    .fit_to_exact_size(Vec2::splat(30.0))
                    .corner_radius(7),
            );
            ui.label(RichText::new("QuitLock").size(19.0).strong());
        });
        ui.add_space(18.0);
        let waiting = self
            .snap
            .as_ref()
            .is_some_and(|s| s.status.waiting.is_some());
        let partner_wanted = self.snap.as_ref().is_some_and(|s| s.hello.partner_ready);
        for (page, icon, name) in PAGES {
            let selected = self.page == page;
            let fill = if selected {
                p.accent.gamma_multiply(0.16)
            } else {
                Color32::TRANSPARENT
            };
            let text_color = if selected { p.accent } else { p.text };
            let flagged =
                (page == Page::Approvals && waiting) || (page == Page::People && partner_wanted);
            let label = if flagged {
                format!("{icon}   {name}  •")
            } else {
                format!("{icon}   {name}")
            };
            let button = egui::Button::new(RichText::new(label).color(text_color).size(15.0))
                .fill(fill)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8))
                .min_size(Vec2::new(ui.available_width(), 38.0));
            if ui
                .add(button.wrap_mode(egui::TextWrapMode::Truncate))
                .clicked()
            {
                self.page = page;
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(10.0);
            theme::muted(ui, format!("Version {}", env!("CARGO_PKG_VERSION")));
        });
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui_extras_install(&ctx);
        self.take_updates();
        let p = theme::palette(&ctx);
        let mut intents = Vec::new();

        egui::Panel::left("rail")
            .exact_size(190.0)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.outline))
                    .inner_margin(Margin::symmetric(10, 6)),
            )
            .show(ui, |ui| self.rail(ui));

        egui::Panel::top("connection")
            .frame(
                Frame::new()
                    .fill(p.surface)
                    .stroke(Stroke::new(1.0, p.outline))
                    .inner_margin(Margin::symmetric(18, 10)),
            )
            .show(ui, |ui| {
                if let Some(intent) = self.top_bar(ui) {
                    intents.push(intent);
                }
            });

        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(p.bg)
                    .inner_margin(Margin::symmetric(24, 18)),
            )
            .show(ui, |ui| {
                if let Some(banner) = &self.banner {
                    let (fg, bg) = if banner.good {
                        (p.armed, p.armed_soft)
                    } else {
                        (p.danger, p.danger_soft)
                    };
                    let mut close = false;
                    theme::notice(ui, fg, bg, |ui| {
                        ui.horizontal(|ui| {
                            ui.add(egui::Label::new(RichText::new(&banner.text).color(fg)).wrap());
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                                close = ui.small_button("×").clicked();
                            });
                        });
                    });
                    if close {
                        self.banner = None;
                    }
                    ui.add_space(10.0);
                }
                let shared = Shared {
                    snap: self.snap.as_deref(),
                    conn: &self.conn,
                    keys: &self.keys,
                    busy: !self.jobs.is_empty(),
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

/// Image loading for the logo (PNG bytes built into the program).
fn egui_extras_install(ctx: &egui::Context) {
    if !ctx.is_loader_installed(PngLoader::ID) {
        ctx.add_image_loader(std::sync::Arc::new(PngLoader::default()));
    }
}

/// Decodes the PNG files built into the program.
#[derive(Default)]
struct PngLoader {
    cache: std::sync::Mutex<HashMap<String, std::sync::Arc<egui::ColorImage>>>,
}

impl PngLoader {
    const ID: &'static str = "quitlock::png";
}

impl egui::load::ImageLoader for PngLoader {
    fn id(&self) -> &str {
        Self::ID
    }

    fn load(
        &self,
        ctx: &egui::Context,
        uri: &str,
        _: egui::SizeHint,
    ) -> egui::load::ImageLoadResult {
        let mut cache = self.cache.lock().expect("not poisoned");
        if let Some(image) = cache.get(uri) {
            return Ok(egui::load::ImagePoll::Ready {
                image: image.clone(),
            });
        }
        let Ok(egui::load::BytesPoll::Ready { bytes, .. }) = ctx.try_load_bytes(uri) else {
            return Err(egui::load::LoadError::NotSupported);
        };
        let decoded = image::load_from_memory(&bytes)
            .map_err(|e| egui::load::LoadError::Loading(e.to_string()))?
            .to_rgba8();
        let size = [decoded.width() as usize, decoded.height() as usize];
        let image = std::sync::Arc::new(egui::ColorImage::from_rgba_unmultiplied(
            size,
            decoded.as_raw(),
        ));
        cache.insert(uri.to_string(), image.clone());
        Ok(egui::load::ImagePoll::Ready { image })
    }

    fn forget(&self, uri: &str) {
        self.cache.lock().expect("not poisoned").remove(uri);
    }

    fn forget_all(&self) {
        self.cache.lock().expect("not poisoned").clear();
    }

    fn byte_size(&self) -> usize {
        0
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
#[path = "app_tests.rs"]
mod tests;

//! The window: a rail of pages, the connection at the top, and the work
//! the pages ask for (signing, sending, files).

use std::collections::HashMap;
use std::path::PathBuf;

use eframe::egui::{self, Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use quitlock_core::config::Config;
use quitlock_core::keys;
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::link::{Reach, Transport, Via};
use quitlock_core::watch::{Snapshot, Update, Watch};

use crate::dialogs::{FileAnswer, FilePicker, KeyAnswer, KeyDialog};
use crate::jobs::{self, Answer};
use crate::{approvals, history, phone, settings, setup, theme};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Phone,
    Settings,
    Approvals,
    History,
    Setup,
}

const PAGES: [(Page, &str, &str); 5] = [
    (Page::Phone, "📱", "Phone"),
    (Page::Settings, "⚙", "Settings"),
    (Page::Approvals, "✔", "Approvals"),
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
    },
    /// Read the change waiting for approval.
    ReadWaiting,
    /// Approve the waiting change with the partner key.
    Approve {
        bytes: Vec<u8>,
        key: Entry,
    },
    /// Sign a bundle file as the partner, then save it.
    SignFile {
        bytes: Vec<u8>,
        key: Entry,
        name: String,
    },
    /// Choose a file to open.
    Open(Opening),
    /// Choose where to save these bytes.
    Save {
        purpose: String,
        name: String,
        bytes: Vec<u8>,
    },
    /// Unlock a key to set the phone up with.
    UnlockForSetup {
        key: Entry,
    },
    /// Leave the phone alone while setup uses adb, or take it back.
    Hold(bool),
}

/// What an opened file is for.
#[derive(Clone, Copy)]
pub enum Opening {
    Config,
    BundleToSign,
    Apk,
}

/// What an unlocked key is for.
enum KeyUse {
    SendConfig(Config),
    Approve(Vec<u8>),
    SignFile(Vec<u8>, String),
    Setup,
}

/// What a chosen file is for.
enum FileUse {
    Open(Opening),
    Save(Vec<u8>),
}

/// What a running job is for.
enum JobKind {
    Send,
    Waiting,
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
    history: history::Page,
    setup: setup::Page,
    key_dialog: Option<(KeyDialog, KeyUse)>,
    file_picker: Option<(FilePicker, FileUse)>,
    jobs: HashMap<u64, JobKind>,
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

impl App {
    pub fn new(ctx: &egui::Context, start: Option<Page>) -> App {
        theme::install(ctx);
        let store = KeyStore::at(KeyStore::default_dir().unwrap_or_else(|_| PathBuf::from(".")));
        let wake = ctx.clone();
        let keys = store.list().unwrap_or_default();
        App {
            watch: Watch::start(reach(), false, move || wake.request_repaint()),
            conn: Conn::Idle,
            snap: None,
            page: start.unwrap_or(if keys.is_empty() {
                Page::Setup
            } else {
                Page::Phone
            }),
            banner: None,
            phone: phone::Page,
            settings: settings::Page::default(),
            approvals: approvals::Page::default(),
            history: history::Page::default(),
            setup: setup::Page::new(&store),
            key_dialog: None,
            file_picker: None,
            jobs: HashMap::new(),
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
                Update::Done { id, answer } => self.answer(id, answer),
                Update::NotRun { id, why } => {
                    self.jobs.remove(&id);
                    self.banner = Some(Banner {
                        good: false,
                        text: format!("Nothing was sent: {why}. Connect first."),
                    });
                }
            }
        }
    }

    fn answer(&mut self, id: u64, answer: Answer) {
        let kind = self.jobs.remove(&id);
        match (kind, answer) {
            (_, Answer::Sent(Ok(sent))) => {
                self.banner = Some(Banner {
                    good: true,
                    text: sent.text,
                });
                self.settings.sent();
                self.approvals.sent();
                if let Some((name, bytes)) = sent.partner_copy {
                    self.file_picker = Some((
                        FilePicker::save(
                            "Save a copy for your partner to approve",
                            &name.display().to_string(),
                            &["qlb"],
                        ),
                        FileUse::Save(bytes),
                    ));
                }
                self.watch.refresh();
            }
            (_, Answer::Sent(Err(why))) => {
                self.banner = Some(Banner {
                    good: false,
                    text: format!("Not done: {why}"),
                })
            }
            (_, Answer::Waiting(result)) => self.approvals.waiting_read(result),
        }
    }

    fn run(
        &mut self,
        kind: JobKind,
        job: impl FnOnce(&mut quitlock_core::link::Link) -> Answer + Send + 'static,
    ) {
        let id = self.watch.run(job);
        self.jobs.insert(id, kind);
    }

    fn reload_keys(&mut self) {
        self.keys = self.store.list().unwrap_or_default();
    }

    fn handle(&mut self, intent: Intent) {
        match intent {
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
            } => {
                self.run(JobKind::Send, move |link| {
                    jobs::send_config(link, None, config)
                });
            }
            Intent::SendConfig {
                config,
                draft: false,
            } => {
                let owners = self
                    .snap
                    .as_ref()
                    .map(|s| s.status.owner_keys.clone())
                    .unwrap_or_default();
                let mine: Vec<Entry> = self
                    .keys
                    .iter()
                    .filter(|e| owners.contains(&e.public_key))
                    .cloned()
                    .collect();
                if mine.is_empty() {
                    self.banner = Some(Banner {
                        good: false,
                        text: "None of the phone's owner keys is on this computer, so nothing here can sign for it. Send it as a draft to approve on the phone, or import the key.".into(),
                    });
                    return;
                }
                let explain = "Your key signs the new settings; the phone checks the signature before it changes anything.".to_string();
                self.key_dialog = Some((
                    KeyDialog::new(&self.store, mine, "Sign the new settings", explain),
                    KeyUse::SendConfig(config),
                ));
            }
            Intent::ReadWaiting => {
                let local = keys::local_keys(&self.store).unwrap_or_default();
                self.run(JobKind::Waiting, move |link| {
                    jobs::read_waiting(link, local)
                });
            }
            Intent::Approve { bytes, key } => {
                self.key_dialog = Some((
                    KeyDialog::new(
                        &self.store,
                        vec![key],
                        "Approve as the partner",
                        "Approving adds your signature. It does not skip the phone's delay: the change can still be cancelled on the phone.".into(),
                    ),
                    KeyUse::Approve(bytes),
                ));
            }
            Intent::SignFile { bytes, key, name } => {
                self.key_dialog = Some((
                    KeyDialog::new(
                        &self.store,
                        vec![key],
                        "Approve this file",
                        "Your signature is added to the file; send it back to the owner, who sends it to the phone.".into(),
                    ),
                    KeyUse::SignFile(bytes, name),
                ));
            }
            Intent::Open(opening) => {
                let (purpose, ext): (&str, &[&'static str]) = match opening {
                    Opening::Config => ("Open a settings file", &["toml"]),
                    Opening::BundleToSign => ("Open a change to approve", &["qlb"]),
                    Opening::Apk => ("Choose the QuitLock APK", &["apk"]),
                };
                self.file_picker = Some((FilePicker::open(purpose, ext), FileUse::Open(opening)));
            }
            Intent::Save {
                purpose,
                name,
                bytes,
            } => {
                self.file_picker =
                    Some((FilePicker::save(&purpose, &name, &[]), FileUse::Save(bytes)));
            }
            Intent::UnlockForSetup { key } => {
                self.key_dialog = Some((
                    KeyDialog::new(
                        &self.store,
                        vec![key],
                        "Unlock your key",
                        "Your key signs the enrolment that makes it the phone's owner key.".into(),
                    ),
                    KeyUse::Setup,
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
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if let Some((dialog, _)) = &mut self.key_dialog {
            if let Some(answer) = dialog.show(ctx) {
                let (_, use_) = self.key_dialog.take().expect("shown above");
                if let KeyAnswer::Unlocked(signer) = answer {
                    let signer = *signer;
                    match use_ {
                        KeyUse::SendConfig(config) => {
                            self.run(JobKind::Send, move |link| {
                                jobs::send_config(link, Some(signer), config)
                            });
                        }
                        KeyUse::Approve(bytes) => {
                            let local = keys::local_keys(&self.store).unwrap_or_default();
                            self.run(JobKind::Send, move |link| {
                                jobs::approve(link, signer, bytes, local)
                            });
                        }
                        KeyUse::SignFile(bytes, name) => {
                            match quitlock_core::bundle::add_signature(&bytes, &signer.key) {
                                Ok(signed) => {
                                    self.file_picker = Some((
                                        FilePicker::save(
                                            "Save the approved change",
                                            &name,
                                            &["qlb"],
                                        ),
                                        FileUse::Save(signed),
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
                        KeyUse::Setup => self.setup.unlocked(ctx, signer),
                    }
                }
            }
        }
        if let Some((picker, _)) = &mut self.file_picker {
            if let Some(answer) = picker.show(ctx) {
                let (_, use_) = self.file_picker.take().expect("shown above");
                if let FileAnswer::Chosen(path) = answer {
                    match use_ {
                        FileUse::Save(bytes) => {
                            self.banner = Some(match jobs::save(&path, &bytes) {
                                Ok(()) => Banner {
                                    good: true,
                                    text: format!("Saved {}.", path.display()),
                                },
                                Err(e) => Banner {
                                    good: false,
                                    text: format!("Not saved: {e}"),
                                },
                            });
                        }
                        FileUse::Open(Opening::Config) => {
                            if let Some(b) = self.settings.load_file(&path) {
                                self.banner = Some(b);
                            }
                        }
                        FileUse::Open(Opening::BundleToSign) => {
                            if let Some(b) = self.approvals.load_file(&self.store, &path) {
                                self.banner = Some(b);
                            }
                        }
                        FileUse::Open(Opening::Apk) => self.setup.apk_chosen(path),
                    }
                }
            }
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
                        if theme::secondary(ui, "Disconnect", true) {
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
        for (page, icon, name) in PAGES {
            let selected = self.page == page;
            let fill = if selected {
                p.accent.gamma_multiply(0.16)
            } else {
                Color32::TRANSPARENT
            };
            let text_color = if selected { p.accent } else { p.text };
            let label = if page == Page::Approvals && waiting {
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
                    Page::History => self.history.ui(ui, &shared),
                    Page::Setup => self.setup.ui(ui, &shared),
                };
                intents.extend(page_intents);
            });

        for intent in intents {
            self.handle(intent);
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

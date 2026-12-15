//! Dialogs: a key's PIN or password, and choosing a file.

use std::path::{Path, PathBuf};

use eframe::egui::{self, Id, Key, Modal, RichText, ScrollArea, TextEdit};
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::{Entry, KeyStore};
use quitlock_core::phone_secret::Hashed;
use zeroize::Zeroizing;

/// A PIN or password hashed for the phone, or why the phone could not take it.
pub type PhoneHash = Result<Hashed, String>;

/// What unlocking gives: the key and, when asked, its PIN or password hashed
/// for the phone; or whether the PIN or password was wrong, and the error.
type Unlocking = Result<(Signer, Option<PhoneHash>), (bool, String)>;

use crate::task::Task;
use crate::theme;

/// What happened to the key dialog this frame.
pub enum KeyAnswer {
    /// With the PIN or password hashed for the phone, when [KeyDialog::hashing_for_phone] asked.
    Unlocked(Box<Signer>, Option<PhoneHash>),
    Cancelled,
}

/// Asks which key to sign with (when there is a choice) and its PIN or
/// password, then unlocks it on another thread. The typed secret is wiped
/// as soon as it has been used.
pub struct KeyDialog {
    pub title: String,
    /// What signing does, in a sentence or two; shown above the field.
    pub explain: String,
    /// The button's words.
    verb: String,
    keys: Vec<Entry>,
    chosen: usize,
    secret: Zeroizing<String>,
    store: KeyStore,
    working: Option<Task<Unlocking>>,
    error: Option<String>,
    tries: usize,
    /// Also hash the PIN or password for the phone, while it is at hand.
    for_phone: bool,
}

impl KeyDialog {
    /// `keys`: those that may sign this; the first is chosen.
    pub fn new(store: &KeyStore, keys: Vec<Entry>, title: &str, explain: String) -> KeyDialog {
        KeyDialog {
            title: title.into(),
            explain,
            verb: "Unlock and sign".into(),
            keys,
            chosen: 0,
            secret: Zeroizing::new(String::new()),
            store: KeyStore::at(store.dir()),
            working: None,
            error: None,
            tries: 0,
            for_phone: false,
        }
    }

    /// Also hash the PIN or password that unlocks the key, as the phone PIN
    /// or password (`phone_secret`), before it is wiped.
    pub fn hashing_for_phone(mut self) -> KeyDialog {
        self.for_phone = true;
        self
    }

    /// The button says this instead of "Unlock and sign".
    pub fn verb(mut self, verb: &str) -> KeyDialog {
        self.verb = verb.into();
        self
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<KeyAnswer> {
        if let Some(task) = &self.working
            && let Some(result) = task.poll()
        {
            self.working = None;
            match result {
                Ok((signer, hashed)) => return Some(KeyAnswer::Unlocked(Box::new(signer), hashed)),
                Err((wrong, message)) => {
                    self.tries += 1;
                    if wrong && self.tries < keys::TRIES {
                        self.error = Some("Wrong PIN or password. Try again.".into());
                    } else {
                        self.error = Some(message);
                    }
                }
            }
        }
        let mut answer = None;
        let busy = self.working.is_some();
        let modal = Modal::new(Id::unique("key-dialog")).show(ctx, |ui| {
            ui.set_width(440.0);
            theme::title(ui, &self.title);
            ui.add_space(4.0);
            ui.label(&self.explain);
            ui.add_space(8.0);
            if self.keys.len() > 1 {
                egui::ComboBox::from_id_salt("key-choice")
                    .width(360.0)
                    .selected_text(keys::label(&self.keys[self.chosen]))
                    .show_ui(ui, |ui| {
                        for (i, entry) in self.keys.iter().enumerate() {
                            ui.selectable_value(&mut self.chosen, i, keys::label(entry));
                        }
                    });
            } else if let Some(entry) = self.keys.first() {
                theme::field(ui, "Key", keys::label(entry));
            }
            ui.add_space(4.0);
            let label = ui.label("PIN or password of this key");
            let field = ui
                .add_enabled(
                    !busy,
                    TextEdit::singleline(&mut *self.secret)
                        .password(true)
                        .desired_width(f32::INFINITY),
                )
                .labelled_by(label.id);
            theme::forget_undo(ui, field.id);
            if !busy && self.working.is_none() && self.error.is_none() && self.tries == 0 {
                field.request_focus();
            }
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if let Some(error) = &self.error {
                let p = theme::palette(ui.ctx());
                ui.label(RichText::new(error).color(p.danger));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ready = !busy && !self.secret.is_empty() && self.tries < keys::TRIES;
                if theme::primary(ui, if busy { "Unlocking…" } else { &self.verb }, ready)
                    || (enter && ready)
                {
                    self.start(ui.ctx());
                }
                if theme::secondary(ui, "Cancel", !busy) {
                    answer = Some(KeyAnswer::Cancelled);
                }
                if busy {
                    ui.spinner();
                }
            });
        });
        if modal.should_close() && !busy && answer.is_none() {
            answer = Some(KeyAnswer::Cancelled);
        }
        answer
    }

    fn start(&mut self, ctx: &egui::Context) {
        let Some(entry) = self.keys.get(self.chosen).cloned() else {
            return;
        };
        // The secret moves to the thread and is wiped there after use.
        let secret = std::mem::replace(&mut self.secret, Zeroizing::new(String::new()));
        let store = KeyStore::at(self.store.dir());
        self.error = None;
        let for_phone = self.for_phone;
        self.working = Some(Task::spawn(ctx, move || {
            match keys::unlock(&store, &entry.name, secret.as_bytes()) {
                Ok(key) => Ok((
                    Signer { entry, key },
                    for_phone.then(|| Hashed::of(&secret)),
                )),
                Err(e) => Err((keys::is_wrong_secret(&e), e.to_string())),
            }
        }));
    }
}

/// Opening or saving a file: a small browser in the window, so no system
/// dialog library is needed.
pub struct FilePicker {
    pub purpose: String,
    save: bool,
    dir: PathBuf,
    /// The folder as typed, to go to on Enter.
    typed: String,
    name: String,
    /// Extensions shown (without the dot); empty: all files.
    extensions: Vec<&'static str>,
    entries: Vec<(String, bool)>,
    error: Option<String>,
}

pub enum FileAnswer {
    Chosen(PathBuf),
    Cancelled,
}

impl FilePicker {
    pub fn open(purpose: &str, extensions: &[&'static str]) -> FilePicker {
        FilePicker::new(purpose, false, String::new(), extensions)
    }

    pub fn save(purpose: &str, name: &str, extensions: &[&'static str]) -> FilePicker {
        FilePicker::new(purpose, true, name.into(), extensions)
    }

    fn new(purpose: &str, save: bool, name: String, extensions: &[&'static str]) -> FilePicker {
        let dir = home();
        let mut picker = FilePicker {
            purpose: purpose.into(),
            save,
            typed: dir.display().to_string(),
            dir,
            name,
            extensions: extensions.to_vec(),
            entries: Vec::new(),
            error: None,
        };
        picker.read();
        picker
    }

    fn read(&mut self) {
        self.entries.clear();
        self.error = None;
        match std::fs::read_dir(&self.dir) {
            Ok(list) => {
                for entry in list.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with('.') {
                        continue;
                    }
                    let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    let shown = is_dir
                        || self.extensions.is_empty()
                        || self.extensions.iter().any(|ext| {
                            Path::new(&name)
                                .extension()
                                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
                        });
                    if shown {
                        self.entries.push((name, is_dir));
                    }
                }
                self.entries.sort_by(|a, b| {
                    b.1.cmp(&a.1)
                        .then(a.0.to_lowercase().cmp(&b.0.to_lowercase()))
                });
            }
            Err(e) => self.error = Some(format!("{}: {e}", self.dir.display())),
        }
    }

    fn go(&mut self, dir: PathBuf) {
        self.typed = dir.display().to_string();
        self.dir = dir;
        self.read();
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<FileAnswer> {
        let mut answer = None;
        let modal = Modal::new(Id::unique("file-picker")).show(ctx, |ui| {
            ui.set_width(560.0);
            theme::title(ui, &self.purpose);
            ui.horizontal(|ui| {
                if ui.button("⬆ Up").clicked()
                    && let Some(parent) = self.dir.parent()
                {
                    self.go(parent.to_path_buf());
                }
                if ui.button("🏠 Home").clicked() {
                    self.go(home());
                }
                if let Ok(here) = std::env::current_dir()
                    && ui.button("Working folder").clicked()
                {
                    self.go(here);
                }
                for drive in drives() {
                    if ui.button(drive.display().to_string()).clicked() {
                        self.go(drive);
                    }
                }
            });
            let folder = ui.label("Folder");
            let typed = ui
                .add(
                    TextEdit::singleline(&mut self.typed)
                        .desired_width(f32::INFINITY)
                        .id_salt("picker-folder"),
                )
                .labelled_by(folder.id);
            if typed.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                let dir = PathBuf::from(self.typed.trim());
                if dir.is_dir() {
                    self.go(dir);
                } else {
                    self.error = Some(format!("{} is not a folder.", dir.display()));
                }
            }
            let mut open = None;
            let mut pick = None;
            egui::Frame::new()
                .stroke(egui::Stroke::new(1.0, theme::palette(ui.ctx()).outline))
                .corner_radius(8)
                .inner_margin(6)
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .max_height(300.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for (name, is_dir) in &self.entries {
                                let label = if *is_dir {
                                    format!("📁 {name}")
                                } else {
                                    format!("📄 {name}")
                                };
                                let row =
                                    ui.selectable_label(!*is_dir && self.name == *name, label);
                                if row.clicked() {
                                    if *is_dir {
                                        open = Some(self.dir.join(name));
                                    } else {
                                        self.name = name.clone();
                                    }
                                }
                                if row.double_clicked() && !*is_dir {
                                    pick = Some(self.dir.join(name));
                                }
                            }
                            if self.entries.is_empty() {
                                theme::muted(ui, "Nothing here.");
                            }
                        });
                });
            if let Some(dir) = open {
                self.go(dir);
            }
            ui.horizontal(|ui| {
                let label = ui.label("File name");
                ui.add(TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY))
                    .labelled_by(label.id);
            });
            if let Some(error) = &self.error {
                ui.label(RichText::new(error).color(theme::palette(ui.ctx()).danger));
            }
            ui.horizontal(|ui| {
                let ready = !self.name.trim().is_empty();
                let verb = if self.save { "Save" } else { "Open" };
                if theme::primary(ui, verb, ready) {
                    pick = Some(self.dir.join(self.name.trim()));
                }
                if theme::secondary(ui, "Cancel", true) {
                    answer = Some(FileAnswer::Cancelled);
                }
            });
            if let Some(path) = pick {
                if self.save && path.exists() {
                    self.error = Some(format!(
                        "{} exists already; choose another name.",
                        path.display()
                    ));
                } else if !self.save && !path.is_file() {
                    self.error = Some(format!("{} is not a file.", path.display()));
                } else {
                    answer = Some(FileAnswer::Chosen(path));
                }
            }
        });
        if modal.should_close() && answer.is_none() {
            answer = Some(FileAnswer::Cancelled);
        }
        answer
    }
}

/// The drives there are, on Windows; elsewhere, none (the root is "Up").
/// Asked of Windows, not of each drive: this runs every frame, and looking
/// at a mapped drive that is offline, or an empty card reader, can take seconds.
#[cfg(windows)]
fn drives() -> Vec<PathBuf> {
    // SAFETY: takes nothing, returns a bit mask.
    let mask = unsafe { windows_sys::Win32::Storage::FileSystem::GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
        .collect()
}

#[cfg(not(windows))]
fn drives() -> Vec<PathBuf> {
    Vec::new()
}

fn home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

/// A confirmation with a sentence and two buttons. Some(true): go ahead.
pub fn confirm(ctx: &egui::Context, id: &str, title: &str, text: &str, yes: &str) -> Option<bool> {
    confirm_or(ctx, id, title, text, yes, None).map(|c| c == Choice::Yes)
}

/// The answer to [`confirm_or`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Yes,
    /// The second way to go on.
    Other,
    No,
}

/// Like [`confirm`], with a second way to go on when `other` names one.
pub fn confirm_or(
    ctx: &egui::Context,
    id: &str,
    title: &str,
    text: &str,
    yes: &str,
    other: Option<&str>,
) -> Option<Choice> {
    let mut answer = None;
    let modal = Modal::new(Id::unique(id)).show(ctx, |ui| {
        ui.set_width(460.0);
        theme::title(ui, title);
        ui.label(text);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if theme::primary(ui, yes, true) {
                answer = Some(Choice::Yes);
            }
            if let Some(other) = other
                && theme::secondary(ui, other, true)
            {
                answer = Some(Choice::Other);
            }
            if theme::secondary(ui, "Cancel", true) {
                answer = Some(Choice::No);
            }
        });
    });
    if modal.should_close() && answer.is_none() {
        answer = Some(Choice::No);
    }
    answer
}

/// The second button when a change could apply at once with enough partners.
pub const SAVE_FOR_PARTNERS: &str = "Save it for my partners to sign";

/// A key's recovery phrase, shown again. Returns true once closed.
pub fn show_phrase(ctx: &egui::Context, name: &str, words: &str) -> bool {
    let mut close = false;
    let modal = Modal::new(Id::unique("show-phrase")).show(ctx, |ui| {
        ui.set_width(620.0);
        theme::title(ui, &format!("Recovery phrase of '{name}'"));
        ui.label("Anyone who has these words can sign as you. Write them on paper or keep them in a password manager; close this when you are done.");
        ui.add_space(8.0);
        let list: Vec<&str> = words.split(' ').collect();
        crate::keymaker::phrase_grid(ui, &list);
        ui.add_space(10.0);
        close = theme::primary(ui, "Close", true);
    });
    close || modal.should_close()
}

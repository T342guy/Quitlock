//! Making a key, or restoring one from its recovery phrase: the name, the
//! PIN or password twice, then (for a new key) the recovery phrase shown and
//! three of its words checked. Used by Set up, People and joining as a
//! partner.

use eframe::egui::{self, RichText, TextEdit};
use quitlock_core::keys::{self, Signer};
use quitlock_core::keystore::KeyStore;
use quitlock_core::phone_secret::Hashed;
use quitlock_core::phrase;
use zeroize::Zeroizing;

use crate::dialogs::PhoneHash;
use crate::task::Task;
use crate::theme::{self, Weight};

/// A key made or restored, a new key's recovery phrase, and its PIN or
/// password hashed for the phone.
type MadeKey = Result<(Signer, Option<Zeroizing<String>>, PhoneHash), String>;

pub struct KeyMaker {
    store: KeyStore,
    restore: bool,
    pub name: String,
    secret: Zeroizing<String>,
    again: Zeroizing<String>,
    words: Zeroizing<String>,
    task: Option<Task<MadeKey>>,
    error: Option<String>,
    /// The key made, kept unlocked until its phrase is checked.
    made: Option<Signer>,
    /// A new key's recovery phrase, until its copy is checked.
    phrase: Option<Zeroizing<String>>,
    /// The PIN or password hashed for the phone, until it is taken.
    phone_secret: Option<PhoneHash>,
    positions: Vec<usize>,
    answers: [Zeroizing<String>; 3],
    wrong: bool,
}

impl KeyMaker {
    /// `restore`: from a recovery phrase; otherwise a new key.
    pub fn new(store: &KeyStore, restore: bool, name: &str) -> KeyMaker {
        KeyMaker {
            store: KeyStore::at(store.dir()),
            restore,
            name: free_name(store, name),
            secret: Zeroizing::new(String::new()),
            again: Zeroizing::new(String::new()),
            words: Zeroizing::new(String::new()),
            task: None,
            error: None,
            made: None,
            phrase: None,
            phone_secret: None,
            positions: Vec::new(),
            answers: Default::default(),
            wrong: false,
        }
    }

    /// The new key's PIN or password hashed for the phone, once made: setup
    /// sends it as the owner's phone PIN or password after enrolling.
    pub fn take_phone_secret(&mut self) -> Option<PhoneHash> {
        self.phone_secret.take()
    }

    pub fn restoring(&self) -> bool {
        self.restore
    }

    /// Making or checking is under way: the choice of what to do is fixed.
    pub fn started(&self) -> bool {
        self.task.is_some() || self.made.is_some()
    }

    /// Why the name cannot be used, if it cannot.
    fn name_problem(&self) -> Option<String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Some("Give it a name.".into());
        }
        if KeyStore::check_name(name).is_err() {
            return Some("Use 1 to 32 of: a-z 0-9 _ - (small letters only).".into());
        }
        keys::name_is_free(&self.store, name)
            .err()
            .map(|_| format!("There is already a key named '{name}' on this computer."))
    }

    /// Draw the form, or the recovery phrase to check. `action` labels the
    /// button that makes the key. Returns the key, unlocked, once it is made
    /// (and, for a new key, its phrase checked).
    pub fn ui(&mut self, ui: &mut egui::Ui, action: &str) -> Option<Signer> {
        self.poll();
        if let Some(words) = self.phrase.clone() {
            return self.check_ui(ui, &words);
        }
        if self.made.is_some() {
            // Restored: nothing to check.
            return self.made.take();
        }
        let p = theme::palette(ui.ctx());
        let busy = self.task.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Name");
                ui.add(
                    theme::line_edit(&mut self.name)
                        .desired_width(200.0)
                        .id_salt("key-name"),
                )
                .labelled_by(label.id);
            });
            if let Some(problem) = self.name_problem() {
                ui.label(RichText::new(problem).color(p.loosening.text));
            }
            if self.restore {
                let label = ui.label("Recovery phrase (24 words)");
                let field = ui
                    .add(
                        TextEdit::multiline(&mut *self.words)
                            .password(true)
                            .desired_rows(2)
                            .desired_width(f32::INFINITY)
                            .id_salt("key-words"),
                    )
                    .labelled_by(label.id);
                theme::forget_undo(ui, field.id);
            }
            ui.label("PIN or password for it on this computer");
            theme::muted(
                ui,
                "A password of at least 10 characters is best; a PIN needs at least 8 digits. Each key has its own.",
            );
            let field = ui.add(
                theme::line_edit(&mut self.secret)
                    .password(true)
                    .hint_text("PIN or password")
                    .desired_width(280.0)
                    .id_salt("key-secret"),
            );
            theme::forget_undo(ui, field.id);
            let field = ui.add(
                theme::line_edit(&mut self.again)
                    .password(true)
                    .hint_text("Again")
                    .desired_width(280.0)
                    .id_salt("key-again"),
            );
            theme::forget_undo(ui, field.id);
            match phrase::check_new(&self.secret) {
                _ if self.secret.is_empty() => {}
                Err(why) => {
                    ui.label(RichText::new(why).color(p.loosening.text));
                }
                Ok(phrase::Unlock::Pin) => {
                    ui.label(
                        RichText::new(phrase::PIN_WARNING.replace("\n  ", " ")).color(p.waiting.text),
                    );
                }
                Ok(phrase::Unlock::Password) => {}
            }
            if !self.again.is_empty() && *self.again != *self.secret {
                ui.label(RichText::new("The two differ.").color(p.loosening.text));
            }
        });
        if let Some(error) = &self.error {
            ui.label(RichText::new(error).color(p.loosening.text));
        }
        let ready = !busy
            && self.name_problem().is_none()
            && phrase::check_new(&self.secret).is_ok()
            && *self.secret == *self.again
            && (!self.restore || !self.words.trim().is_empty());
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if theme::primary(ui, action, ready) {
                self.start(ui.ctx());
            }
            if busy {
                theme::spinner(ui);
                theme::muted(ui, "Locking the key under your PIN or password…");
            }
        });
        None
    }

    fn poll(&mut self) {
        let Some(task) = &self.task else { return };
        let Some(result) = task.poll() else { return };
        self.task = None;
        match result {
            Ok((signer, phrase, phone_secret)) => {
                self.phone_secret = Some(phone_secret);
                if let Some(words) = phrase {
                    let count = words.split(' ').count();
                    self.positions = keys::check_positions(count).unwrap_or_default();
                    self.phrase = Some(words);
                }
                self.made = Some(signer);
            }
            Err(e) => self.error = Some(e),
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        let store = KeyStore::at(self.store.dir());
        let name = self.name.trim().to_string();
        // The secrets move to the thread and are wiped there after use.
        let secret = std::mem::replace(&mut self.secret, Zeroizing::new(String::new()));
        self.again = Zeroizing::new(String::new());
        let words = std::mem::replace(&mut self.words, Zeroizing::new(String::new()));
        let restore = self.restore;
        self.error = None;
        self.task = Some(Task::spawn(ctx, move || {
            (|| -> Result<(Signer, Option<Zeroizing<String>>, PhoneHash), quitlock_core::Error> {
                let (signer, words) = if restore {
                    let key = keys::from_phrase(&words)?;
                    let entry = keys::restore(&store, &name, &key, secret.as_bytes())?;
                    (Signer { entry, key }, None)
                } else {
                    let (entry, key) = keys::create(&store, &name, secret.as_bytes())?;
                    let words = phrase::of(&key);
                    (Signer { entry, key }, Some(words))
                };
                Ok((signer, words, Hashed::of(&secret)))
            })()
            .map_err(|e| e.to_string())
        }));
    }

    fn check_ui(&mut self, ui: &mut egui::Ui, words: &str) -> Option<Signer> {
        let p = theme::palette(ui.ctx());
        let list: Vec<&str> = words.split(' ').collect();
        ui.label(
            RichText::new("Write down your recovery phrase")
                .size(17.0)
                .semibold(),
        );
        theme::prose(
            ui,
            "These words are the key itself. With them, the key can be rebuilt on any computer, even if this one or its PIN or password is lost. Anyone who has them can sign as you: write them on paper or keep them in a password manager, never in a photo or a chat.",
        );
        ui.add_space(8.0);
        phrase_grid(ui, &list);
        ui.add_space(10.0);
        ui.label(
            RichText::new("Check your copy: type these words from what you wrote down.").semibold(),
        );
        let mut enter = false;
        for (n, position) in self.positions.iter().enumerate() {
            ui.horizontal(|ui| {
                let label = ui.add_sized(
                    [70.0, 20.0],
                    egui::Label::new(format!("Word {}", position + 1)),
                );
                let field = ui
                    .add(
                        theme::line_edit(&mut self.answers[n])
                            .desired_width(160.0)
                            .id_salt(("check-word", n)),
                    )
                    .labelled_by(label.id);
                theme::forget_undo(ui, field.id);
                enter |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            });
        }
        if self.wrong {
            ui.label(
                RichText::new("That does not match. Check your copy against the words above.")
                    .color(p.loosening.text),
            );
        }
        ui.add_space(8.0);
        let filled = self.answers[..self.positions.len()]
            .iter()
            .all(|a| !a.trim().is_empty());
        if theme::primary(ui, "My copy is right", filled) || (enter && filled) {
            let right = self
                .positions
                .iter()
                .enumerate()
                .all(|(n, pos)| keys::word_matches(&list, *pos, &self.answers[n]));
            if right {
                self.phrase = None;
                self.answers = Default::default();
                self.wrong = false;
                return self.made.take();
            }
            self.wrong = true;
        }
        None
    }
}

/// A name not yet taken: `name`, else `name-2`, `name-3`…
fn free_name(store: &KeyStore, name: &str) -> String {
    let taken = |n: &str| keys::name_is_free(store, n).is_err();
    if !taken(name) {
        return name.to_string();
    }
    (2..100)
        .map(|i| format!("{name}-{i}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| name.to_string())
}

/// The 24 words, numbered, in four rows of six.
pub fn phrase_grid(ui: &mut egui::Ui, words: &[&str]) {
    egui::Grid::new("phrase")
        .num_columns(6)
        .spacing([18.0, 8.0])
        .show(ui, |ui| {
            for (i, word) in words.iter().enumerate() {
                ui.label(
                    RichText::new(format!("{:>2}  {word}", i + 1))
                        .monospace()
                        .semibold(),
                );
                if i % 6 == 5 {
                    ui.end_row();
                }
            }
        });
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use std::time::{Duration, Instant};

    /// Step the window until `done` holds, giving background threads time.
    pub fn wait_until<S>(
        harness: &mut Harness<'_, S>,
        what: &str,
        done: impl Fn(&Harness<'_, S>) -> bool,
    ) {
        let start = Instant::now();
        while !done(harness) {
            assert!(
                start.elapsed() < Duration::from_secs(120),
                "timed out waiting for {what}"
            );
            std::thread::sleep(Duration::from_millis(20));
            harness.step();
        }
    }

    /// Put `text` in the text field that is the `n`th on screen, from the
    /// top, replacing what is there.
    pub fn type_into<S>(harness: &mut Harness<'_, S>, n: usize, text: &str) {
        let rect = {
            let mut fields: Vec<_> = harness
                .query_all_by_role(egui::accesskit::Role::TextInput)
                .chain(harness.query_all_by_role(egui::accesskit::Role::PasswordInput))
                .collect();
            fields.sort_by(|a, b| a.rect().top().total_cmp(&b.rect().top()));
            let field = &fields[n];
            field.focus();
            field.rect()
        };
        harness.step();
        harness.key_combination_modifiers(egui::Modifiers::COMMAND, &[egui::Key::A]);
        harness.step();
        let mut fields: Vec<_> = harness
            .query_all_by_role(egui::accesskit::Role::TextInput)
            .chain(harness.query_all_by_role(egui::accesskit::Role::PasswordInput))
            .collect();
        fields.retain(|f| f.rect() == rect);
        fields[0].type_text(text);
        // A fixed number of frames: a spinner or countdown never settles.
        harness.run_steps(4);
    }

    struct State {
        maker: KeyMaker,
        made: Option<Signer>,
    }

    fn harness(store: &KeyStore, restore: bool) -> Harness<'static, State> {
        // The app's fonts and look, as the window has them.
        Harness::builder()
            .with_size([800.0, 900.0])
            .with_context_setup(crate::theme::install)
            .build_ui_state(
                |ui, state: &mut State| {
                    if let Some(signer) = state.maker.ui(ui, "Make the key") {
                        state.made = Some(signer);
                    }
                },
                State {
                    maker: KeyMaker::new(store, restore, "my-key"),
                    made: None,
                },
            )
    }

    #[test]
    fn a_new_key_is_made_and_its_phrase_checked() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        let mut h = harness(&store, false);
        h.run();
        // The button waits for a good PIN or password, typed twice.
        type_into(&mut h, 1, "correct horse battery");
        type_into(&mut h, 2, "correct horse batterx");
        h.get_by_label("The two differ.");
        type_into(&mut h, 2, "correct horse battery");
        assert!(h.query_by_label("The two differ.").is_none());
        h.get_by_label("Make the key").click();
        wait_until(&mut h, "the phrase", |h| h.state().maker.phrase.is_some());
        h.run();
        h.get_by_label("Write down your recovery phrase");

        // A wrong word is refused; the key is not handed out yet.
        let words: Vec<String> = h
            .state()
            .maker
            .phrase
            .as_ref()
            .unwrap()
            .split(' ')
            .map(String::from)
            .collect();
        let positions = h.state().maker.positions.clone();
        assert_eq!(positions.len(), 3);
        for n in 0..3 {
            type_into(&mut h, n, "wrong");
        }
        h.get_by_label("My copy is right").click();
        h.run();
        h.get_by_label("That does not match. Check your copy against the words above.");
        assert!(h.state().made.is_none());

        // The right words: the key comes out, unlocked, and is in the store.
        for (n, pos) in positions.iter().enumerate() {
            type_into(&mut h, n, &words[*pos]);
        }
        h.get_by_label("My copy is right").click();
        h.run();
        let signer = h
            .state_mut()
            .made
            .take()
            .expect("the key, once its phrase is checked");
        assert_eq!(signer.entry.name, "my-key");
        let listed = store.list().unwrap();
        assert_eq!(listed, vec![signer.entry.clone()]);
        // It opens with the PIN or password typed, and not with another.
        let key = keys::unlock(&store, "my-key", b"correct horse battery").unwrap();
        assert_eq!(key.verifying_key().to_bytes(), signer.entry.public_key);
        assert!(keys::unlock(&store, "my-key", b"correct horse batterx").is_err());
        // The phrase shown is this key's.
        assert_eq!(
            keys::from_phrase(&words.join(" ")).unwrap().verifying_key(),
            key.verifying_key()
        );
    }

    #[test]
    fn a_key_is_restored_from_its_phrase() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        let original = quitlock_core::keyfile::generate().unwrap();
        let words = phrase::of(&original);
        let mut h = harness(&store, true);
        h.run();
        type_into(&mut h, 0, "restored");
        type_into(&mut h, 1, &words);
        type_into(&mut h, 2, "another good password");
        type_into(&mut h, 3, "another good password");
        h.get_by_label("Make the key").click();
        wait_until(&mut h, "the restored key", |h| {
            h.state().made.is_some() || h.state().maker.made.is_some()
        });
        h.run();
        let signer = h
            .state_mut()
            .made
            .take()
            .expect("restored, with no phrase to check");
        assert_eq!(signer.entry.name, "restored");
        assert_eq!(signer.entry.public_key, original.verifying_key().to_bytes());
    }

    #[test]
    fn a_taken_name_is_refused_before_anything_is_typed() {
        let dir = tempfile::tempdir().unwrap();
        let store = KeyStore::at(dir.path());
        keys::create(&store, "my-key", b"first password here").unwrap();
        let mut maker = KeyMaker::new(&store, false, "my-key");
        // The suggestion steps round it.
        assert_eq!(maker.name, "my-key-2");
        maker.name = "my-key".into();
        assert!(
            maker
                .name_problem()
                .unwrap()
                .contains("already a key named")
        );
        maker.name = "My Key".into();
        assert!(maker.name_problem().unwrap().contains("small letters"));
    }
}

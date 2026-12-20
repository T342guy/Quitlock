//! The Phone page's "QuitLock app" card: the version on the phone, and an
//! update from GitHub or from a file (docs/src/guide/desktop-app.md). The
//! APK is checked by the same planner as the CLI's ([`quitlock_core::update`])
//! before anything is signed, so a delay never ends in a refusal.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{self, RichText};
use quitlock_core::bundle::BundleType;
use quitlock_core::cjson::Value;
use quitlock_core::github;
use quitlock_core::release::{self, ApkSource, Progress as Fetching};
use quitlock_core::update::{self, Compared, Plan};
use quitlock_core::watch::Snapshot;

use crate::app::{Intent, Opening, Shared, Then};
use crate::dialogs::Choice;
use crate::jobs::Deliver;
use crate::task::{Progress, Task};
use crate::theme;

/// An update's APK: on its way, or read and checked against the phone.
#[derive(Default)]
pub struct Card {
    /// A download from GitHub, or a file being read.
    getting: Option<Task<Result<ApkSource, String>>>,
    progress: Option<Progress<String>>,
    /// What the download is doing, for display.
    doing: String,
    /// A file chosen, to read on the next frame.
    chosen: Option<PathBuf>,
    /// Checked and waiting for the person to confirm.
    ready: Option<Ready>,
    /// Why the last APK cannot be used.
    refused: Option<String>,
}

struct Ready {
    apk: Arc<Vec<u8>>,
    label: String,
    plan: Plan,
}

impl Card {
    /// An APK file was chosen in the file picker.
    pub fn file_chosen(&mut self, path: PathBuf) {
        self.chosen = Some(path);
    }

    /// A download or a file read is running.
    fn busy(&self) -> bool {
        self.getting.is_some()
    }

    /// A download or a file read is running, for the close guard. One that
    /// has finished but waits for the Phone page to be shown is taken in
    /// first, so it does not count.
    pub fn running(&mut self, ctx: &egui::Context, snap: Option<&Snapshot>) -> bool {
        if let Some(snap) = snap {
            self.poll(ctx, snap);
        }
        self.busy()
    }

    pub fn ui(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        snap: &Snapshot,
        intents: &mut Vec<Intent>,
    ) {
        self.poll(ui.ctx(), snap);
        let p = theme::palette(ui.ctx());
        let s = &snap.status;
        let mine = shared.owner_keys_here();
        let can_sign = !mine.is_empty() || s.owner_lock.is_some();
        theme::card(ui, |ui| {
            theme::title(ui, "QuitLock app");
            theme::field(
                ui,
                "On the phone",
                format!("{} ({} build)", snap.hello.app_version, snap.hello.build),
            );
            if snap.hello.build != "release" {
                theme::muted(
                    ui,
                    "A dev build cannot update itself. Reinstall it with `adb install -t -r` instead.",
                );
                return;
            }
            let refusal = if s.waiting.is_some() {
                Some(
                    "A change is waiting for approval on the phone: approve or cancel it there first.",
                )
            } else if s.pending.is_some() {
                Some(
                    "Another change is counting down: cancel it on the phone or let it finish first.",
                )
            } else if !can_sign {
                Some(
                    "None of the phone's owner keys is on this computer, and the phone has no owner PIN or password. Import your key (People) first.",
                )
            } else {
                None
            };
            if let Some(why) = refusal {
                ui.label(RichText::new(why).color(p.unarmed));
            }
            let ready = shared.connected() && !shared.busy && !self.busy() && refusal.is_none();
            ui.horizontal(|ui| {
                if theme::secondary(ui, "Update from GitHub…", ready) {
                    self.fetch(ui.ctx());
                }
                if theme::secondary(ui, "Update from a file…", ready) {
                    self.refused = None;
                    intents.push(Intent::Open(Opening::UpdateApk));
                }
            });
            if self.busy() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    theme::muted(ui, &self.doing);
                });
            }
            if let Some(why) = &self.refused {
                ui.add(egui::Label::new(RichText::new(why).color(p.danger)).wrap());
            }
        });
        self.confirm(ui.ctx(), shared, snap, intents);
    }

    fn fetch(&mut self, ctx: &egui::Context) {
        self.refused = None;
        self.doing = "Asking GitHub for the latest release…".into();
        let (reporter, progress) = Progress::channel(ctx);
        self.progress = Some(progress);
        self.getting = Some(Task::spawn(ctx, move || {
            release::fetch_from_github(github::DEFAULT_REPO, None, &mut |step| {
                // A pre-release is named in the confirmation, from the label.
                if !matches!(step, Fetching::PreRelease { .. }) {
                    reporter.send(step.text());
                }
            })
            .map_err(|e| e.to_string())
        }));
    }

    /// Take in what the download or file read produced, and check it.
    fn poll(&mut self, ctx: &egui::Context, snap: &Snapshot) {
        if let Some(path) = self.chosen.take() {
            self.doing = format!("Reading {}…", path.display());
            self.getting = Some(Task::spawn(ctx, move || {
                release::from_file(&path).map_err(|e| e.to_string())
            }));
        }
        if let Some(progress) = &self.progress
            && let Some(last) = progress.drain().pop()
        {
            self.doing = last;
        }
        let Some(result) = self.getting.as_ref().and_then(Task::poll) else {
            return;
        };
        self.getting = None;
        self.progress = None;
        let checked = result.and_then(|source| {
            let plan = update::plan(&source.apk, &snap.hello).map_err(|e| e.to_string())?;
            Ok(Ready {
                apk: Arc::new(source.apk),
                label: source.label,
                plan,
            })
        });
        match checked {
            Ok(ready) => self.ready = Some(ready),
            Err(why) => {
                tracing::info!(%why, "update APK refused");
                self.refused = Some(format!("This APK cannot update the phone: {why}"));
            }
        }
    }

    fn confirm(
        &mut self,
        ctx: &egui::Context,
        shared: &Shared,
        snap: &Snapshot,
        intents: &mut Vec<Intent>,
    ) {
        let Some(ready) = &self.ready else {
            return;
        };
        let s = &snap.status;
        let plan = &ready.plan;
        let delay = snap
            .config
            .as_ref()
            .map(|c| c.delay_text())
            .unwrap_or_else(|| "its delay".into());
        let mut text = format!("Version {}, from {}.", plan.versions(), ready.label);
        match plan.compared {
            Compared::Newer => {}
            Compared::Same => text.push_str(
                " The phone already has this version: sending it again changes nothing but restarts the app.",
            ),
            Compared::Unknown => text.push_str(
                " One of the two is not a release version number, so they cannot be compared. The phone still refuses an older one.",
            ),
        }
        if plan.facts.release_signed.is_none() {
            text.push_str(" This desktop app was built without the release certificate, so it cannot tell who signed the APK; the phone refuses one not signed like the app it has.");
        }
        // QuitLock 1.0.0-rc1 and earlier make an update wait on an armed
        // phone and ask the partners; later versions install it at once.
        let waits = s.armed() && plan.loosens;
        text.push_str(&if waits {
            format!(
                " The phone is armed, and its QuitLock {} makes an update wait out its delay ({delay}); it can be cancelled on the phone until then. Later versions install updates at once.",
                plan.phone_version
            )
        } else {
            " It installs at once and the app restarts.".to_string()
        });
        if plan.loosens && s.partnered() {
            text.push_str(" In partner mode your partners must approve it too.");
        }
        if shared.owner_keys_here().is_empty() {
            text.push_str(" None of the phone's owner keys is on this computer, so it is sent unsigned, to approve on the phone with your phone PIN or password.");
        }
        if plan.ahead_of_this_program {
            text.push_str(&format!(
                " This desktop app is version {}: update it too, from the same release.",
                env!("CARGO_PKG_VERSION")
            ));
        }
        let at_once = waits && matches!(s.rule_in_force(), Some(r) if r.at_once > 0);
        let other = at_once.then_some(crate::dialogs::SAVE_FOR_PARTNERS);
        let yes = if plan.compared == Compared::Same {
            "Send it again"
        } else {
            "Update"
        };
        let Some(choice) = crate::dialogs::confirm_or(
            ctx,
            "confirm-update",
            "Update QuitLock on the phone?",
            &text,
            yes,
            other,
        ) else {
            return;
        };
        let ready = self.ready.take().expect("shown above");
        if choice == Choice::No {
            return;
        }
        let deliver = Deliver {
            bundle_type: BundleType::Update,
            body: Value::object([
                (
                    "apk_sha256",
                    Value::string(hex::encode(ready.plan.facts.sha256)),
                ),
                ("apk_size", Value::Int(ready.apk.len() as u64)),
            ]),
            needs_partner: ready.plan.loosens && s.partnered(),
            save: choice == Choice::Other,
            apk: Some(ready.apk),
        };
        let mine = shared.owner_keys_here();
        intents.push(if mine.is_empty() {
            // Checked above: the phone has an owner PIN or password.
            Intent::Draft(deliver)
        } else {
            Intent::Unlock {
                keys: mine,
                title: "Sign the update".into(),
                explain: if waits {
                    "Your key signs the update; the phone checks it, the APK and its signer, then waits out its delay.".into()
                } else {
                    "Your key signs the update; the phone checks it, the APK and its signer, then installs it.".into()
                },
                then: Then::Deliver(deliver),
            }
        });
    }
}

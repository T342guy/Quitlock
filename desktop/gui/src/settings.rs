//! The Settings page: the phone's settings to edit, laid out as the phone's
//! own Protection tab, with a review of what tightens and what loosens.

use std::collections::BTreeSet;
use std::path::Path;

use eframe::egui::{self, RichText, ScrollArea};
use quitlock_core::change::{self, ConfigPlan};
use quitlock_core::config::{self, Config, POLICIES, TIERS};
use quitlock_core::status::{PhoneStatus, SuspendedApp};
use quitlock_core::watch::Snapshot;
use quitlock_core::{apps, dnscheck, files};

use crate::app::{Banner, Intent, Opening, Shared};
use crate::task::Task;
use crate::theme::{self, Weight};

/// One of the config's lists, as the editor shows it.
struct List {
    title: &'static str,
    explain: &'static str,
    hint: &'static str,
    packages: bool,
    field: fn(&mut Config) -> &mut BTreeSet<String>,
}

const LISTS: [List; 6] = [
    List {
        title: "Blocked apps",
        explain: "Suspended on the phone: they cannot be opened.",
        hint: "com.example.app",
        packages: true,
        field: |c| &mut c.app_blocklist,
    },
    List {
        title: "Allowed apps",
        explain: "These run whatever the install setting says, and even if they have a VPN.",
        hint: "com.example.app",
        packages: true,
        field: |c| &mut c.app_allowlist,
    },
    List {
        title: "Allowed browsers",
        explain: "Browsers QuitLock cannot manage (see Browsers in the guide) are suspended unless they are listed here.",
        hint: "com.example.browser",
        packages: true,
        field: |c| &mut c.browser_allowlist,
    },
    List {
        title: "Trusted app stores",
        explain: "With installs limited to trusted stores, apps can come only from these.",
        hint: "com.android.vending",
        packages: true,
        field: |c| &mut c.trusted_installers,
    },
    List {
        title: "Blocked sites",
        explain: "Blocked in Chrome. The DNS filter blocks for every app.",
        hint: "example.com",
        packages: false,
        field: |c| &mut c.url_blocklist,
    },
    List {
        title: "Allowed sites",
        explain: "Allowed in Chrome even when a blocked entry covers them. They cannot undo the DNS filter.",
        hint: "example.com",
        packages: false,
        field: |c| &mut c.url_allowlist,
    },
];

const POLICY_WORDS: [&str; 3] = [
    "Any app",
    "Only apps from trusted app stores",
    "Only apps on the allowlist",
];

/// Whether the DNS filter host answers, checked from this computer.
#[derive(Default)]
pub struct DnsCheck {
    host: String,
    running: Option<Task<Result<(), String>>>,
    result: Option<Result<(), String>>,
}

impl DnsCheck {
    pub fn start(&mut self, ctx: &egui::Context, host: &str) {
        self.host = host.to_string();
        self.result = None;
        let host = host.to_string();
        self.running = Some(Task::spawn(ctx, move || dnscheck::check(&host)));
    }

    pub fn poll(&mut self) {
        if let Some(task) = &self.running
            && let Some(result) = task.poll()
        {
            self.result = Some(result);
            self.running = None;
        }
    }

    /// The answer for `host`, if it has been checked.
    pub fn answer(&self, host: &str) -> Option<&Result<(), String>> {
        if self.host == host {
            self.result.as_ref()
        } else {
            None
        }
    }

    pub fn running(&self) -> bool {
        self.running.is_some()
    }
}

/// A DNS filter host's check, shown beside its field: a Check button, then
/// the answer. `failed` explains a host that does not answer.
fn check_ui(ui: &mut egui::Ui, check: &mut DnsCheck, host: &str, failed: &str) {
    let p = theme::palette(ui.ctx());
    if check.running() {
        theme::spinner(ui);
        theme::muted(ui, "checking…");
        return;
    }
    match check.answer(host) {
        Some(Ok(())) => {
            ui.label(RichText::new("✔ answers").color(p.held.text));
        }
        Some(Err(why)) => {
            ui.label(RichText::new(format!("✖ {why}")).color(p.loosening.text))
                .on_hover_text(failed);
        }
        None => {
            if theme::small(ui, "Check", true).clicked() {
                check.start(ui.ctx(), host);
            }
        }
    }
}

/// The editor itself, used by this page and by setup.
pub struct Editor {
    pub draft: Config,
    inputs: [String; 6],
    pub dns: DnsCheck,
    /// The fallback filter as typed; empty for none.
    fallback: String,
    fallback_dns: DnsCheck,
    /// Offer connecting over Wi-Fi: the phone can, or may once set up.
    offer_wifi: bool,
}

impl Editor {
    pub fn new(config: Config) -> Editor {
        Editor {
            fallback: config.dns_fallback.clone().unwrap_or_default(),
            draft: config,
            inputs: Default::default(),
            dns: DnsCheck::default(),
            fallback_dns: DnsCheck::default(),
            offer_wifi: false,
        }
    }

    /// Offer connecting over Wi-Fi ([`Self::offer_wifi`]).
    pub fn offering_wifi(mut self) -> Editor {
        self.offer_wifi = true;
        self
    }

    /// Everything to edit, with `after_main` after the main settings. Returns
    /// true when something changed.
    pub fn ui(&mut self, ui: &mut egui::Ui, after_main: impl FnOnce(&mut egui::Ui)) -> bool {
        self.dns.poll();
        self.fallback_dns.poll();
        let p = theme::palette(ui.ctx());
        let before = self.draft.clone();
        theme::island(ui, |ui| {
            theme::title(ui, "Main settings");
            ui.add_space(4.0);
            ui.label(RichText::new("Delay").semibold());
            theme::muted(
                ui,
                "How long anything that loosens protection waits once it is approved.",
            );
            theme::segments(
                ui,
                &mut self.draft.delay_tier,
                &TIERS.map(|(_, length)| length),
            );
            ui.add_space(8.0);
            let dns_label = ui.label(RichText::new("DNS filter").semibold());
            theme::muted(
                ui,
                "The phone's Private DNS host: it filters sites for every app (DNS over TLS).",
            );
            ui.horizontal(|ui| {
                let valid = config::host_is_valid(&self.draft.dns_host);
                ui.add(
                    theme::line_edit(&mut self.draft.dns_host)
                        .hint_text("family.example.com")
                        .desired_width(280.0),
                )
                .labelled_by(dns_label.id);
                if !valid {
                    ui.label(RichText::new("not a host name").color(p.loosening.text));
                } else {
                    check_ui(ui, &mut self.dns, &self.draft.dns_host.clone(), "The phone would refuse to arm with it, and an armed phone would have no working internet. (If this computer blocks port 853, the phone may still reach it.)");
                }
            });
            ui.add_space(8.0);
            let fallback_label = ui.label(RichText::new("Fallback DNS filter").semibold());
            theme::muted(
                ui,
                "Optional, from another provider: the phone uses it only while the DNS filter does not answer.",
            );
            ui.horizontal(|ui| {
                ui.add(
                    theme::line_edit(&mut self.fallback)
                        .hint_text("none")
                        .desired_width(280.0),
                )
                .labelled_by(fallback_label.id);
                let typed = self.fallback.trim();
                self.draft.dns_fallback = (!typed.is_empty()).then(|| typed.to_string());
                if let Some(problem) = self.draft.fallback_problem() {
                    ui.label(RichText::new(problem).color(p.loosening.text));
                } else if let Some(host) = self.draft.dns_fallback.clone() {
                    check_ui(ui, &mut self.fallback_dns, &host, "The phone would switch to it when the DNS filter does not answer, find that it does not answer either, and go back. (If this computer blocks port 853, the phone may still reach it.)");
                }
            });
            ui.add_space(8.0);
            ui.label(RichText::new("Installing apps").semibold());
            for (i, words) in POLICY_WORDS.iter().enumerate() {
                theme::radio(ui, &mut self.draft.install_policy, i, words)
                    .on_hover_text(POLICIES[i]);
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Chrome").semibold());
            theme::tick(ui, &mut self.draft.force_safesearch, "SafeSearch always on")
                .on_hover_text("Also blocks the search engines it cannot lock, in Chrome and the other supported browsers. To use one of them, add its address to the allowed sites.");
            theme::tick(ui, &mut self.draft.disable_incognito, "No incognito tabs");
            theme::tick(
                ui,
                &mut self.draft.safe_sites,
                "Block adult sites (Chrome's own filter)",
            )
            .on_hover_text("Google's classification of adult sites. Other browsers may ignore it.");
        });
        after_main(ui);
        if self.offer_wifi {
            theme::island(ui, |ui| {
                theme::title(ui, "Connecting");
                theme::tick(ui, &mut self.draft.wifi, "Also connect over Wi-Fi");
                theme::muted(
                    ui,
                    "Without the cable, while QuitLock is open on the phone. Only a computer set up with one of the phone's keys gets an answer, and every change still needs a key.",
                );
            });
        }
        crate::services::ui(ui, &mut self.draft);
        for (i, list) in LISTS.iter().enumerate() {
            let input = &mut self.inputs[i];
            let draft = &mut self.draft;
            theme::island(ui, |ui| {
                let entries = (list.field)(draft);
                let title = theme::row(ui, 24.0, |ui| {
                    let title = theme::title(ui, list.title);
                    theme::muted(ui, format!("{}", entries.len()));
                    title
                });
                theme::muted(ui, list.explain);
                if !entries.is_empty()
                    && let Some(entry) = chips(ui, entries)
                {
                    entries.remove(&entry);
                }
                ui.horizontal(|ui| {
                    let field = ui
                        .add(
                            theme::line_edit(input)
                                .hint_text(list.hint)
                                .desired_width(280.0),
                        )
                        .labelled_by(title.id);
                    let text = input.trim().to_string();
                    let valid = if list.packages {
                        config::package_ok(&text)
                    } else {
                        config::url_ok(&text)
                    };
                    let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    let add = theme::secondary(ui, "Add", !text.is_empty() && valid);
                    if (add || (enter && valid)) && !text.is_empty() {
                        entries.insert(text);
                        input.clear();
                        field.request_focus();
                    } else if !text.is_empty() && !valid {
                        ui.label(
                            RichText::new(if list.packages {
                                "not a package name"
                            } else {
                                "no spaces"
                            })
                            .color(p.loosening.text),
                        );
                    }
                });
            });
        }
        self.draft != before
    }

    /// Whether the DNS filter host must answer before sending, and has not.
    pub fn dns_blocks(&self, plan_checks: bool) -> bool {
        plan_checks && !matches!(self.dns.answer(&self.draft.dns_host), Some(Ok(())))
    }
}

/// A list's entries, each with an × beside it. Returns the one to remove.
fn chips(ui: &mut egui::Ui, entries: &BTreeSet<String>) -> Option<String> {
    let p = theme::palette(ui.ctx());
    let mut remove = None;
    ui.horizontal_wrapped(|ui| {
        for entry in entries {
            egui::Frame::new()
                .fill(p.raised)
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(10, 3))
                .show(ui, |ui| {
                    theme::row(ui, 26.0, |ui| {
                        ui.label(RichText::new(entry).monospace().size(13.0));
                        if theme::close(ui, &format!("Remove {entry}"), p.ink_soft) {
                            remove = Some(entry.clone());
                        }
                    });
                });
        }
    });
    remove
}

/// The way to choose apps by name. True when its button is pressed.
fn apps_island(ui: &mut egui::Ui, enabled: bool) -> bool {
    let mut pressed = false;
    theme::island(ui, |ui| {
        ui.horizontal(|ui| {
            theme::title(ui, "Apps");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                pressed = theme::secondary(ui, "Choose apps…", enabled);
            });
        });
        theme::muted(
            ui,
            if enabled {
                "Block or allow the apps on the phone, by name. The lists further down take package IDs."
            } else {
                "Connect to the phone to block or allow its apps by name. The lists further down take package IDs."
            },
        );
    });
    pressed
}

/// The page around the editor.
#[derive(Default)]
pub struct Page {
    editor: Option<Editor>,
    /// The settings in force on the phone, as last read.
    base: Option<Config>,
    /// Edited since the phone's settings were last taken in.
    dirty: bool,
    /// Sending goes on once the DNS check passes.
    send_after_check: Option<Send>,
    send_anyway: bool,
}

impl Page {
    /// The phone was read: take its settings in, unless they are being edited.
    pub fn phone_read(&mut self, snap: &Snapshot) {
        self.base = snap.config.clone();
        if self.dirty {
            return;
        }
        // Only when the phone's settings differ: rebuilding the editor on
        // every read would lose what is being typed into a list's field.
        let same = matches!((&self.editor, &snap.config), (Some(e), Some(c)) if e.draft == *c);
        if !same {
            self.editor = snap.config.clone().map(Editor::new);
        }
    }

    /// A change went out: take the phone's settings in at the next read.
    pub fn sent(&mut self) {
        self.dirty = false;
        self.send_after_check = None;
        self.send_anyway = false;
    }

    /// The settings being edited, for tests.
    #[cfg(test)]
    pub fn draft(&self) -> Option<&Config> {
        self.editor.as_ref().map(|e| &e.draft)
    }

    /// Open the settings being edited (or the phone's) with [app] allowed,
    /// to review and send.
    pub fn allow(&mut self, app: &SuspendedApp) -> Banner {
        let current = self
            .editor
            .as_ref()
            .map(|e| e.draft.clone())
            .or_else(|| self.base.clone());
        let Some(current) = current else {
            return Banner {
                good: false,
                text: "The phone's settings have not been read yet. Connect, then try again."
                    .into(),
            };
        };
        let list = if app.reason == "browser" {
            "Allowed browsers"
        } else {
            "Allowed apps"
        };
        match app.allowed_in(&current) {
            Some(allowed) => {
                tracing::info!(reason = %app.reason, "an app added to an allowlist, to review");
                self.editor = Some(Editor::new(allowed));
                self.dirty = true;
                Banner {
                    good: true,
                    text: format!(
                        "Added {} to {list}. Review the change, then send it: allowing an app is a loosening change, so on an armed phone it waits out the delay.",
                        app.name()
                    ),
                }
            }
            None => Banner {
                good: false,
                text: format!(
                    "{} is already in {list} in the settings being edited: send them to allow it.",
                    app.name()
                ),
            },
        }
    }

    /// Open the settings being edited (or the phone's) with Wi-Fi on, to
    /// review and send.
    pub fn turn_on_wifi(&mut self) -> Banner {
        let Some(editor) = &mut self.editor else {
            return Banner {
                good: false,
                text: "The phone's settings have not been read yet. Connect, then try again."
                    .into(),
            };
        };
        editor.draft.wifi = true;
        self.dirty = true;
        Banner {
            good: true,
            text: "Turned Wi-Fi on here. Review the change, then send it; on an armed phone it waits out the delay. Once it is on, set this computer up on the Phone page.".into(),
        }
    }

    /// What Choose apps starts from: the phone's settings, and those being
    /// edited.
    pub fn choosing(&self) -> Option<(Config, Config)> {
        Some((self.base.clone()?, self.editor.as_ref()?.draft.clone()))
    }

    /// Take the choices of Choose apps in: the change to the app lists
    /// between `from` and `to`.
    pub fn chosen(&mut self, from: &Config, to: &Config) {
        if let Some(editor) = &mut self.editor {
            apps::carry(from, to, &mut editor.draft);
            self.dirty = true;
        }
    }

    pub fn load_file(&mut self, path: &Path) -> Option<Banner> {
        match files::read_config(path) {
            Ok(config) => {
                self.editor = Some(Editor::new(config));
                self.dirty = true;
                Some(Banner {
                    good: true,
                    text: format!(
                        "Opened {}. Review the changes, then send them.",
                        path.display()
                    ),
                })
            }
            Err(e) => Some(Banner {
                good: false,
                text: format!("Could not open it: {e}"),
            }),
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        theme::column(ui, |ui| self.page(ui, shared))
    }

    /// The page: its header, then the editor and the review beside it.
    fn page(&mut self, ui: &mut egui::Ui, shared: &Shared) -> Vec<Intent> {
        let mut intents = Vec::new();
        theme::page_header(ui, "Settings", |ui| {
            if let Some(editor) = &self.editor
                && theme::secondary(ui, "Save as file…", true)
            {
                intents.push(Intent::Save {
                    purpose: "Save these settings".into(),
                    name: "quitlock.toml".into(),
                    bytes: editor.draft.to_toml().into_bytes(),
                    note: Some(
                        "Open it here later, or send it with `quitlock config push`.".into(),
                    ),
                });
            }
            if theme::secondary(ui, "Open file…", true) {
                intents.push(Intent::Open(Opening::Config));
            }
        });
        if self.editor.is_none() {
            let mut start_fresh = false;
            theme::island(ui, |ui| {
                theme::title(ui, "Nothing to edit yet");
                if shared.snap.is_some() {
                    theme::prose(
                        ui,
                        "The phone has no settings yet. Set it up first, from the Set up page.",
                    );
                } else {
                    theme::prose(
                        ui,
                        "Connect to the phone to see and change its settings, or work on a settings file to send later.",
                    );
                    ui.horizontal(|ui| {
                        if theme::primary(ui, "Connect to phone", !shared.connected()) {
                            intents.push(Intent::Connect);
                        }
                        if theme::secondary(ui, "Start from the recommended settings", true) {
                            start_fresh = true;
                        }
                    });
                }
            });
            if start_fresh {
                self.editor = Some(Editor::new(Config::default_config()));
                self.dirty = true;
            }
            return intents;
        }

        if let Some(editor) = &mut self.editor {
            editor.offer_wifi = match shared.snap {
                // A phone with a switch of its own: only to undo a change that a file brought.
                Some(s) if s.status.wifi.is_some() => {
                    self.base.as_ref().map(|c| c.wifi) != Some(editor.draft.wifi)
                }
                Some(s) => s.hello.wifi_key.is_some() || editor.draft.wifi,
                None => editor.draft.wifi,
            };
        }
        let status = shared.snap.map(|s| s.status.clone()).unwrap_or_default();
        egui::Panel::right("review")
            .exact_size(330.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("review-scroll")
                    .show(ui, |ui| {
                        self.review(ui, shared, &status, &mut intents);
                    });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new())
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("editor-scroll")
                    .show(ui, |ui| {
                        let can_choose = shared.connected() && self.base.is_some();
                        let mut choose = false;
                        let changed = theme::column(ui, |ui| {
                            self.editor.as_mut().is_some_and(|editor| {
                                editor.ui(ui, |ui| choose = apps_island(ui, can_choose))
                            })
                        });
                        if choose {
                            intents.push(Intent::ChooseApps);
                        }
                        self.dirty |= changed;
                    });
            });
        intents
    }

    fn review(
        &mut self,
        ui: &mut egui::Ui,
        shared: &Shared,
        status: &PhoneStatus,
        intents: &mut Vec<Intent>,
    ) {
        let p = theme::palette(ui.ctx());
        let Some(editor) = &mut self.editor else {
            return;
        };
        theme::island(ui, |ui| {
            theme::title(ui, "Review");
            let Some(base) = &self.base else {
                theme::prose(
                    ui,
                    "Connect to the phone to compare these with its settings and send them.",
                );
                return;
            };
            // As the phone will take it: sending leaves out what it does not know.
            let hello = shared.snap.map(|s| &s.hello);
            let as_taken =
                hello.map_or_else(|| editor.draft.clone(), |h| editor.draft.for_phone(h));
            let plan: ConfigPlan = change::plan_config(
                status.armed(),
                status.partnered(),
                base.to_value(),
                base,
                &as_taken,
            )
            .under(status);
            if plan.is_empty() {
                theme::muted(ui, "No changes yet. Edit a setting on the left.");
                return;
            }
            for c in &plan.changes {
                theme::change_line(ui, &c.text, c.tightening);
            }
            ui.add_space(6.0);
            theme::prose(ui, plan.outcome_text());
            let warnings = config::needed_warning(&editor.draft)
                .into_iter()
                .chain(hello.map_or_else(Vec::new, |h| config::left_out_notes(h, &editor.draft)))
                .chain(config::browser_warnings(&editor.draft));
            for warning in warnings {
                theme::notice(ui, p.waiting, |ui| {
                    ui.label(RichText::new(warning).color(p.waiting.text));
                });
            }
            let refusal = change::refusal(status, &plan);
            if let Some(why) = refusal {
                theme::notice(ui, p.loosening, |ui| {
                    ui.label(RichText::new(why).color(p.loosening.text));
                });
            }
            if !base.unknown_keys.is_empty() {
                theme::notice(ui, p.loosening, |ui| {
                    ui.label(RichText::new(format!(
                        "The phone has settings this app does not know ({}); sending from here would drop them. Update the app.",
                        base.unknown_keys.join(", ")
                    )).color(p.loosening.text));
                });
            }
            let valid = config::host_is_valid(&editor.draft.dns_host);
            let dns_failed = matches!(editor.dns.answer(&editor.draft.dns_host), Some(Err(_)));
            if plan.check_dns && dns_failed {
                theme::tick(
                    ui,
                    &mut self.send_anyway,
                    "The DNS filter did not answer here; send it anyway",
                );
            }
            let dns_blocks = editor.dns_blocks(plan.check_dns) && !self.send_anyway;
            let ready = shared.connected()
                && !shared.busy
                && valid
                && editor.draft.fallback_problem().is_none()
                && refusal.is_none()
                && base.unknown_keys.is_empty();

            // Sending waits for the DNS check, then goes on by itself.
            if let Some(Send { draft, save }) = self.send_after_check
                && !editor.dns.running()
            {
                self.send_after_check = None;
                if !editor.dns_blocks(plan.check_dns) && ready {
                    intents.push(Intent::SendConfig {
                        config: editor.draft.clone(),
                        draft,
                        save,
                    });
                }
            }
            ui.add_space(8.0);
            let mut go = None;
            if theme::primary_wide(ui, "Sign and send", ready && !(dns_failed && dns_blocks)) {
                go = Some(Send {
                    draft: false,
                    save: false,
                });
            }
            if status.owner_lock.is_some()
                && theme::secondary_wide(
                    ui,
                    "Send to approve on the phone",
                    ready && !(dns_failed && dns_blocks),
                )
            {
                go = Some(Send {
                    draft: true,
                    save: false,
                });
            }
            // Enough partners could make it apply at once, if they sign before it is sent.
            if plan.at_once_possible()
                && theme::secondary_wide(
                    ui,
                    &format!("{}…", crate::dialogs::SAVE_FOR_PARTNERS),
                    ready && !(dns_failed && dns_blocks),
                )
            {
                // Checked first like the others: enough partners' signatures
                // can make a dead host apply at once.
                go = Some(Send {
                    draft: false,
                    save: true,
                });
            }
            if let Some(send) = go {
                if dns_blocks {
                    editor.dns.start(ui.ctx(), &editor.draft.dns_host.clone());
                    self.send_after_check = Some(send);
                } else {
                    intents.push(Intent::SendConfig {
                        config: editor.draft.clone(),
                        draft: send.draft,
                        save: send.save,
                    });
                }
            }
            if editor.dns.running() && self.send_after_check.is_some() {
                ui.horizontal(|ui| {
                    theme::spinner(ui);
                    theme::muted(ui, "Checking the DNS filter first…");
                });
            }
            if shared.busy {
                ui.horizontal(|ui| {
                    theme::spinner(ui);
                    theme::muted(ui, "Sending…");
                });
            }
            if theme::secondary_wide(ui, "Start again", true) {
                *editor = Editor::new(base.clone());
                self.dirty = false;
            }
            if !shared.connected() {
                theme::muted(ui, "Connect to the phone to send.");
            }
        });
        ui.add_space(8.0);
        theme::muted(
            ui,
            "The phone decides for itself what tightens and what loosens, and enforces the delay. This is only a preview.",
        );
    }
}

/// How a change goes once the DNS check allows it.
#[derive(Clone, Copy)]
struct Send {
    /// Unsigned, to approve on the phone.
    draft: bool,
    /// Saved for the partners to sign, not sent.
    save: bool,
}

//! The window's part of Choose apps ([`crate::choose_apps`]): it asks the
//! phone for its apps and their icons, and takes the choices to Settings.

use std::collections::HashMap;

use eframe::egui;
use quitlock_core::apps;

use super::{App, Banner, Page};
use crate::choose_apps::{Ask, ChooseApps};
use crate::jobs::{self, Answer};

/// Choose apps while it is open, and what the phone was asked for it.
pub(super) struct Choosing {
    dialog: ChooseApps,
    apps_job: Option<u64>,
    icons_job: Option<(u64, Vec<String>)>,
}

impl App {
    /// Open Choose apps on the settings being edited.
    pub(super) fn choose_apps(&mut self) {
        let settings = self.settings.choosing();
        let (Some(snap), Some((current, draft))) = (&self.snap, settings) else {
            self.banner = Some(Banner {
                good: false,
                text: "The phone's settings have not been read yet. Connect, then try again."
                    .into(),
            });
            return;
        };
        let dialog = ChooseApps::new(current.clone(), draft, snap.status.armed());
        let listed = snap.hello.apps;
        tracing::info!(listed, "choosing apps");
        let dialog = if listed {
            dialog
        } else {
            dialog.with_known(apps::known(&snap.status, &current))
        };
        self.choosing = Some(Choosing {
            dialog,
            apps_job: None,
            icons_job: None,
        });
        if listed {
            self.ask_apps();
        }
    }

    fn ask_apps(&mut self) {
        #[cfg(any(test, debug_assertions))]
        if self.demo {
            if let Some(choosing) = &mut self.choosing {
                choosing.dialog.apps_read(Ok(crate::demo::apps()));
            }
            return;
        }
        // Not among the jobs: nothing is sent, so nothing is at stake if
        // the window closes or the connection ends.
        let id = self.watch.run(jobs::list_apps);
        if let Some(choosing) = &mut self.choosing {
            choosing.apps_job = Some(id);
        }
    }

    fn ask_icons(&mut self, ctx: &egui::Context, packages: Vec<String>) {
        if self.demo {
            if let Some(choosing) = &mut self.choosing {
                choosing.dialog.icons_read(ctx, packages, HashMap::new());
            }
            return;
        }
        let names = packages.clone();
        let id = self.watch.run(move |link| jobs::app_icons(link, &names));
        if let Some(choosing) = &mut self.choosing {
            choosing.icons_job = Some((id, packages));
        }
    }

    /// Take an answer that Choose apps asked for; gives back any other. One
    /// that comes after it closed is dropped.
    pub(super) fn choosing_answer(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        answer: Answer,
    ) -> Option<Answer> {
        match answer {
            Answer::Apps(apps) => {
                if let Err(why) = &apps {
                    tracing::warn!(%why, "the phone's apps were not read");
                }
                if let Some(choosing) = &mut self.choosing
                    && choosing.apps_job == Some(id)
                {
                    choosing.apps_job = None;
                    choosing.dialog.apps_read(apps);
                }
                None
            }
            Answer::Icons(icons) => {
                self.icons_came(ctx, id, icons);
                None
            }
            other => Some(other),
        }
    }

    fn icons_came(
        &mut self,
        ctx: &egui::Context,
        id: u64,
        icons: HashMap<String, egui::ColorImage>,
    ) {
        if let Some(choosing) = &mut self.choosing
            && choosing
                .icons_job
                .as_ref()
                .is_some_and(|(job, _)| *job == id)
            && let Some((_, asked)) = choosing.icons_job.take()
        {
            choosing.dialog.icons_read(ctx, asked, icons);
        }
    }

    /// Whether the request `id`, which could not run, was for Choose apps:
    /// it then says so itself.
    pub(super) fn choosing_failed(&mut self, ctx: &egui::Context, id: u64, why: &str) -> bool {
        let Some(choosing) = &mut self.choosing else {
            return false;
        };
        if choosing.apps_job == Some(id) {
            tracing::warn!(why, "the phone's apps were not read");
            choosing.apps_job = None;
            choosing.dialog.apps_read(Err(why.into()));
            return true;
        }
        let icons = choosing
            .icons_job
            .as_ref()
            .is_some_and(|(job, _)| *job == id);
        if icons {
            // Letters stand in for them.
            self.icons_came(ctx, id, HashMap::new());
        }
        icons
    }

    pub(super) fn show_choosing(&mut self, ctx: &egui::Context) {
        let Some(choosing) = &mut self.choosing else {
            return;
        };
        match choosing.dialog.show(ctx) {
            None => {}
            Some(Ask::Apps) => self.ask_apps(),
            Some(Ask::Icons(packages)) => self.ask_icons(ctx, packages),
            Some(Ask::Close) => self.choosing = None,
            Some(Ask::Add) => {
                let (from, to) = choosing.dialog.choices();
                self.settings.chosen(from, to);
                self.choosing = None;
                self.page = Page::Settings;
                self.banner = Some(Banner {
                    good: true,
                    text: "Your choices are in the settings below. Review them on the right, then send them.".into(),
                });
            }
        }
    }
}

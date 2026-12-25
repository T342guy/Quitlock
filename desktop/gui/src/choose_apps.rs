//! Choose apps (docs/src/guide/desktop-app.md, "Choosing apps"): block or
//! allow the apps on the phone by name, instead of typing package IDs into
//! the lists. What is ticked goes to the Settings page to review and send;
//! nothing changes on the phone from here.

use std::collections::HashMap;
use std::io::Cursor;

use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Margin, Rect, RichText, ScrollArea, Sense,
    TextureHandle, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use quitlock_core::apps::{self, InstalledApp};
use quitlock_core::config::{self, Config};

use crate::theme::icons::{self, Icon};
use crate::theme::{self, Weight};

/// What Choose apps needs from the window around it.
pub enum Ask {
    /// The apps on the phone.
    Apps,
    /// These apps' icons.
    Icons(Vec<String>),
    /// Take the choices into the settings being edited, and close.
    Add,
    Close,
}

/// The apps, once they are known.
enum Listing {
    Asked,
    Here(Vec<InstalledApp>),
    Failed(String),
}

pub struct ChooseApps {
    listing: Listing,
    /// The phone lists its apps itself. An older one cannot, and what this
    /// computer knows stands in, with a field for a package ID.
    listed: bool,
    /// The settings in force on the phone.
    current: Config,
    /// The settings being edited as they were when this opened, and with
    /// the choices made here.
    start: Config,
    draft: Config,
    /// 0 to block, 1 to allow.
    tab: usize,
    search: String,
    package: String,
    problem: Option<&'static str>,
    armed: bool,
    /// The icons so far; none for an app that has none to show.
    icons: HashMap<String, Option<TextureHandle>>,
    icons_asked: bool,
    opened: bool,
}

const ROW: f32 = 58.0;
const TILE: f32 = 40.0;

impl ChooseApps {
    /// For a phone that lists its apps: ask for them next ([`Ask::Apps`]).
    pub fn new(current: Config, draft: Config, armed: bool) -> ChooseApps {
        ChooseApps {
            listing: Listing::Asked,
            listed: true,
            current,
            start: draft.clone(),
            draft,
            tab: 0,
            search: String::new(),
            package: String::new(),
            problem: None,
            armed,
            icons: HashMap::new(),
            icons_asked: false,
            opened: false,
        }
    }

    /// For an older phone, with the `apps` this computer knows of.
    pub fn with_known(self, apps: Vec<InstalledApp>) -> ChooseApps {
        ChooseApps {
            listing: Listing::Here(apps),
            listed: false,
            ..self
        }
    }

    /// The settings when this opened, and with the choices made.
    pub fn choices(&self) -> (&Config, &Config) {
        (&self.start, &self.draft)
    }

    pub fn apps_read(&mut self, apps: Result<Vec<InstalledApp>, String>) {
        self.listing = match apps {
            Ok(apps) => Listing::Here(apps),
            Err(why) => Listing::Failed(why),
        };
    }

    /// The icons of `asked` came, or did not: those not in `got` have none.
    pub fn icons_read(
        &mut self,
        ctx: &egui::Context,
        asked: Vec<String>,
        mut got: HashMap<String, egui::ColorImage>,
    ) {
        self.icons_asked = false;
        for package in asked {
            let icon = got.remove(&package).map(|image| {
                ctx.load_texture(
                    format!("app-{package}"),
                    image,
                    egui::TextureOptions::LINEAR,
                )
            });
            self.icons.insert(package, icon);
        }
    }

    fn allowing(&self) -> bool {
        self.tab == 1
    }

    fn chosen(&self, app: &InstalledApp, allowing: bool) -> bool {
        if allowing {
            apps::allows(&self.draft, &self.current, &app.package)
        } else {
            apps::blocks(&self.draft, &self.current, &app.package)
        }
    }

    fn toggle(&mut self, app: &InstalledApp) {
        let chosen = self.chosen(app, self.allowing());
        apps::undo(&mut self.draft, &self.current, &app.package);
        if !chosen {
            if self.allowing() {
                apps::allow(&mut self.draft, app);
            } else {
                apps::block(&mut self.draft, &app.package);
            }
        }
        // Not which one: it is the user's own choice, not yet sent.
        tracing::debug!(
            allowing = self.allowing(),
            chosen = !chosen,
            "app choice changed"
        );
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Option<Ask> {
        let mut ask = None;
        let room = ctx.content_rect().size() - Vec2::splat(96.0);
        let size = vec2(812.0, 612.0).min(room);
        let modal = theme::dialog(ctx, "choose-apps").show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(rect));
            ui.horizontal(|ui| {
                ui.label(RichText::new("Choose apps").display(28.0));
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    if theme::close_button(ui) {
                        ask = Some(Ask::Close);
                    }
                });
            });
            ui.add_space(8.0);
            theme::beside(ui, 296.0, |left, right| {
                // More room between a list and a well than between islands.
                left.set_max_width(left.available_width() - 12.0);
                self.list_side(left, &mut ask);
                self.choice_side(right, &mut ask);
            });
        });
        self.opened = true;
        // A click beside the window must not throw choices away.
        let slip = modal.backdrop_response.clicked() && self.draft != self.start;
        if modal.should_close() && !slip && ask.is_none() {
            ask = Some(Ask::Close);
        }
        ask
    }

    /// Block or Allow, the search, and the apps to choose from.
    fn list_side(&mut self, ui: &mut Ui, ask: &mut Option<Ask>) {
        let all = match &self.listing {
            Listing::Here(all) => all.clone(),
            _ => Vec::new(),
        };
        let counted = |word: &str, allowing: bool| {
            let count = all.iter().filter(|a| self.chosen(a, allowing)).count();
            if count > 0 {
                format!("{word}  {count}")
            } else {
                word.to_string()
            }
        };
        let (block, allow) = (counted("Block", false), counted("Allow", true));
        theme::segments(ui, &mut self.tab, &[&block, &allow]);
        ui.add_space(2.0);
        self.search_field(ui);
        if !self.listed {
            self.by_package_id(ui);
        }
        ui.add_space(2.0);

        match &self.listing {
            Listing::Asked => {
                ui.horizontal(|ui| {
                    theme::spinner(ui);
                    theme::muted(ui, "Looking up the apps on the phone…");
                });
                return;
            }
            Listing::Failed(why) => {
                let p = theme::palette(ui.ctx());
                theme::notice(ui, p.loosening, |ui| {
                    ui.label(
                        RichText::new(format!("The apps could not be read: {why}."))
                            .color(p.loosening.on_soft),
                    );
                });
                if theme::secondary(ui, "Try again", true) {
                    self.listing = Listing::Asked;
                    *ask = Some(Ask::Apps);
                }
                return;
            }
            Listing::Here(_) => {}
        }

        let allowing = self.allowing();
        let shown: Vec<&InstalledApp> = all
            .iter()
            .filter(|a| a.offered(allowing) || self.chosen(a, allowing))
            .filter(|a| a.found_by(&self.search))
            .collect();
        if shown.is_empty() {
            theme::muted(
                ui,
                if !self.search.trim().is_empty() {
                    "No app here has that name."
                } else if allowing {
                    "Nothing to allow: no app is kept from running."
                } else {
                    "No apps to block."
                },
            );
            return;
        }
        let mut names: HashMap<&str, u32> = HashMap::new();
        for app in &all {
            *names.entry(app.name()).or_default() += 1;
        }
        let mut toggled = None;
        let mut wanted = Vec::new();
        ui.spacing_mut().item_spacing.y = 2.0;
        ScrollArea::vertical()
            .id_salt(("apps", self.tab))
            .auto_shrink([false, false])
            .show_rows(ui, ROW, shown.len(), |ui, range| {
                for app in &shown[range] {
                    let line = apps::line(app, names[app.name()] > 1);
                    let on = self.chosen(app, allowing);
                    let icon = self.icons.get(&app.package);
                    if app_row(ui, app, &line, on, icon.and_then(Option::as_ref)) {
                        toggled = Some((*app).clone());
                    }
                    if icon.is_none() {
                        wanted.push(app.package.clone());
                    }
                }
            });
        if let Some(app) = toggled {
            self.toggle(&app);
        }
        // Only for rows in view, a few at a time: the phone draws each one.
        if self.listed && !self.icons_asked && !wanted.is_empty() && ask.is_none() {
            wanted.truncate(apps::MAX_ICONS);
            self.icons_asked = true;
            *ask = Some(Ask::Icons(wanted));
        }
    }

    fn search_field(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        let field = ui.add(
            theme::line_edit(&mut self.search)
                .hint_text("Search apps")
                .margin(Margin {
                    left: 44,
                    ..Margin::symmetric(14, 10)
                })
                .desired_width(f32::INFINITY),
        );
        let name = |node: &mut egui::accesskit::Node| node.set_label("Search apps");
        ui.ctx().accesskit_node_builder(field.id, name);
        let glyph = Rect::from_center_size(
            pos2(field.rect.left() + 24.0, field.rect.center().y),
            Vec2::splat(18.0),
        );
        icons::paint(ui.painter(), glyph, Icon::Search, p.ink_muted);
        if !self.opened {
            field.request_focus();
        }
    }

    /// For a phone that cannot list its apps: name one by its package ID.
    fn by_package_id(&mut self, ui: &mut Ui) {
        let p = theme::palette(ui.ctx());
        theme::muted(
            ui,
            "The QuitLock on this phone is too old to list its apps, so these are only the ones this computer knows of. Update it to see them all, or add an app by its package ID.",
        );
        ui.horizontal(|ui| {
            let field = ui.add(
                theme::line_edit(&mut self.package)
                    .hint_text("com.example.app")
                    .desired_width(300.0),
            );
            let name = |node: &mut egui::accesskit::Node| node.set_label("Package ID");
            ui.ctx().accesskit_node_builder(field.id, name);
            if field.changed() {
                self.problem = None;
            }
            let package = self.package.trim().to_string();
            let ready = config::package_ok(&package);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let words = if self.allowing() {
                "Allow it"
            } else {
                "Block it"
            };
            if (theme::secondary(ui, words, ready) || enter) && ready {
                self.add(&package);
            }
        });
        if let Some(problem) = self.problem {
            ui.label(RichText::new(problem).color(p.loosening.text));
        }
    }

    fn add(&mut self, package: &str) {
        let Listing::Here(all) = &mut self.listing else {
            return;
        };
        let app = match all.iter().find(|a| a.package == package) {
            Some(app) => app.clone(),
            None => {
                let app = InstalledApp::by_id(package);
                all.push(app.clone());
                app
            }
        };
        if !self.allowing() && !app.blockable {
            self.problem = Some("The phone needs that app, so QuitLock does not suspend it.");
            return;
        }
        if !self.chosen(&app, self.allowing()) {
            self.toggle(&app);
        }
        self.package.clear();
    }

    /// What is chosen, when it would apply, and the way on.
    fn choice_side(&mut self, ui: &mut Ui, ask: &mut Option<Ask>) {
        let p = theme::palette(ui.ctx());
        let rect = ui.available_rect_before_wrap();
        ui.painter()
            .rect_filled(rect, CornerRadius::same(theme::RADIUS_SM), p.well);
        let inner = rect.shrink(14.0);
        let mut undone = None;
        {
            let ui = &mut ui.new_child(UiBuilder::new().max_rect(inner));
            ui.label(RichText::new("Your choices").size(16.0).semibold());
            let chosen = self.chosen_apps();
            if chosen.is_empty() {
                theme::muted(
                    ui,
                    "Tick the apps to block or allow. Nothing changes until you review it and send it.",
                );
            }
            // Down to the note and the button.
            let height = (ui.available_height() - 100.0).max(60.0);
            ScrollArea::vertical()
                .id_salt("choices")
                .max_height(height)
                .show(ui, |ui| {
                    for (app, allowed) in &chosen {
                        let icon = self.icons.get(&app.package).and_then(Option::as_ref);
                        if choice_row(ui, app, *allowed, icon) {
                            undone = Some(app.package.clone());
                        }
                    }
                });
        }
        if let Some(package) = undone {
            apps::undo(&mut self.draft, &self.current, &package);
        }
        ui.advance_cursor_after_rect(rect);
        let (above, button) = inner.split_top_bottom_at_y(inner.bottom() - 48.0);
        let button = &mut ui.new_child(UiBuilder::new().max_rect(button));
        if theme::primary_wide(button, "Add to review", self.draft != self.start) {
            *ask = Some(Ask::Add);
        }
        if let Some(when) = self.when() {
            let builder = UiBuilder::new()
                .max_rect(above.with_max_y(above.bottom() - 10.0))
                .layout(egui::Layout::bottom_up(Align::Min));
            theme::muted(&mut ui.new_child(builder), when);
        }
    }

    /// The apps the choices are about, each with whether it is allowed.
    fn chosen_apps(&self) -> Vec<(InstalledApp, bool)> {
        let Listing::Here(all) = &self.listing else {
            return Vec::new();
        };
        all.iter()
            .filter_map(|app| {
                let allowed = self.chosen(app, true);
                (allowed || self.chosen(app, false)).then(|| (app.clone(), allowed))
            })
            .collect()
    }

    /// When the choices would apply, as the phone's own review says it.
    /// Other settings being edited have no part in it.
    fn when(&self) -> Option<String> {
        let mut only_apps = self.current.clone();
        apps::carry(&self.current, &self.draft, &mut only_apps);
        if only_apps == self.current {
            None
        } else if !self.armed {
            Some("Applies at once: the phone is not armed yet.".into())
        } else if config::is_tightening(&self.current, &only_apps) {
            Some("Applies at once: it only tightens.".into())
        } else {
            Some(format!(
                "Waits {}: allowing loosens.",
                self.current.tier_duration()
            ))
        }
    }
}

/// An app's icon, or the first letter of its name.
fn tile(ui: &mut Ui, app: &InstalledApp, size: f32, icon: Option<&TextureHandle>) {
    let Some(icon) = icon else {
        theme::app_tile(ui, app.name(), &app.package, size);
        return;
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    egui::Image::new(icon)
        .corner_radius(CornerRadius::same((size * 0.275) as u8))
        .paint_at(ui, rect);
}

/// One line of text, cut off with "…" where the room ends.
fn one_line(
    ui: &Ui,
    text: &str,
    font: FontId,
    color: Color32,
    room: f32,
) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room);
    ui.painter().layout_job(job)
}

/// An app to tick: its icon, name, and where it came from. True when clicked.
fn app_row(
    ui: &mut Ui,
    app: &InstalledApp,
    line: &str,
    on: bool,
    icon: Option<&TextureHandle>,
) -> bool {
    let p = theme::palette(ui.ctx());
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let said = if line.is_empty() {
        app.name().to_string()
    } else {
        format!("{}, {line}", app.name())
    };
    response.widget_info(|| WidgetInfo::selected(egui::accesskit::Role::CheckBox, true, on, &said));
    let (ground, name_color, line_color) = if on {
        (p.held.soft, p.held.on_soft, p.held.on_soft)
    } else if response.hovered() {
        (p.raised, p.ink, p.ink_soft)
    } else {
        (Color32::TRANSPARENT, p.ink, p.ink_muted)
    };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(theme::RADIUS_SM), ground);
    let at = pos2(rect.left() + 10.0, rect.center().y - TILE / 2.0);
    let place = Rect::from_min_size(at, Vec2::splat(TILE));
    tile(
        &mut ui.new_child(UiBuilder::new().max_rect(place)),
        app,
        TILE,
        icon,
    );
    let mark = Rect::from_center_size(
        pos2(rect.right() - 23.0, rect.center().y),
        Vec2::splat(26.0),
    );
    theme::tick_mark(ui, mark, on, response.hovered());
    let left = place.right() + 12.0;
    let room = mark.left() - 12.0 - left;
    let name = one_line(
        ui,
        app.name(),
        FontId::new(15.5, theme::semibold()),
        name_color,
        room,
    );
    if line.is_empty() {
        let top = rect.center().y - name.size().y / 2.0;
        ui.painter().galley(pos2(left, top), name, name_color);
    } else {
        let line = one_line(ui, line, FontId::proportional(13.0), line_color, room);
        let top = rect.center().y - (name.size().y + line.size().y) / 2.0;
        let below = top + name.size().y;
        ui.painter().galley(pos2(left, top), name, name_color);
        ui.painter().galley(pos2(left, below), line, line_color);
    }
    theme::focus_ring(ui, &response, theme::RADIUS_SM);
    response.clicked()
}

/// One of "Your choices", in the colour of what it does. True to undo it.
fn choice_row(
    ui: &mut Ui,
    app: &InstalledApp,
    allowed: bool,
    icon: Option<&TextureHandle>,
) -> bool {
    let p = theme::palette(ui.ctx());
    let (tone, verb, word) = if allowed {
        (p.loosening, "Allow", "loosens")
    } else {
        (p.held, "Block", "tightens")
    };
    egui::Frame::new()
        .fill(tone.soft)
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
            let ui = &mut ui.new_child(
                UiBuilder::new()
                    .max_rect(rect)
                    .layout(egui::Layout::right_to_left(Align::Center)),
            );
            let undo = theme::close(ui, &format!("Undo {verb} {}", app.name()), tone.on_soft);
            let place = Rect::from_min_size(rect.min + vec2(0.0, 1.0), Vec2::splat(32.0));
            tile(
                &mut ui.new_child(UiBuilder::new().max_rect(place)),
                app,
                32.0,
                icon,
            );
            let left = place.right() + 12.0;
            let room = rect.right() - 34.0 - left;
            let title = format!("{verb} {}", app.name());
            let font = FontId::new(15.0, theme::semibold());
            let name = one_line(ui, &title, font, tone.on_soft, room);
            ui.painter()
                .galley(pos2(left, rect.top() - 2.0), name, tone.on_soft);
            ui.painter().text(
                pos2(left, rect.bottom() + 1.0),
                Align2::LEFT_BOTTOM,
                word,
                FontId::monospace(12.0),
                tone.on_soft,
            );
            undo
        })
        .inner
}

/// The picture in `png`, a file from the phone and so not to be trusted:
/// None if it is not a small PNG.
pub fn icon_image(png: &[u8]) -> Option<egui::ColorImage> {
    const LARGEST: u32 = 256;
    let mut reader = image::ImageReader::with_format(Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(LARGEST);
    limits.max_image_height = Some(LARGEST);
    limits.max_alloc = Some(4 << 20);
    reader.limits(limits);
    let picture = reader.decode().ok()?.to_rgba8();
    let size = [picture.width() as usize, picture.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        picture.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        image::RgbaImage::new(width, height)
            .write_to(&mut out, image::ImageFormat::Png)
            .unwrap();
        out.into_inner()
    }

    #[test]
    fn only_a_small_picture_is_an_icon() {
        assert_eq!(icon_image(&png(96, 96)).unwrap().resolution(), [96, 96]);
        assert!(icon_image(&png(257, 1)).is_none());
        assert!(icon_image(b"not a picture").is_none());
        assert!(icon_image(&png(96, 96)[..60]).is_none(), "cut off");
    }
}

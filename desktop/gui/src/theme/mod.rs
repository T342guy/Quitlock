//! The look: the design system's colours, type and shapes, the same as the
//! phone app's (docs/src/dev/look.md), light or dark as the system is.

mod controls;
mod fonts;
pub mod icons;
mod palette;
mod parts;
mod ring;
mod widgets;

pub use controls::*;
pub use fonts::{Weight, display, display_job, semibold};
pub use palette::{DARK, LIGHT, Palette, Tone};
pub use parts::*;
pub use ring::ring;
pub use widgets::*;

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Theme, Ui, Vec2,
    Visuals,
};

/// The colours of the theme in use.
pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

/// Corners: buttons, then fields and what is sunk into an island, then
/// islands and dialogs.
pub const RADIUS: u8 = 12;
pub const RADIUS_SM: u8 = 14;
pub const RADIUS_LG: u8 = 18;

fn visuals(p: Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.ground;
    v.window_fill = p.island;
    v.extreme_bg_color = p.well;
    v.text_edit_bg_color = Some(p.well);
    v.faint_bg_color = p.well;
    v.window_stroke = Stroke::NONE;
    v.window_corner_radius = CornerRadius::same(RADIUS_LG);
    v.window_shadow = Shadow::NONE;
    // Menus lie over an island of their own colour, so they alone need one.
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 140 } else { 50 }),
    };
    v.menu_corner_radius = CornerRadius::same(RADIUS_SM);
    v.override_text_color = Some(p.ink);
    v.weak_text_color = Some(p.ink_muted);
    v.hyperlink_color = p.held.text;
    v.warn_fg_color = p.waiting.text;
    v.error_fg_color = p.loosening.text;
    v.selection.bg_fill = p.held.soft;
    v.selection.stroke = Stroke::new(2.0, p.focus);
    // Disabled controls fade less than egui's default, so their words stay readable.
    v.disabled_alpha = 0.6;

    for w in [
        &mut v.widgets.noninteractive,
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(RADIUS);
        w.fg_stroke = Stroke::new(1.5, p.ink);
        w.expansion = 0.0;
    }
    v.widgets.noninteractive.bg_fill = p.island;
    v.widgets.noninteractive.weak_bg_fill = p.island;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.hairline);
    // Fields and menus have an edge that shows on any ground; the buttons
    // of controls.rs take it off.
    v.widgets.inactive.weak_bg_fill = p.raised;
    v.widgets.inactive.bg_fill = p.raised;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.edge);
    v.widgets.hovered.weak_bg_fill = p.raised_hover;
    v.widgets.hovered.bg_fill = p.raised_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.ink);
    // Pressed, or where the keyboard is: the focus ring.
    v.widgets.active.weak_bg_fill = p.held.soft;
    v.widgets.active.bg_fill = p.held.soft;
    v.widgets.active.bg_stroke = Stroke::new(2.0, p.focus);
    v.widgets.open = v.widgets.hovered;
    v
}

/// Set fonts, spacing and both themes; the system chooses which.
pub fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts::definitions());
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, false));
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, true));
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (TextStyle::Heading, FontId::new(28.0, fonts::display())),
                (TextStyle::Body, FontId::new(15.0, FontFamily::Proportional)),
                (TextStyle::Button, FontId::new(15.0, fonts::semibold())),
                (
                    TextStyle::Small,
                    FontId::new(14.0, FontFamily::Proportional),
                ),
                (
                    TextStyle::Monospace,
                    FontId::new(14.0, FontFamily::Monospace),
                ),
            ]
            .into();
            style.spacing.item_spacing = Vec2::splat(GAP);
            style.spacing.button_padding = Vec2::new(18.0, 8.0);
            // Rows as tall as a button, so that words beside one sit at its middle.
            style.spacing.interact_size.y = CONTROL_HEIGHT;
            style.spacing.icon_width = 18.0;
            style.spacing.icon_width_inner = 10.0;
            // Thin enough for the gap at the window's edge.
            style.spacing.scroll.bar_width = 6.0;
            style.spacing.scroll.bar_outer_margin = 1.0;
        });
    }
}

/// How the library's emphasised text shows here: plain, with the marks
/// its fonts lack swapped for ones they have (the CLI's terminal has both).
pub fn plain(_: quitlock_core::style::Paint, text: &str) -> String {
    text.replace('✓', "✔").replace('✗', "✖")
}

/// Drop a text field's undo history. egui keeps copies of a field's text
/// there, a password field's too, and they would outlive the zeroized
/// string; for a secret, call this after drawing the field, every frame.
pub fn forget_undo(ui: &Ui, id: egui::Id) {
    if let Some(mut state) = egui::text_edit::TextEditState::load(ui.ctx(), id) {
        state.clear_undoer();
        state.store(ui.ctx(), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// Every character outside ASCII in the code (not comments) of the Rust
    /// files under `dir`, with where it is first seen.
    fn characters(dir: &Path, found: &mut Vec<(char, String)>, seen: &mut BTreeSet<char>) {
        for entry in std::fs::read_dir(dir).expect("source folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                characters(&path, found, seen);
            } else if path.extension().is_some_and(|e| e == "rs") {
                let text = std::fs::read_to_string(&path).expect("source file");
                for (n, line) in text.lines().enumerate() {
                    // Comments are never shown.
                    let code = line.split("//").next().unwrap_or("");
                    for c in code.chars().filter(|c| !c.is_ascii()) {
                        if seen.insert(c) {
                            found.push((c, format!("{}:{}", path.display(), n + 1)));
                        }
                    }
                }
            }
        }
    }

    /// Text the window shows, from this program and from the library, must
    /// be in the fonts: a missing character is drawn as an empty box.
    #[test]
    fn every_character_shown_is_in_the_fonts() {
        let ctx = egui::Context::default();
        install(&ctx);
        let mut output = ctx.run_ui(Default::default(), |_| {});
        output.textures_delta.clear();
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut found = Vec::new();
        let mut seen = BTreeSet::new();
        characters(&root.join("src"), &mut found, &mut seen);
        characters(&root.join("../core/src"), &mut found, &mut seen);
        let missing: Vec<String> = ctx.fonts_mut(|fonts| {
            found
                .iter()
                .filter(|(c, _)| {
                    // As the painter shows the library's marks.
                    let shown = plain(quitlock_core::style::Paint::Bold, &c.to_string());
                    !fonts.has_glyphs(&FontId::proportional(14.0), &shown)
                })
                .map(|(c, at)| format!("{c:?} (U+{:04X}) at {at}", *c as u32))
                .collect()
        });
        assert!(
            missing.is_empty(),
            "not in the fonts:\n{}",
            missing.join("\n")
        );
    }
}

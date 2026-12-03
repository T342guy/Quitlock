//! The look: the phone app's colours (android/app/src/main/res/values*/colors.xml),
//! light or dark as the system is, rounded cards and plain words.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Stroke, TextStyle,
    Theme, Ui, Vec2, Visuals,
};

/// One theme's colours.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub surface: Color32,
    pub outline: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub armed: Color32,
    pub armed_soft: Color32,
    pub unarmed: Color32,
    pub unarmed_soft: Color32,
    pub idle: Color32,
    pub pending: Color32,
    pub pending_soft: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const LIGHT: Palette = Palette {
    bg: hex(0xF4F5F8),
    surface: hex(0xFFFFFF),
    outline: hex(0xE2E5EB),
    text: hex(0x14171C),
    muted: hex(0x5A6170),
    accent: hex(0x2F5BEA),
    on_accent: hex(0xFFFFFF),
    armed: hex(0x1A8754),
    armed_soft: hex(0xE3F4EB),
    unarmed: hex(0xA86200),
    unarmed_soft: hex(0xFCF0DB),
    idle: hex(0x6B7280),
    pending: hex(0x6A3FD0),
    pending_soft: hex(0xEFE9FC),
    danger: hex(0xC62828),
    danger_soft: hex(0xFCE8E8),
};

pub const DARK: Palette = Palette {
    bg: hex(0x0E1014),
    surface: hex(0x181B21),
    outline: hex(0x2A2F38),
    text: hex(0xECEEF2),
    muted: hex(0x9AA2B1),
    accent: hex(0x7C9CFF),
    on_accent: hex(0x0E1014),
    armed: hex(0x3DD68C),
    armed_soft: hex(0x12301F),
    unarmed: hex(0xF5B841),
    unarmed_soft: hex(0x33270E),
    idle: hex(0x9CA3AF),
    pending: hex(0xB79CFF),
    pending_soft: hex(0x261D3F),
    danger: hex(0xFF6B6B),
    danger_soft: hex(0x3A1818),
};

/// The colours of the theme in use.
pub fn palette(ctx: &egui::Context) -> Palette {
    match ctx.theme() {
        Theme::Dark => DARK,
        Theme::Light => LIGHT,
    }
}

pub const RADIUS: u8 = 10;

fn visuals(p: Palette, dark: bool) -> Visuals {
    let mut v = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    v.panel_fill = p.bg;
    v.window_fill = p.surface;
    v.extreme_bg_color = if dark { hex(0x111318) } else { hex(0xF9FAFC) };
    v.faint_bg_color = p.bg;
    v.window_stroke = Stroke::new(1.0, p.outline);
    v.window_corner_radius = CornerRadius::same(RADIUS + 4);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.override_text_color = Some(p.text);
    v.hyperlink_color = p.accent;
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.accent);
    for w in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.outline);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    v.widgets.inactive.weak_bg_fill = if dark { hex(0x23272F) } else { hex(0xEEF0F4) };
    v.widgets.inactive.bg_fill = v.widgets.inactive.weak_bg_fill;
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    // An edge, so check boxes and radio buttons show on a card.
    v.widgets.inactive.bg_stroke =
        Stroke::new(1.0, if dark { hex(0x3A404B) } else { hex(0xC9CED8) });
    v.widgets.hovered.weak_bg_fill = if dark { hex(0x2C313A) } else { hex(0xE4E8EF) };
    v.widgets.hovered.bg_fill = v.widgets.hovered.weak_bg_fill;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent.gamma_multiply(0.6));
    v.widgets.active.weak_bg_fill = p.accent.gamma_multiply(0.25);
    v.widgets.active.bg_fill = v.widgets.active.weak_bg_fill;
    v
}

/// Set fonts, spacing and both themes; the system chooses which.
pub fn install(ctx: &egui::Context) {
    ctx.set_visuals_of(Theme::Light, visuals(LIGHT, false));
    ctx.set_visuals_of(Theme::Dark, visuals(DARK, true));
    for theme in [Theme::Light, Theme::Dark] {
        ctx.style_mut_of(theme, |style| {
            style.text_styles = [
                (
                    TextStyle::Heading,
                    FontId::new(22.0, FontFamily::Proportional),
                ),
                (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
                (
                    TextStyle::Button,
                    FontId::new(14.5, FontFamily::Proportional),
                ),
                (
                    TextStyle::Small,
                    FontId::new(12.0, FontFamily::Proportional),
                ),
                (
                    TextStyle::Monospace,
                    FontId::new(13.5, FontFamily::Monospace),
                ),
            ]
            .into();
            style.spacing.item_spacing = Vec2::new(8.0, 8.0);
            style.spacing.button_padding = Vec2::new(12.0, 6.0);
            style.spacing.interact_size.y = 30.0;
        });
    }
}

/// A white (or dark) rounded card.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let p = palette(ui.ctx());
    Frame::new()
        .fill(p.surface)
        .stroke(Stroke::new(1.0, p.outline))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A tinted card for a message: `fg` for the edge and title, `bg` behind.
pub fn notice<R>(ui: &mut Ui, fg: Color32, bg: Color32, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(bg)
        .stroke(Stroke::new(1.0, fg.gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(RADIUS))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// A card's title.
pub fn title(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(17.0).strong());
}

/// Small grey text.
pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    let p = palette(ui.ctx());
    ui.label(RichText::new(text.into()).color(p.muted));
}

/// A rounded label: ● ARMED and the like.
pub fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(12, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).strong());
        });
}

/// The main action of a screen.
pub fn primary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let p = palette(ui.ctx());
    let button = egui::Button::new(RichText::new(text).color(p.on_accent).strong())
        .fill(if enabled {
            p.accent
        } else {
            p.accent.gamma_multiply(0.4)
        })
        .min_size(Vec2::new(0.0, 36.0))
        .corner_radius(CornerRadius::same(8));
    ui.add_enabled(enabled, button).clicked()
}

/// Any other action.
pub fn secondary(ui: &mut Ui, text: &str, enabled: bool) -> bool {
    let button = egui::Button::new(text)
        .min_size(Vec2::new(0.0, 36.0))
        .corner_radius(CornerRadius::same(8));
    ui.add_enabled(enabled, button).clicked()
}

/// A label and a value on one line, the label in grey and of fixed width.
pub fn field(ui: &mut Ui, label: &str, value: impl Into<RichText>) {
    let p = palette(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_sized(
            Vec2::new(130.0, 20.0),
            egui::Label::new(RichText::new(label).color(p.muted)),
        );
        ui.add(egui::Label::new(value.into()).wrap());
    });
}

/// Tightens / LOOSENS tags for a change.
pub fn change_tag(ui: &mut Ui, tightening: bool) {
    let p = palette(ui.ctx());
    if tightening {
        pill(ui, "tightens", p.armed, p.armed_soft);
    } else {
        pill(ui, "loosens", p.unarmed, p.unarmed_soft);
    }
}

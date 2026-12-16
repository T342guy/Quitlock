//! The colours, the same tokens as the phone app's
//! (android/app/src/main/res/values*/colors.xml). Each field names the
//! design system's token it holds; every text colour reaches 4.5:1 and
//! every control edge 3:1 on the grounds it is used on.

use eframe::egui::Color32;

/// One theme's colours.
#[derive(Clone, Copy)]
pub struct Palette {
    /// `surface`: behind everything.
    pub bg: Color32,
    /// `surface-raised`: cards and dialogs.
    pub surface: Color32,
    /// `surface-sunken`: wells, tracks and disabled buttons.
    pub sunken: Color32,
    /// `line`: card outlines and dividers, never the only edge of a control.
    pub outline: Color32,
    /// `line-strong`: the edge of a control.
    pub control: Color32,
    /// `ink`: text.
    pub text: Color32,
    /// `ink-muted`: secondary text.
    pub muted: Color32,
    /// `petrol`: the brand, main buttons and links.
    pub accent: Color32,
    /// `on-petrol`: text on `accent`.
    pub on_accent: Color32,
    /// `petrol-soft`: a tinted ground for the selected and the safe.
    pub accent_soft: Color32,
    /// `petrol`, as the colour of "armed".
    pub armed: Color32,
    pub armed_soft: Color32,
    /// `amber-ink`: waiting and caution, as text. "Not armed" itself is `idle`.
    pub unarmed: Color32,
    /// `amber-soft`.
    pub unarmed_soft: Color32,
    /// `amber`: a filling progress bar. Never text.
    pub amber: Color32,
    /// `ink-muted`: not set up, not armed, not connected.
    pub idle: Color32,
    /// `amber-ink`: a countdown, as text.
    pub pending: Color32,
    pub pending_soft: Color32,
    /// `brick`: lowering protection, or what cannot be undone.
    pub danger: Color32,
    pub danger_soft: Color32,
    /// `focus`: the ring around what the keyboard is on.
    pub focus: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

pub const LIGHT: Palette = Palette {
    bg: hex(0xF5F3EE),
    surface: hex(0xFFFFFF),
    sunken: hex(0xEBE8E1),
    outline: hex(0xDDD9D0),
    control: hex(0x7E8789),
    text: hex(0x121A1D),
    muted: hex(0x4E5A5E),
    accent: hex(0x1A4F63),
    on_accent: hex(0xFFFFFF),
    accent_soft: hex(0xDCEAEE),
    armed: hex(0x1A4F63),
    armed_soft: hex(0xDCEAEE),
    unarmed: hex(0x875000),
    unarmed_soft: hex(0xFAEAD0),
    amber: hex(0xE8A23A),
    idle: hex(0x4E5A5E),
    pending: hex(0x875000),
    pending_soft: hex(0xFAEAD0),
    danger: hex(0xA6311E),
    danger_soft: hex(0xF7DDD7),
    focus: hex(0x1A4F63),
};

pub const DARK: Palette = Palette {
    bg: hex(0x0E1416),
    surface: hex(0x162024),
    sunken: hex(0x090D0F),
    outline: hex(0x24323A),
    control: hex(0x5F6E74),
    text: hex(0xECEFEC),
    muted: hex(0xA0ABAE),
    accent: hex(0x79BFCF),
    on_accent: hex(0x06161B),
    accent_soft: hex(0x13323B),
    armed: hex(0x79BFCF),
    armed_soft: hex(0x13323B),
    unarmed: hex(0xF0B14D),
    unarmed_soft: hex(0x3A2A12),
    amber: hex(0xF0B14D),
    idle: hex(0xA0ABAE),
    pending: hex(0xF0B14D),
    pending_soft: hex(0x3A2A12),
    danger: hex(0xF08A74),
    danger_soft: hex(0x3D1B15),
    focus: hex(0xF0B14D),
};

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG relative luminance.
    fn luminance(c: Color32) -> f64 {
        let channel = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.039_28 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(c.r()) + 0.7152 * channel(c.g()) + 0.0722 * channel(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (hi, lo) = {
            let (x, y) = (luminance(a), luminance(b));
            if x > y { (x, y) } else { (y, x) }
        };
        (hi + 0.05) / (lo + 0.05)
    }

    /// Text and controls stay readable in both themes.
    #[test]
    fn text_and_controls_have_enough_contrast() {
        for (name, p) in [("light", LIGHT), ("dark", DARK)] {
            let text = [
                ("text", p.text),
                ("muted", p.muted),
                ("accent", p.accent),
                ("unarmed", p.unarmed),
                ("danger", p.danger),
            ];
            for (fg_name, fg) in text {
                for (bg_name, bg) in [("bg", p.bg), ("surface", p.surface), ("sunken", p.sunken)] {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{name}: {fg_name} on {bg_name} is {c:.2}:1");
                }
            }
            for (fg, bg, what) in [
                (p.on_accent, p.accent, "on_accent on accent"),
                (p.accent, p.accent_soft, "accent on accent_soft"),
                (p.unarmed, p.unarmed_soft, "unarmed on unarmed_soft"),
                (p.danger, p.danger_soft, "danger on danger_soft"),
                (p.text, p.accent_soft, "text on accent_soft"),
                (p.text, p.unarmed_soft, "text on unarmed_soft"),
                (p.muted, p.accent_soft, "muted on accent_soft"),
            ] {
                let c = contrast(fg, bg);
                assert!(c >= 4.5, "{name}: {what} is {c:.2}:1");
            }
            for bg in [p.bg, p.surface] {
                for (what, edge) in [("a control's edge", p.control), ("the focus ring", p.focus)] {
                    let c = contrast(edge, bg);
                    assert!(c >= 3.0, "{name}: {what} is {c:.2}:1");
                }
            }
        }
    }
}

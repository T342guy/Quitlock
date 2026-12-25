//! The colours, the same as the phone app's
//! (android/app/src/main/res/values*/colors.xml), named by what they mean:
//! docs/src/dev/look.md, "Colours". Every text colour reaches 4.5:1 and
//! every control edge 3:1 on the grounds it is used on.

use eframe::egui::Color32;

/// One meaning's colours.
#[derive(Clone, Copy)]
pub struct Tone {
    /// A filled ground, and what is written on it.
    pub fill: Color32,
    pub on_fill: Color32,
    /// A quiet ground, and what is written on it.
    pub soft: Color32,
    pub on_soft: Color32,
    /// Text on an island, a well or the ground.
    pub text: Color32,
}

/// One theme's colours.
#[derive(Clone, Copy)]
pub struct Palette {
    /// Armed, selected, and a screen's main button.
    pub held: Tone,
    /// A countdown, a change waiting, and caution.
    pub waiting: Tone,
    /// Lowering protection, what cannot be undone, and what went wrong.
    pub loosening: Tone,
    /// Neither: not armed, not connected.
    pub idle: Tone,
    /// Behind everything.
    pub ground: Color32,
    /// The rounded panels a page is made of, and dialogs.
    pub island: Color32,
    /// Sunk into an island: fields and lists.
    pub well: Color32,
    /// Any button but the main one.
    pub raised: Color32,
    /// The pointer is over a raised button.
    pub raised_hover: Color32,
    /// The edge of a field or a tick box.
    pub edge: Color32,
    /// Between a table's rows. Islands have no outlines.
    pub hairline: Color32,
    /// Text, quieter text, and labels.
    pub ink: Color32,
    pub ink_soft: Color32,
    pub ink_muted: Color32,
    /// The part of the countdown's ring still to go.
    pub track: Color32,
    /// Over the window while a dialog is open.
    pub scrim: Color32,
    /// The ring around what the keyboard is on.
    pub focus: Color32,
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

const fn tone(fill: u32, on_fill: u32, soft: u32, on_soft: u32, text: u32) -> Tone {
    Tone {
        fill: hex(fill),
        on_fill: hex(on_fill),
        soft: hex(soft),
        on_soft: hex(on_soft),
        text: hex(text),
    }
}

pub const LIGHT: Palette = Palette {
    held: tone(0x5A45F2, 0xFFFFFF, 0xE6E1FF, 0x35219F, 0x4A35DB),
    waiting: tone(0xF08A24, 0x1F1000, 0xFFEBD2, 0x5E2F00, 0x8F4600),
    loosening: tone(0xC4204A, 0xFFFFFF, 0xFFE2E8, 0x7E0E2C, 0xB31A42),
    idle: tone(0xE9E6F4, 0x17151F, 0xE9E6F4, 0x17151F, 0x5D586D),
    ground: hex(0xE6E3F0),
    island: hex(0xFFFFFF),
    well: hex(0xF3F1F9),
    raised: hex(0xE9E6F4),
    raised_hover: hex(0xDDD9EA),
    edge: hex(0x7C7790),
    hairline: hex(0xDDD9EA),
    ink: hex(0x17151F),
    ink_soft: hex(0x443F54),
    ink_muted: hex(0x5D586D),
    track: hex(0xF3DFC6),
    // Premultiplied: rgba(40, 34, 66, .45).
    scrim: Color32::from_rgba_premultiplied(18, 15, 30, 115),
    focus: hex(0x5A45F2),
};

pub const DARK: Palette = Palette {
    held: tone(0x6A56FF, 0xFFFFFF, 0x2A2549, 0xD5CEFF, 0xB3A7FF),
    waiting: tone(0xFFB05C, 0x2A1600, 0x3A2817, 0xFFD9AE, 0xFFB05C),
    loosening: tone(0xFF6B86, 0x2E0410, 0x471B2B, 0xFFC2CD, 0xFF8DA2),
    idle: tone(0x322F3D, 0xF0EEF5, 0x322F3D, 0xF0EEF5, 0xA9A5B4),
    ground: hex(0x0E0D12),
    island: hex(0x1C1A23),
    well: hex(0x121117),
    raised: hex(0x322F3D),
    raised_hover: hex(0x3D394A),
    edge: hex(0x77738A),
    hairline: hex(0x302D3A),
    ink: hex(0xF0EEF5),
    ink_soft: hex(0xC6C2D0),
    ink_muted: hex(0xA9A5B4),
    track: hex(0x3B2C22),
    // Premultiplied: rgba(6, 5, 10, .72).
    scrim: Color32::from_rgba_premultiplied(4, 4, 7, 184),
    focus: hex(0xFFB05C),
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
            let grounds = [("ground", p.ground), ("island", p.island), ("well", p.well)];
            for (fg_name, fg) in [
                ("ink", p.ink),
                ("ink_soft", p.ink_soft),
                ("ink_muted", p.ink_muted),
                ("held", p.held.text),
                ("waiting", p.waiting.text),
                ("loosening", p.loosening.text),
                ("idle", p.idle.text),
            ] {
                for (bg_name, bg) in grounds {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{name}: {fg_name} on {bg_name} is {c:.2}:1");
                }
            }
            for (tone_name, t) in [
                ("held", p.held),
                ("waiting", p.waiting),
                ("loosening", p.loosening),
                ("idle", p.idle),
            ] {
                for (what, fg, bg) in [
                    ("on its fill", t.on_fill, t.fill),
                    ("on its soft ground", t.on_soft, t.soft),
                    ("its text on its soft ground", t.text, t.soft),
                    ("ink on its soft ground", p.ink, t.soft),
                    ("soft ink on its soft ground", p.ink_soft, t.soft),
                    ("muted ink on its soft ground", p.ink_muted, t.soft),
                ] {
                    let c = contrast(fg, bg);
                    assert!(c >= 4.5, "{name}: {tone_name}, {what}, is {c:.2}:1");
                }
            }
            for (what, bg) in [("raised", p.raised), ("raised_hover", p.raised_hover)] {
                let c = contrast(p.ink, bg);
                assert!(c >= 4.5, "{name}: ink on {what} is {c:.2}:1");
            }
            for (bg_name, bg) in grounds {
                for (what, edge) in [("a control's edge", p.edge), ("the focus ring", p.focus)] {
                    let c = contrast(edge, bg);
                    assert!(c >= 3.0, "{name}: {what} on {bg_name} is {c:.2}:1");
                }
            }
        }
    }
}

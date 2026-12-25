//! The fonts: Inter for what is read and JetBrains Mono for titles, timers
//! and codes, built into the program (assets/fonts/README.md). egui's own
//! fonts stay behind them for the symbols they lack. egui has no font
//! weights, so each weight is a family of its own, chosen with [`Weight`].

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{Color32, FontData, FontDefinitions, FontFamily, FontId, RichText};

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-Medium.ttf");
const DISPLAY: &[u8] = include_bytes!("../../assets/fonts/JetBrainsMono-ExtraBold.ttf");

/// How much closer than usual the letters of [`Weight::display`] text sit,
/// as a part of its size: a wide face set large would otherwise fall apart.
const DISPLAY_TRACKING: f32 = -0.035;

/// The family of semibold text: labels, buttons, values.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// The family of large type: page titles, the phone's state and timers.
pub fn display() -> FontFamily {
    FontFamily::Name("display".into())
}

/// QuitLock's fonts first in every family, egui's fonts after it.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let after_sans = fonts.families[&FontFamily::Proportional].clone();
    let after_mono = fonts.families[&FontFamily::Monospace].clone();
    for (name, bytes) in [
        ("inter-regular", REGULAR),
        ("inter-semibold", SEMIBOLD),
        ("jetbrains-mono", MONO),
        ("jetbrains-mono-display", DISPLAY),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(bytes)));
    }
    let first = |name: &str, after: &[String]| {
        let mut list = vec![name.to_owned()];
        list.extend(after.iter().cloned());
        list
    };
    let families = [
        (
            FontFamily::Proportional,
            first("inter-regular", &after_sans),
        ),
        (semibold(), first("inter-semibold", &after_sans)),
        (FontFamily::Monospace, first("jetbrains-mono", &after_mono)),
        (display(), first("jetbrains-mono-display", &after_mono)),
    ];
    fonts.families.extend(families);
    fonts
}

/// `text` as [`Weight::display`] sets it, for a painter.
pub fn display_job(text: String, size: f32, color: Color32) -> LayoutJob {
    let format = TextFormat {
        font_id: FontId::new(size, display()),
        extra_letter_spacing: DISPLAY_TRACKING * size,
        color,
        ..TextFormat::default()
    };
    LayoutJob::single_section(text, format)
}

/// Heavier text. egui's own `strong()` only changes the colour.
pub trait Weight {
    fn semibold(self) -> Self;
    /// Large type of `size`, with its letters set closer.
    fn display(self, size: f32) -> Self;
}

impl Weight for RichText {
    fn semibold(self) -> Self {
        self.family(semibold())
    }

    fn display(self, size: f32) -> Self {
        self.family(display())
            .size(size)
            .extra_letter_spacing(DISPLAY_TRACKING * size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both apps show the same letters: the phone app's copies of the fonts
    /// (android/app/src/main/res/font/) are byte for byte the desktop's.
    #[test]
    fn the_phone_has_the_same_fonts() {
        let phone = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../android/app/src/main/res/font/"
        );
        let pairs = [
            ("inter_regular.ttf", REGULAR),
            ("inter_semibold.ttf", SEMIBOLD),
            ("jetbrains_mono_medium.ttf", MONO),
            ("jetbrains_mono_extrabold.ttf", DISPLAY),
        ];
        for (name, desktop) in pairs {
            let copy = std::fs::read(format!("{phone}{name}")).expect("the phone's font is there");
            assert!(copy == desktop, "{name} differs from the desktop's font");
        }
    }
}

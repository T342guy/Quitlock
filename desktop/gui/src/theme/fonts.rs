//! The fonts: Atkinson Hyperlegible Next and Mono, built into the program
//! (assets/fonts/README.md). egui's own fonts stay behind them for the
//! symbols they lack. egui has no font weights, so semibold and bold are
//! families of their own, chosen with [`Weight`].

use std::sync::Arc;

use eframe::egui::{FontData, FontDefinitions, FontFamily, RichText};

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/AtkinsonHyperlegibleNext-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/AtkinsonHyperlegibleNext-SemiBold.ttf");
const BOLD: &[u8] = include_bytes!("../../assets/fonts/AtkinsonHyperlegibleNext-Bold.ttf");
const MONO: &[u8] = include_bytes!("../../assets/fonts/AtkinsonHyperlegibleMono-Medium.ttf");

/// The family of semibold text: labels, buttons, values.
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}

/// The family of bold text: headings and the phone's state.
pub fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

/// Atkinson first in every family, egui's fonts after it.
pub fn definitions() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let after_sans = fonts.families[&FontFamily::Proportional].clone();
    let after_mono = fonts.families[&FontFamily::Monospace].clone();
    for (name, bytes) in [
        ("atkinson-regular", REGULAR),
        ("atkinson-semibold", SEMIBOLD),
        ("atkinson-bold", BOLD),
        ("atkinson-mono", MONO),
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
            first("atkinson-regular", &after_sans),
        ),
        (semibold(), first("atkinson-semibold", &after_sans)),
        (bold(), first("atkinson-bold", &after_sans)),
        (FontFamily::Monospace, first("atkinson-mono", &after_mono)),
    ];
    fonts.families.extend(families);
    fonts
}

/// Heavier text. egui's own `strong()` only changes the colour.
pub trait Weight {
    fn semibold(self) -> Self;
    fn bold(self) -> Self;
}

impl Weight for RichText {
    fn semibold(self) -> Self {
        self.family(semibold())
    }

    fn bold(self) -> Self {
        self.family(bold())
    }
}

use std::borrow::Cow;

use gpui::{App, FontFeatureTag, FontFeatures, Styled};

pub const SANS: &str = "Inter";
const FIGURES_OF_ONE_WIDTH: FontFeatureTag = FontFeatureTag::expect_valid(*b"tnum");
pub const MONO: &str = "JetBrains Mono";

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/Inter-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/JetBrainsMono-Bold.ttf"),
];

pub trait EvenFigures: Styled {
    fn even_figures(self) -> Self {
        self.font_features(FontFeatures::new([(FIGURES_OF_ONE_WIDTH, 1)]))
    }
}

impl<T: Styled> EvenFigures for T {}

pub fn load_fonts(cx: &App) -> gpui::Result<()> {
    cx.text_system()
        .add_fonts(FONTS.into_iter().map(Cow::Borrowed).collect())
}

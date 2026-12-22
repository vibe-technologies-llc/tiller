use std::borrow::Cow;

use gpui::App;

pub const SANS: &str = "IBM Plex Sans";
pub const MONO: &str = "Lilex";

const FONTS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/Lilex-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/Lilex-Bold.ttf"),
];

pub fn load_fonts(cx: &App) -> gpui::Result<()> {
    cx.text_system()
        .add_fonts(FONTS.into_iter().map(Cow::Borrowed).collect())
}

mod adding;
mod banner;
mod controls;
mod dialogs;
mod fonts;
mod frame;
mod header;
mod keys;
mod navigation;
mod overlays;
mod pages;
mod parts;
mod shell;
mod showcase;
mod skin;

use gpui::App;

use self::{keys::bind_keys, skin::Skin};
pub use self::{
    keys::{Quit, StopNow},
    navigation::Shown,
    parts::icon::Icon,
    shell::{SMALLEST, Shell, USUAL},
};

pub fn prepare(cx: &mut App) {
    if let Err(problem) = fonts::load_fonts(cx) {
        eprintln!("tiller: the bundled fonts could not be loaded: {problem:#}");
    }

    cx.set_global(Skin::from(&tiller_theme::default_theme()));
    bind_keys(cx);
}

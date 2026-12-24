mod adding;
mod assistant;
mod banner;
mod cloudflare;
mod controls;
mod dialogs;
mod fonts;
mod found;
mod frame;
mod header;
mod key_form;
mod keys;
mod navigation;
mod other_address;
mod overlays;
mod pages;
mod parts;
mod setback;
mod shell;
mod showcase;
mod signing;
mod skin;

use gpui::App;

pub use self::{
    keys::Quit,
    navigation::Shown,
    shell::{SMALLEST, Shell, USUAL},
};
use self::{
    keys::bind_keys,
    skin::{HeightColours, Skin},
};

pub fn prepare(cx: &mut App) {
    if let Err(problem) = fonts::load_fonts(cx) {
        eprintln!("tiller: the bundled fonts could not be loaded: {problem:#}");
    }

    let theme = tiller_theme::default_theme();

    cx.set_global(Skin::from(&theme));
    cx.set_global(HeightColours::from(&theme));
    bind_keys(cx);
}

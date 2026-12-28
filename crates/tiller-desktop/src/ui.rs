mod adding;
mod asking;
mod assistant;
mod authority;
mod banner;
mod cloudflare;
mod controls;
mod dialogs;
mod fonts;
mod found;
mod frame;
mod header;
mod in_hand;
mod key_form;
mod keys;
mod navigation;
mod now_printing;
mod other_address;
mod overlays;
mod pages;
mod parts;
mod pressed;
mod printer_face;
mod setback;
mod shell;
mod showcase;
mod signing;
mod skin;
mod stopping;
mod switcher;

use gpui::App;
use tiller_theme::default_theme;

pub use self::{
    keys::Quit,
    navigation::Shown,
    shell::{SMALLEST, Shell, USUAL},
    skin::Skin,
};
use self::{keys::bind_keys, skin::wear};

pub fn prepare(cx: &mut App) {
    if let Err(problem) = fonts::load_fonts(cx) {
        eprintln!("tiller: the bundled fonts could not be loaded: {problem:#}");
    }

    wear(&default_theme(), cx);
    bind_keys(cx);
}

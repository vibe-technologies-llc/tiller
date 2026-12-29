mod app;
mod appearance;
mod banner;
#[cfg(test)]
mod bench;
mod browser;
mod by_hand_bar;
mod controls;
pub mod error;
mod header;
mod in_hand;
pub mod link;
#[cfg(test)]
mod literal_paths;
mod navigation;
mod overview;
mod pages;
mod pane;
pub mod parts;
mod print_bar;
mod routes;
#[cfg(debug_assertions)]
mod showcase;
mod stop_key;
mod switcher;
mod wash;

use leptos::mount::mount_to_body;
use wasm_bindgen::prelude::wasm_bindgen;

#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
    mount_to_body(app::App);
}

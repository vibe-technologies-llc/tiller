use gpui::App;

#[cfg(test)]
pub struct Opened(pub String);

#[cfg(test)]
impl gpui::Global for Opened {}

#[cfg(not(test))]
pub fn open_in_the_browser(page: &str, cx: &mut App) {
    cx.open_url(page);
}

#[cfg(test)]
pub fn open_in_the_browser(page: &str, cx: &mut App) {
    cx.set_global(Opened(page.to_owned()));
}

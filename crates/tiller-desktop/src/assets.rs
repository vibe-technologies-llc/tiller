use std::borrow::Cow;

use gpui::{AssetSource, SharedString};
use tiller_client::Icon;

pub struct Assets;

pub fn path_of(icon: Icon) -> String {
    format!("icons/{}.svg", icon.name())
}

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let drawing = Icon::ALL
            .iter()
            .find(|icon| path_of(**icon) == path)
            .map(|icon| Cow::Borrowed(icon.svg().as_bytes()));

        Ok(drawing)
    }

    fn list(&self, folder: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .iter()
            .map(|icon| path_of(*icon))
            .filter(|path| path.starts_with(folder))
            .map(SharedString::from)
            .collect())
    }
}

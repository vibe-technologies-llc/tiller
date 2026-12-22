use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

use crate::ui::Icon;

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let drawing = Icon::ALL
            .into_iter()
            .find(|icon| icon.path() == path)
            .map(|icon| Cow::Borrowed(icon.drawing()));

        Ok(drawing)
    }

    fn list(&self, folder: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Icon::ALL
            .into_iter()
            .map(Icon::path)
            .filter(|path| path.starts_with(folder))
            .map(SharedString::from)
            .collect())
    }
}

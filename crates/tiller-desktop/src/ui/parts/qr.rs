use gpui::{
    App, Bounds, IntoElement, RenderOnce, Role, SharedString, Window, black, canvas, div, fill,
    point, prelude::*, px, size, white,
};
use tiller_client::QrCode;

const SMALLEST: f32 = 240.0;

#[derive(IntoElement)]
pub struct QrPicture {
    code: QrCode,
    label: SharedString,
}

impl QrPicture {
    pub fn new(code: QrCode, label: impl Into<SharedString>) -> Self {
        Self {
            code,
            label: label.into(),
        }
    }
}

impl RenderOnce for QrPicture {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let modules = f32::from(u16::try_from(self.code.side()).unwrap_or(u16::MAX));
        let module = (SMALLEST / modules).ceil();
        let code = self.code;
        let name = self.label.to_string();

        let dark = canvas(
            |_, _, _| (),
            move |bounds, (), window, _| {
                for (x, y) in code.dark() {
                    let across = f32::from(u16::try_from(x).unwrap_or(u16::MAX));
                    let down = f32::from(u16::try_from(y).unwrap_or(u16::MAX));

                    let corner = bounds.origin + point(px(across * module), px(down * module));

                    window.paint_quad(fill(
                        Bounds::new(corner, size(px(module), px(module))),
                        black(),
                    ));
                }
            },
        );

        div()
            .id("qr")
            .debug_selector(|| name)
            .role(Role::Image)
            .aria_label(self.label)
            .flex_none()
            .size(px(modules * module))
            .bg(white())
            .child(dark.size_full())
    }
}

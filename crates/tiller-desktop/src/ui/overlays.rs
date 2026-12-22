use gpui::{
    AnyView, App, Context, FocusHandle, FontWeight, IntoElement, Render, Role, SharedString,
    Window, div, prelude::*, px,
};
use tiller_client::Notice;

use crate::ui::{
    keys::{self, DIALOG},
    parts::{button::Button, icon::Icon},
    skin::Skin,
};

const MOST_TOASTS: usize = 3;
const DIALOG_WIDTH: f32 = 440.0;
const TOAST_WIDTH: f32 = 400.0;

pub struct Overlays {
    dialog: Option<Dialog>,
    toasts: Vec<Toast>,
    next_toast: usize,
}

struct Dialog {
    title: SharedString,
    body: AnyView,
    inside: FocusHandle,
    opened_from: Option<FocusHandle>,
}

struct Toast {
    id: usize,
    notice: Notice,
    times: usize,
}

impl Overlays {
    pub fn new() -> Self {
        Self {
            dialog: None,
            toasts: Vec::new(),
            next_toast: 0,
        }
    }

    pub fn is_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|dialog| dialog.inside.contains_focused(window, cx))
    }

    pub fn open(
        &mut self,
        title: impl Into<SharedString>,
        body: impl Into<AnyView>,
        first: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opened_from = match self.dialog.take() {
            Some(replaced) => replaced.opened_from,
            None => window.focused(cx),
        };

        self.dialog = Some(Dialog {
            title: title.into(),
            body: body.into(),
            inside: cx.focus_handle(),
            opened_from,
        });
        window.focus(first, cx);
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(closed) = self.dialog.take() else {
            return;
        };

        if let Some(opener) = closed.opened_from {
            window.focus(&opener, cx);
        }

        cx.notify();
    }

    pub fn tell(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let known = self.toasts.iter().position(|toast| toast.notice == notice);

        if let Some(index) = known {
            let mut again = self.toasts.remove(index);

            again.times += 1;
            self.toasts.push(again);
        } else {
            self.toasts.push(Toast {
                id: self.next_toast,
                notice,
                times: 1,
            });
            self.next_toast += 1;
        }

        if self.toasts.len() > MOST_TOASTS {
            self.toasts.remove(0);
        }

        cx.notify();
    }

    #[cfg(test)]
    pub fn told(&self) -> Vec<(String, usize)> {
        self.toasts
            .iter()
            .map(|toast| (toast.notice.words.clone(), toast.times))
            .collect()
    }

    pub fn dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let skin = Skin::of(cx);

        self.dialog.as_ref().map(|dialog| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.0))
                .occlude()
                .bg(skin.backdrop())
                .child(
                    div()
                        .id("dialog")
                        .debug_selector(|| "dialog".to_owned())
                        .track_focus(&dialog.inside)
                        .key_context(DIALOG)
                        .role(Role::Dialog)
                        .aria_label(dialog.title.clone())
                        .on_action(cx.listener(|overlays, _: &keys::Dismiss, window, cx| {
                            overlays.close(window, cx);
                        }))
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .w_full()
                        .max_w(px(DIALOG_WIDTH))
                        .max_h_full()
                        .overflow_y_scroll()
                        .p(px(24.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(skin.border)
                        .bg(skin.panel)
                        .child(
                            div()
                                .text_size(px(18.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(dialog.title.clone()),
                        )
                        .child(dialog.body.clone()),
                )
        })
    }
}

impl Render for Overlays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        let toasts = self.toasts.iter().map(|toast| {
            let id = toast.id;
            let title = match toast.times {
                1 => toast.notice.title.clone(),
                times => format!("{} × {times}", toast.notice.title),
            };

            div()
                .id(id)
                .debug_selector(|| "toast".to_owned())
                .role(Role::Alert)
                .aria_label(format!("{title}. {}", toast.notice.words))
                .occlude()
                .flex()
                .items_start()
                .gap(px(8.0))
                .pt(px(12.0))
                .pb(px(12.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(skin.danger)
                .bg(skin.raised)
                .child(
                    div()
                        .id("toast-text")
                        .flex_1()
                        .min_w_0()
                        .max_h(px(160.0))
                        .overflow_y_scroll()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(toast.notice.words.clone()),
                )
                .child(
                    Button::icon_only("dismiss", "Dismiss", Icon::Close).on_press({
                        let overlays = cx.entity();

                        move |_, cx| {
                            overlays.update(cx, |overlays, cx| {
                                overlays.toasts.retain(|toast| toast.id != id);
                                cx.notify();
                            });
                        }
                    }),
                )
        });

        div()
            .absolute()
            .bottom(px(16.0))
            .right(px(16.0))
            .flex()
            .flex_col()
            .gap(px(8.0))
            .w(px(TOAST_WIDTH))
            .children(toasts)
    }
}

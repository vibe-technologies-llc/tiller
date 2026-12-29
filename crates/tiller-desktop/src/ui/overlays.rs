use gpui::{
    AnyView, App, Context, EntityId, FocusHandle, FontWeight, IntoElement, Render, Role,
    ScrollHandle, SharedString, Window, div, prelude::*, px,
};
use tiller_client::{Notice, Notices};

use crate::ui::{
    parts::{
        button::Button,
        icon::Icon,
        sight::{ScrollsToTheFocus, covers_what_is_below, stays_where_it_is},
    },
    pressed::spend_the_key_down,
    skin::{Sheet as _, Skin},
};

const DIALOG_WIDTH: f32 = 440.0;
const WIDE_DIALOG_WIDTH: f32 = 1600.0;
const TOAST_WIDTH: f32 = 400.0;

pub struct Overlays {
    pub printer: Option<String>,
    dialog: Option<Dialog>,
    beneath: Option<Dialog>,
    notices: Notices,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Room {
    #[default]
    ForWords,
    ForAPicture,
}

struct Dialog {
    title: SharedString,
    room: Room,
    body: AnyView,
    inside: FocusHandle,
    scroll: ScrollHandle,
    opened_from: Option<FocusHandle>,
}

impl Room {
    fn width(self) -> f32 {
        match self {
            Self::ForWords => DIALOG_WIDTH,
            Self::ForAPicture => WIDE_DIALOG_WIDTH,
        }
    }
}

impl Overlays {
    pub fn new() -> Self {
        Self {
            printer: None,
            dialog: None,
            beneath: None,
            notices: Notices::default(),
        }
    }

    pub fn is_open(&self) -> bool {
        self.dialog.is_some()
    }

    pub fn is_showing(&self, body: EntityId) -> bool {
        self.dialog
            .as_ref()
            .is_some_and(|dialog| dialog.body.entity_id() == body)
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
        let title = self.with_the_printer(title.into());

        self.open_with(Room::ForWords, title, body, first, window, cx);
    }

    pub fn open_above(
        &mut self,
        title: impl Into<SharedString>,
        body: impl Into<AnyView>,
        first: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.beneath = self.dialog.take();
        self.open_with(Room::ForWords, title.into(), body, first, window, cx);
    }

    pub fn open_wide(
        &mut self,
        title: impl Into<SharedString>,
        body: impl Into<AnyView>,
        first: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = self.with_the_printer(title.into());

        self.open_with(Room::ForAPicture, title, body, first, window, cx);
    }

    fn with_the_printer(&self, title: SharedString) -> SharedString {
        match &self.printer {
            Some(printer) if title.ends_with('?') => format!("{printer} · {title}").into(),
            _ => title,
        }
    }

    fn open_with(
        &mut self,
        room: Room,
        title: SharedString,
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
            title,
            room,
            body: body.into(),
            inside: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            opened_from,
        });
        spend_the_key_down(window, cx);
        window.focus(first, cx);
        cx.notify();
    }

    pub fn close_everything(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.beneath = None;
        self.close(window, cx);
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(closed) = self.dialog.take() else {
            return;
        };

        spend_the_key_down(window, cx);
        self.dialog = self.beneath.take();

        if let Some(opener) = closed.opened_from {
            window.focus(&opener, cx);
            stays_where_it_is(&opener, cx);
        }

        cx.notify();
    }

    pub fn tell(&mut self, notice: Notice, cx: &mut Context<Self>) {
        self.notices.tell(notice);
        cx.notify();
    }

    pub fn tell_quietly(&mut self, news: Notice, cx: &mut Context<Self>) {
        self.notices.tell_quietly(news);
        cx.notify();
    }

    #[cfg(test)]
    pub fn dialog_scroll(&self) -> Option<ScrollHandle> {
        self.dialog.as_ref().map(|dialog| dialog.scroll.clone())
    }

    #[cfg(test)]
    pub fn dialog_body(&self) -> Option<AnyView> {
        self.dialog.as_ref().map(|dialog| dialog.body.clone())
    }

    #[cfg(test)]
    pub fn question(&self) -> Option<String> {
        self.dialog.as_ref().map(|dialog| dialog.title.to_string())
    }

    #[cfg(test)]
    pub fn told(&self) -> Vec<(String, u32)> {
        self.notices
            .told()
            .iter()
            .map(|told| (told.notice.words.clone(), told.times))
            .collect()
    }

    #[cfg(test)]
    pub fn told_quietly(&self) -> Vec<String> {
        self.notices
            .told()
            .iter()
            .filter(|told| told.is_quiet)
            .map(tiller_client::Told::title)
            .collect()
    }

    pub fn dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let skin = Skin::of(cx);

        self.dialog.as_ref().map(|dialog| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .p(px(16.0))
                .child(ScrollsToTheFocus::new(
                    &dialog.scroll,
                    div()
                        .id("dialog")
                        .debug_selector(|| "dialog".to_owned())
                        .track_focus(&dialog.inside)
                        .role(Role::Dialog)
                        .aria_label(dialog.title.clone())
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .w_full()
                        .max_w(px(dialog.room.width()))
                        .max_h_full()
                        .overflow_y_scroll()
                        .track_scroll(&dialog.scroll)
                        .p(px(24.0))
                        .sheet(skin)
                        .child(
                            div()
                                .text_size(px(20.0))
                                .line_height(px(27.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(dialog.title.clone()),
                        )
                        .child(dialog.body.clone()),
                ))
        })
    }
}

impl Render for Overlays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        let toasts = self.notices.told().iter().map(|told| {
            let id = told.id;
            let title = told.title();
            let (role, rim) = if told.is_quiet {
                (Role::Status, skin.border)
            } else {
                (Role::Alert, skin.danger)
            };

            div()
                .id(("toast", id))
                .debug_selector(|| "toast".to_owned())
                .role(role)
                .aria_label(format!("{title}. {}", told.notice.words))
                .occlude()
                .relative()
                .child(covers_what_is_below())
                .flex()
                .items_start()
                .gap(px(8.0))
                .pt(px(12.0))
                .pb(px(12.0))
                .pl(px(16.0))
                .pr(px(8.0))
                .rounded(px(14.0))
                .border_1()
                .border_color(rim)
                .shadow_lg()
                .bg(skin.raised)
                .child(
                    div()
                        .id("toast-text")
                        .flex_1()
                        .min_w_0()
                        .max_h(px(160.0))
                        .overflow_y_scroll()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                        .child(told.notice.words.clone()),
                )
                .child(
                    Button::icon_only("dismiss", "Dismiss", Icon::Close).on_press({
                        let overlays = cx.entity();

                        move |_, cx| {
                            overlays.update(cx, |overlays, cx| {
                                overlays.notices.dismiss(id);
                                cx.notify();
                            });
                        }
                    }),
                )
        });

        div()
            .absolute()
            .bottom(px(16.0))
            .left(px(16.0))
            .right(px(16.0))
            .flex()
            .flex_col()
            .items_end()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .w_full()
                    .max_w(px(TOAST_WIDTH))
                    .children(toasts),
            )
    }
}

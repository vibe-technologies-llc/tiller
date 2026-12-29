mod seen;
mod sheet;

use gpui::{
    Context, Div, Entity, FocusHandle, IntoElement, Pixels, Render, ScrollHandle, Window, canvas,
    div, prelude::*, px, relative,
};
use tiller_client::{CameraSetup, CamerasBlank, Page, Topic};

use self::{seen::Seen, sheet::Sheet};
use super::{eyes::Eyes, nothing_to_show};
use crate::{
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        pages::title,
        parts::{
            button::{Button, Look},
            kept::Kept,
            sight::StaysAtTheTop,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const TWO_COLUMNS_FROM: f32 = 1100.0;
const SHARE_OF_THE_PICTURE: f32 = 0.6;
const GAP: f32 = 20.0;
const BARE_PADDING: f32 = 15.0;

pub struct OneCamera {
    connection: Entity<Connection>,
    desk: Entity<Desk>,
    title: Watch<Option<String>>,
    blank: Watch<CamerasBlank>,
    seen: Kept<Seen>,
    sheet: Kept<Sheet>,
    scroll: ScrollHandle,
    back: FocusHandle,
    begins_at: Pixels,
}

impl OneCamera {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        uid: &str,
        scroll: ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let connection = &controls.connection;
        let back = cx.focus_handle().tab_stop(true);

        connection.read(cx).set_up_a_camera(uid);
        cx.on_release(|page, cx| page.connection.read(cx).leave_the_camera_settings())
            .detach();
        spend_the_key_down(window, cx);
        window.focus(&back, cx);

        let eyes = cx.new(|cx| Eyes::new(connection, window, cx));
        let seen = cx.new(|cx| Seen::new(controls, &eyes, uid, cx));
        let sheet = cx.new(|cx| Sheet::new(controls, &eyes, uid, window, cx));

        Self {
            title: Watch::new(connection, Feed::Topic(Topic::Cameras), cx, |session| {
                CameraSetup::of(session).map(|setup| setup.title)
            }),
            blank: Watch::new(connection, Feed::Printer, cx, CameraSetup::blank),
            connection: connection.clone(),
            desk: desk.clone(),
            seen: Kept::new(seen, cx),
            sheet: Kept::new(sheet, cx),
            scroll,
            back,
            begins_at: px(0.0),
        }
    }

    #[cfg(test)]
    pub fn seen(&self) -> &Entity<Seen> {
        self.seen.view()
    }

    fn scrolled_past(&self) -> Pixels {
        (-self.scroll.offset().y - self.begins_at).max(px(0.0))
    }

    fn follow_where_it_begins(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (page, scroll) = (cx.weak_entity(), self.scroll.clone());

        canvas(
            move |bounds, window, cx| {
                let begins_at = bounds.top() - scroll.bounds().top() - scroll.offset().y;
                let is_known = page
                    .read_with(cx, |page, _| (page.begins_at - begins_at).abs() < px(1.0))
                    .unwrap_or(true);

                if !is_known {
                    window.defer(cx, move |_, cx| {
                        let _the_page_may_be_gone = page.update(cx, |page, cx| {
                            page.begins_at = begins_at;
                            cx.notify();
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn picture_beside_its_settings(&self, window: &Window, cx: &Context<Self>) -> Div {
        let seen = div()
            .relative()
            .top(self.scrolled_past())
            .block_mouse_except_scroll()
            .bg(Skin::of(cx).ground)
            .child(self.seen.show(window));
        let sheet = div().min_w_0().child(self.sheet.show(window));

        let desk = div()
            .relative()
            .flex()
            .gap(px(GAP))
            .child(self.follow_where_it_begins(cx));

        if is_wide(window) {
            desk.items_start()
                .child(StaysAtTheTop::new(
                    seen.flex_none().w(relative(SHARE_OF_THE_PICTURE)),
                ))
                .child(sheet.flex_1())
        } else {
            desk.flex_col_reverse()
                .child(sheet.w_full())
                .child(StaysAtTheTop::new(seen.w_full()))
        }
    }
}

fn is_wide(window: &Window) -> bool {
    window.viewport_size().width >= px(TWO_COLUMNS_FROM)
}

impl Render for OneCamera {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let desk = self.desk.clone();
        let known_as = self.title.get().clone();

        let back = div().flex().ml(px(-BARE_PADDING)).child(
            Button::new("back", format!("← {}", CameraSetup::BACK))
                .look(Look::Bare)
                .focus(&self.back)
                .on_press(move |_, cx| {
                    desk.update(cx, |desk, cx| desk.open_page(Page::Cameras, cx));
                }),
        );
        let is_there = known_as.is_some();
        let page = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .child(back)
            .child(title(
                known_as.unwrap_or_else(|| Page::Cameras.title().to_owned()),
            ));

        if is_there {
            page.child(self.picture_beside_its_settings(window, cx))
        } else {
            page.child(nothing_to_show(&self.connection, &self.blank.get()))
        }
    }
}

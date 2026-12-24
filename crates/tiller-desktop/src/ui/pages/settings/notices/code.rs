use gpui::{
    App, ClipboardItem, Context, FocusHandle, IntoElement, Render, Window, div, prelude::*, px,
};
use tiller_client::{Phone, ReceiverCode, ReceiverRow};

use super::{super::quiet, tested};
use crate::{
    connection::{Answer, Feed, Outcome, Watch},
    ui::{
        controls::Controls,
        parts::{button::Button, choice::Choice, qr::QrPicture},
        skin::Skin,
    },
};

const GAP: f32 = 12.0;

struct CodeDialog {
    controls: Controls,
    code: ReceiverCode,
    phone: Phone,
    is_copied: bool,
    row: Watch<Option<ReceiverRow>>,
    close: FocusHandle,
}

pub fn open_once_answered(controls: &Controls, answer: Answer, window: &mut Window, cx: &mut App) {
    let controls = controls.clone();

    window
        .spawn(cx, async move |cx| {
            if answer.recv().await == Ok(Outcome::Done) {
                let _the_window_may_be_gone =
                    cx.update(|window, cx| open_if_there(&controls, window, cx));
            }
        })
        .detach();
}

pub fn open_if_there(controls: &Controls, window: &mut Window, cx: &mut App) -> bool {
    let code = controls
        .connection
        .read(cx)
        .read(|session| session.receivers().code().cloned());
    let Some(code) = code else {
        return false;
    };

    let dialog = cx.new(|cx| CodeDialog::new(controls.clone(), code, cx));
    let close = dialog.read(cx).close.clone();

    controls.overlays.update(cx, |overlays, cx| {
        overlays.open(ReceiverCode::TITLE, dialog, &close, window, cx);
    });

    true
}

impl CodeDialog {
    fn new(controls: Controls, code: ReceiverCode, cx: &mut Context<Self>) -> Self {
        let id = code.id.clone();
        let row = Watch::new(&controls.connection, Feed::Printer, cx, move |session| {
            ReceiverRow::all(session)
                .into_iter()
                .find(|row| row.id == id)
        });

        cx.on_release(|dialog, cx| dialog.controls.connection.read(cx).forget_the_code())
            .detach();

        Self {
            controls,
            code,
            phone: Phone::default(),
            is_copied: false,
            row,
            close: cx.focus_handle().tab_stop(true),
        }
    }

    fn phones(&self, cx: &mut Context<Self>) -> Choice {
        let dialog = cx.entity();
        let chosen = Phone::ALL
            .iter()
            .position(|phone| *phone == self.phone)
            .unwrap_or_default();

        Choice::new(
            "phone",
            Phone::CHOICE,
            Phone::ALL.iter().map(|phone| phone.name()),
            chosen,
            move |index, _, cx| {
                if let Some(&phone) = Phone::ALL.get(index) {
                    dialog.update(cx, |dialog, cx| {
                        dialog.phone = phone;
                        cx.notify();
                    });
                }
            },
        )
        .segmented()
    }

    fn address(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let dialog = cx.entity();
        let address = self.code.address().to_owned();
        let label = if self.is_copied {
            ReceiverCode::COPIED
        } else {
            ReceiverCode::COPY
        };

        let copy = Button::new("copy", label).on_press(move |_, cx| {
            dialog.update(cx, |dialog, cx| {
                let address = dialog.code.address().to_owned();

                cx.write_to_clipboard(ClipboardItem::new_string(address));
                dialog.is_copied = true;
                cx.notify();
            });
        });

        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.0))
            .child(div().flex_1().min_w_0().child(address))
            .child(copy)
    }
}

impl Render for CodeDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let row = self.row.get().clone();
        let picture = self
            .code
            .qr(self.phone)
            .map(|code| QrPicture::new(code.clone(), ReceiverCode::PICTURE));
        let warnings = self
            .code
            .warnings
            .iter()
            .map(|warning| div().child(warning.clone()));

        let test = row.as_ref().map(|row| {
            let (controls, test) = (self.controls.clone(), row.test.clone());
            let is_testing = row.tested.as_ref().is_some_and(|test| test.is_under_way);

            Button::new("test", ReceiverRow::TEST)
                .refused(row.test_refused.clone())
                .busy(is_testing)
                .on_press(move |window, cx| controls.press(&test, |_, _| {}, window, cx))
        });
        let shown_test = row
            .as_ref()
            .and_then(|row| row.tested.as_ref())
            .map(|test| tested(test, skin));

        let overlays = self.controls.overlays.clone();
        let close = Button::new("close", ReceiverCode::CLOSE)
            .focus(&self.close)
            .on_press(move |window, cx| {
                overlays.update(cx, |overlays, cx| overlays.close(window, cx));
            });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(ReceiverCode::INSTALL)
            .child(div().flex().child(self.phones(cx)))
            .child(quiet(self.phone.words(), skin))
            .children(picture.map(|picture| div().flex().justify_center().child(picture)))
            .child(self.address(cx))
            .children(self.code.own_server())
            .children(warnings)
            .children(test.map(|test| div().flex().child(test)))
            .children(shown_test)
            .child(quiet(ReceiverCode::ONLY_NOW, skin))
            .child(div().flex().justify_end().child(close))
    }
}

use gpui::{
    ClipboardItem, Context, Entity, FontWeight, IntoElement, Render, Role, SharedString, Window,
    div, prelude::*, px,
};
use tiller_client::{CanRow, DeviceGroup, DeviceRow, MachineDeed};

use super::{Buttons, heading, quiet, with_a_short_name, with_room_below};
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        controls::Controls,
        fonts::EvenFigures as _,
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
        },
        skin::Skin,
    },
};

const BUTTON_INSET: f32 = 15.0;

pub struct DevicesCard {
    controls: Controls,
    groups: Watch<Vec<DeviceGroup>>,
    can: Watch<Vec<CanRow>>,
    looks: Buttons<MachineDeed>,
    copied: Option<String>,
}

fn look_again(connection: Entity<Connection>) -> Button {
    Button::icon_only("look-again", DeviceGroup::LOOK_AGAIN, Icon::Restart)
        .on_press(move |_, cx| connection.read(cx).look_for_devices_again())
}

fn section(title: &'static str) -> gpui::Div {
    div().flex().flex_col().gap(px(8.0)).child(
        div()
            .text_size(px(13.0))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title),
    )
}

impl DevicesCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            groups: Watch::new(connection, Feed::Printer, cx, DeviceGroup::all),
            can: Watch::new(connection, Feed::Printer, cx, CanRow::all),
            looks: Buttons::default(),
            copied: None,
            controls,
        }
    }

    fn row(
        &self,
        id: (SharedString, usize),
        row: &DeviceRow,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let path = row.path.clone().map(|path| {
            let is_copied = self.copied.as_ref() == Some(&path);
            let (card, copied) = (cx.entity(), path.clone());

            let copy = Button::new("copy", "Copy")
                .spoken(Some(format!("Copy {path}").into()))
                .look(Look::Bare)
                .on_press(move |_, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    card.update(cx, |card, cx| {
                        card.copied = Some(copied.clone());
                        cx.notify();
                    });
                });
            let told = div()
                .id("copied")
                .role(Role::Status)
                .aria_label(if is_copied { DeviceRow::COPIED } else { "" })
                .when(is_copied, |told| told.child(quiet(DeviceRow::COPIED, skin)));

            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(8.0))
                .child(
                    div()
                        .min_w_0()
                        .even_figures()
                        .text_size(px(13.0))
                        .child(path),
                )
                .child(div().ml(px(-BUTTON_INSET)).child(copy))
                .child(told)
        });

        div()
            .id(id)
            .role(Role::ListItem)
            .aria_label(format!("{} {}", row.name, row.words))
            .flex()
            .flex_col()
            .child(row.name.clone())
            .when(!row.words.is_empty(), |line| {
                line.child(quiet(row.words.clone(), skin))
            })
            .children(path)
    }

    fn group(&self, group: &DeviceGroup, skin: Skin, cx: &Context<Self>) -> gpui::Div {
        let rows = group
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.row((group.title.into(), index), row, skin, cx));

        section(group.title)
            .when(!group.blank.is_empty(), |section| {
                section.child(quiet(group.blank.clone(), skin))
            })
            .children(rows)
    }

    fn interface(
        &self,
        can: &CanRow,
        look: impl IntoElement,
        skin: Skin,
        cx: &Context<Self>,
    ) -> gpui::Div {
        let boards = can.boards.iter().flatten().enumerate();
        let boards = boards
            .map(|(index, row)| self.row((can.interface.clone().into(), index), row, skin, cx));

        let found = can.found().map(|found| {
            div()
                .id(SharedString::from(format!("found on {}", can.interface)))
                .role(Role::Status)
                .aria_label(found.clone())
                .child(quiet(found, skin))
        });

        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(heading(can.interface.clone(), &can.words, skin))
                    .child(look),
            )
            .children(found)
            .children(boards)
    }
}

impl Render for DevicesCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.looks.follow(
            self.can.get().iter().map(|can| can.deed.clone()),
            |deed, cx| with_a_short_name(&self.controls, deed, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let (groups, can) = (self.groups.get(), self.can.get());

        let has_any = !groups.is_empty() || !can.is_empty();

        let bus = (!can.is_empty()).then(|| {
            section(CanRow::TITLE).children(
                can.iter()
                    .zip(self.looks.shown())
                    .map(|(can, look)| self.interface(can, look, skin, cx)),
            )
        });

        with_room_below(has_any.then(|| {
            Card::new(DeviceGroup::TITLE)
                .tool(look_again(self.controls.connection.clone()))
                .children(groups.iter().map(|group| self.group(group, skin, cx)))
                .children(bus)
        }))
    }
}

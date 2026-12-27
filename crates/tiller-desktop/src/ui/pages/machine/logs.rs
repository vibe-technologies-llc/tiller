use gpui::{Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{LogRow, Logs, MachineDeed, Page, Topic};

use super::{heading, quiet, with_room_below};
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    desk::Desk,
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        pages::files::FilesDesk,
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
        },
        skin::Skin,
    },
};

pub struct LogsCard {
    desk: Entity<Desk>,
    files: FilesDesk,
    logs: Watch<Option<Logs>>,
    roll_over: Entity<ActionButton>,
}

impl LogsCard {
    pub fn new(
        controls: &Controls,
        desk: &Entity<Desk>,
        files: &FilesDesk,
        cx: &mut Context<Self>,
    ) -> Self {
        let deed = MachineDeed::RollKlippersLogOver.action();

        Self {
            desk: desk.clone(),
            files: files.clone(),
            logs: Watch::new(
                &controls.connection,
                Feed::Topic(Topic::Files),
                cx,
                |session| Logs::of(session, seconds_east),
            ),
            roll_over: cx.new(|cx| ActionButton::new(controls.clone(), deed, Look::Plain, cx)),
        }
    }

    fn line(&self, index: usize, row: &LogRow, skin: Skin) -> impl IntoElement + use<> {
        let LogRow {
            path,
            name,
            size,
            changed,
        } = row.clone();
        let files = self.files.clone();
        let label = format!("Download {name}");

        div()
            .id(("log", index))
            .role(Role::ListItem)
            .aria_label(format!("{name}, {size}, {changed}"))
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(heading(name, &changed, skin))
            .child(div().even_figures().text_size(px(13.0)).child(size))
            .child(
                Button::icon_only("download", label, Icon::Download)
                    .on_press(move |_, cx| files.fetch(path.clone(), cx)),
            )
    }

    fn older(&self, words: &str) -> impl IntoElement + use<> {
        let (desk, files) = (self.desk.clone(), self.files.clone());

        div().flex().child(
            Button::new("older", words.to_owned())
                .look(Look::Bare)
                .on_press(move |_, cx| {
                    if let Some(folder) = Logs::folder() {
                        files.open_at(folder, cx);
                        desk.update(cx, |desk, cx| desk.open_page(Page::Files, cx));
                    }
                }),
        )
    }
}

impl Render for LogsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        let card = self.logs.get().as_ref().map(|logs| {
            let rows = logs
                .rows
                .iter()
                .enumerate()
                .map(|(index, row)| self.line(index, row, skin));

            Card::new(Logs::TITLE)
                .when_some(logs.free.clone(), |card, free| {
                    card.tool(quiet(free, skin).pr(px(8.0)))
                })
                .children(logs.blank.clone().map(|blank| quiet(blank, skin)))
                .child(
                    div()
                        .id("logs")
                        .role(Role::List)
                        .flex()
                        .flex_col()
                        .gap(px(12.0))
                        .children(rows),
                )
                .children(logs.older.as_ref().map(|older| self.older(older)))
                .child(div().flex().child(self.roll_over.clone()))
        });

        with_room_below(card)
    }
}

use gpui::{Context, Entity, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Notice, OverviewRow, format};
use tiller_link::{Address, LinkError};

use super::state_line;
use crate::{
    clock::{seconds_east, since_the_epoch},
    connection::{Connection, Feed, Watch},
    desk::Desk,
    preferences::SavedPrinter,
    ui::{
        controls::Controls,
        fonts::EvenFigures as _,
        parts::{
            button::Button,
            icon::{Glyph, Icon},
            kept::Kept,
            progress::Progress,
            sight::{KeepsInSight as _, a_stop},
        },
        skin::{Sheet as _, Skin},
        stopping::StopButton,
    },
};

pub struct Overview {
    desk: Entity<Desk>,
    tiles: Vec<Kept<Tile>>,
}

struct Tile {
    desk: Entity<Desk>,
    address: Address,
    watched: Result<(Entity<Connection>, Watch<OverviewRow>), LinkError>,
    stop_button: Entity<StopButton>,
}

impl Overview {
    pub fn new(desk: &Entity<Desk>, controls: &Controls, cx: &mut Context<Self>) -> Self {
        let printers = desk.read(cx).printers().to_vec();
        let tiles = printers
            .iter()
            .map(|printer| {
                let tile = cx.new(|cx| Tile::new(desk, printer, controls, cx));

                Kept::new(tile, cx)
            })
            .collect();

        cx.observe(desk, |_, _, cx| cx.notify()).detach();

        Self {
            desk: desk.clone(),
            tiles,
        }
    }
}

impl Tile {
    fn new(
        desk: &Entity<Desk>,
        printer: &SavedPrinter,
        controls: &Controls,
        cx: &mut Context<Self>,
    ) -> Self {
        let address = printer.address.0.clone();
        let watching_since = since_the_epoch();

        let watched = if controls.connection.read(cx).address() == &address {
            Ok(controls.connection.clone())
        } else {
            desk.update(cx, |desk, cx| desk.follow(printer, cx))
                .inspect(|connection| {
                    let overlays = controls.overlays.clone();

                    cx.subscribe(connection, move |tile, _, notice: &Notice, cx| {
                        let mut notice = notice.clone();

                        notice.title = format!("{} · {}", tile.name(cx), notice.title);
                        overlays.update(cx, |overlays, cx| overlays.tell(notice, cx));
                    })
                    .detach();
                })
        }
        .map(|connection| {
            let row = Watch::new(&connection, Feed::Printer, cx, move |session| {
                OverviewRow::of(session, watching_since, seconds_east)
            });

            cx.observe(&connection, |_, _, cx| cx.notify()).detach();
            (connection, row)
        });

        cx.observe(desk, |_, _, cx| cx.notify()).detach();

        Self {
            desk: desk.clone(),
            address,
            watched,
            stop_button: cx.new(|_| StopButton::new(desk.clone(), controls.overlays.clone())),
        }
    }

    fn name(&self, cx: &gpui::App) -> String {
        self.desk
            .read(cx)
            .is_known(&self.address)
            .map_or_else(|| self.address.to_string(), |printer| printer.name.clone())
    }
}

impl Render for Overview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let columns = if window.viewport_size().width >= px(1050.0) {
            2
        } else {
            1
        };
        let open = self
            .desk
            .read(cx)
            .shown()
            .map(|printer| OverviewRow::header_stop(&printer.name));

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .children(open.map(|words| div().text_color(Skin::of(cx).muted).child(words)))
            .children(self.tiles.chunks(columns).map(|tiles| {
                div().flex().gap(px(16.0)).children(
                    tiles
                        .iter()
                        .map(|tile| div().flex_1().min_w_0().child(tile.show(window))),
                )
            }))
    }
}

impl Render for Tile {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let name = self.name(cx);
        let desk = self.desk.clone();
        let address = self.address.clone();

        let open = Button::new("open", "Open")
            .spoken(Some(OverviewRow::open(&name).into()))
            .on_press(move |_, cx| desk.update(cx, |desk, cx| desk.show(address.clone(), cx)));
        let head = div()
            .flex()
            .items_center()
            .gap(px(12.0))
            .child(Glyph::new(Icon::Printer))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(17.0)).truncate().child(name.clone()))
                    .child(
                        div()
                            .text_color(skin.muted)
                            .truncate()
                            .child(self.address.to_string()),
                    ),
            )
            .child(open);
        let card = div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(14.0))
            .p(px(16.0))
            .sheet(skin)
            .child(head);

        let (connection, row) = match &self.watched {
            Ok(watched) => watched,

            Err(problem) => {
                return card
                    .child(stop_for(&name, None, true, &self.stop_button, window, cx))
                    .child(format::sentence(&problem.to_string()));
            }
        };
        let reason = connection.read(cx).standing().problem().map(|problem| {
            if problem.is_answered_by_signing_in() {
                OverviewRow::SIGN_IN.to_owned()
            } else {
                format::sentence(&problem.to_string())
            }
        });
        let row = row.get();
        let job = row.job.as_ref().map(|job| {
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(div().truncate().child(job.name.clone()))
                .child(Progress::new("Print", job.progress, job.tone))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .even_figures()
                        .child(job.share.clone())
                        .child(OverviewRow::left(job)),
                )
        });
        let temperatures = row.temperatures.iter().map(|(name, reading)| {
            div()
                .flex()
                .gap(px(8.0))
                .justify_between()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(skin.muted)
                        .child(name.clone()),
                )
                .child(div().even_figures().child(reading.clone()))
        });
        let state = format!("{name} · {}", row.state);

        let button = stop_for(
            &name,
            Some(connection.clone()),
            row.stop_refused.is_some(),
            &self.stop_button,
            window,
            cx,
        );

        card.child(state_line(row.state, row.tone, skin).debug_selector(|| state))
            .child(button)
            .when(!row.words.is_empty(), |card| card.child(row.words.clone()))
            .children(reason)
            .children(job)
            .children(temperatures)
    }
}

fn stop_for(
    name: &str,
    target: Option<Entity<Connection>>,
    refused: bool,
    button: &Entity<StopButton>,
    window: &mut Window,
    cx: &mut gpui::App,
) -> impl IntoElement + use<> {
    let skin = Skin::of(cx);
    let stop = OverviewRow::stop(name);
    let selector = stop.clone();
    let (name, button) = (name.to_owned(), button.clone());

    div()
        .id("stop")
        .debug_selector(|| selector)
        .role(Role::Button)
        .aria_label(stop.clone())
        .aria_disabled(refused)
        .keeps_in_sight(&a_stop("stop", window, cx))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.0))
        .h(px(48.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.danger)
        .cursor_pointer()
        .focus_visible(|button| skin.ring_in(skin.text, button))
        .when(!refused, |button| {
            button.bg(skin.danger).text_color(skin.ground)
        })
        .when(refused, |button| button.text_color(skin.muted))
        .on_click(move |_, window, cx| {
            if let Some(target) = &target {
                button.update(cx, |button, cx| {
                    button.press(target, Some(&name), refused, window, cx);
                });
            }
        })
        .child(Glyph::new(Icon::Stop))
        .child(div().min_w_0().truncate().child(stop))
}

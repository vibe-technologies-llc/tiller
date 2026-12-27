use gpui::{
    App, Context, Entity, IntoElement, Pixels, Render, Role, SharedString, WeakEntity, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, Channel, DashboardCard, Lamp, QuickLights, Session, ShownLight, Tint};

use super::{ONE_LINE_FROM, fold, follow_what_there_is, grid, is_wide, old_tag};
use crate::{
    connection::{Answer, Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::Controls,
        pages::lights::QuickStrips,
        parts::{
            button::Button,
            card::Card,
            choice::Choice,
            glow::Glow,
            kept::Kept,
            number_field::{NumberField, Settled},
            room::follow_the_width,
            slider::Slider,
            switch::HeldSwitch,
        },
        skin::Skin,
    },
};

const TINTS_IN_A_ROW: u16 = 4;

pub struct LightsCard {
    controls: Controls,
    lamps: Watch<Vec<Lamp>>,
    shared: Watch<Option<SharedString>>,
    is_old: Watch<bool>,
    pub rows: Vec<Kept<LampRow>>,
    strips: Entity<QuickStrips>,
    has_strips: Watch<bool>,
}

pub struct LampRow {
    connection: Entity<Connection>,
    lamp: Lamp,
    whole: Watch<ShownLight>,
    refused: Watch<Option<SharedString>>,
    shared: Watch<Option<SharedString>>,
    switch: Entity<HeldSwitch>,
    part: Part,
    number: Entity<NumberField>,
    led_numbered: f64,
    is_open: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

struct Part {
    led: Option<usize>,
    shown: Watch<ShownLight>,
    brightness: Entity<Slider>,
    channels: Vec<(Channel, Entity<Slider>)>,
}

impl LightsCard {
    pub fn new(controls: Controls, desk: &Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            lamps: Watch::new(connection, Feed::Printer, cx, Lamp::all),
            shared: Watch::new(connection, Feed::Printer, cx, shared_refusal),
            is_old: Watch::new(connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            rows: Vec::new(),
            strips: cx.new(|cx| QuickStrips::new(&controls, desk, cx)),
            has_strips: Watch::new(connection, Feed::Lights, cx, |session| {
                QuickLights::of(session).is_some()
            }),
            controls,
        }
    }
}

fn shared_refusal(session: &Session) -> Option<SharedString> {
    Lamp::shared_refusal(session).map(Into::into)
}

impl LampRow {
    fn new(
        connection: &Entity<Connection>,
        lamp: Lamp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let asked = lamp.clone();
        let row = cx.weak_entity();
        let turn = move |is_on, _: &mut Window, cx: &mut App| {
            press(&row, cx, |lamp, _, session| lamp.switched(session, is_on))
        };
        let number = cx.new(|cx| NumberField::new(Lamp::ONE, 1.0, lamp.numbered(), "", window, cx));

        cx.subscribe(&number, |row, _, Settled(number), cx| {
            row.led_numbered = *number;
            row.aim_at(Some(row.lamp.led_numbered(*number)), cx);
        })
        .detach();
        cx.observe_self(Self::pass_on).detach();

        let mut row = Self {
            whole: follow_the_light(connection, &lamp, None, cx),
            refused: Watch::new(connection, Feed::Printer, cx, move |session| {
                asked.refusal(session).map(Into::into)
            }),
            shared: Watch::new(connection, Feed::Printer, cx, shared_refusal),
            switch: cx.new(|cx| HeldSwitch::new(lamp.name.clone(), false, turn, cx)),
            part: Part::of(connection, &lamp, None, cx),
            number,
            led_numbered: 1.0,
            is_open: false,
            connection: connection.clone(),
            lamp,
            #[cfg(test)]
            times_drawn: 0,
        };

        row.pass_on(cx);
        row
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let shown = self.part.shown.get();
        let refused = self.refused.get().clone();
        let shared = self.shared.get().clone();
        let is_on = self.whole.get().is_on;

        self.switch.update(cx, |switch, cx| {
            switch.report(is_on, cx);
            switch.refuse(refused.clone(), cx);
        });
        self.part.brightness.update(cx, |slider, cx| {
            slider.report(shown.brightness, cx);
            slider.refuse(refused.clone(), cx);
            slider.say_above(shared.clone(), cx);
        });

        for (channel, slider) in &self.part.channels {
            slider.update(cx, |slider, cx| {
                slider.report(shown.share_of(*channel), cx);
                slider.refuse(refused.clone(), cx);
                slider.say_above(shared.clone(), cx);
            });
        }
    }

    fn aim_at(&mut self, led: Option<usize>, cx: &mut Context<Self>) {
        if self.part.led != led {
            self.part = Part::of(&self.connection, &self.lamp, led, cx);
            self.pass_on(cx);
            cx.notify();
        }
    }

    fn fit_into(&mut self, width: Pixels, cx: &mut Context<Self>) {
        let is_in_one_line = width >= px(ONE_LINE_FROM);
        let mut has_changed = false;

        for slider in self.sliders() {
            has_changed |= slider.update(cx, |slider, cx| {
                slider.stand_in_one_line(is_in_one_line, cx)
            });
        }

        if has_changed {
            cx.notify();
        }
    }

    fn sliders(&self) -> impl Iterator<Item = &Entity<Slider>> {
        let channels = self.part.channels.iter().map(|(_, slider)| slider);

        [&self.part.brightness].into_iter().chain(channels)
    }

    fn turn_over(&mut self, cx: &mut Context<Self>) {
        self.is_open = !self.is_open;
        self.aim_at(None, cx);
        cx.notify();
    }

    fn which(&self, cx: &Context<Self>) -> impl IntoElement {
        let row = cx.entity();
        let one = self.part.led.is_some();

        div()
            .flex()
            .flex_col()
            .gap(px(12.0))
            .child(Choice::new(
                "which",
                Lamp::WHICH,
                Lamp::PARTS,
                usize::from(one),
                move |part, _, cx| {
                    row.update(cx, |row, cx| {
                        let led = (part == 1).then(|| row.lamp.led_numbered(row.led_numbered));

                        row.aim_at(led, cx);
                    });
                },
            ))
            .when(one, |which| which.child(self.number.clone()))
    }

    fn tints(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let tints = self.lamp.tints(self.part.led);
        let refused = self.refused.get().clone();

        let buttons = tints.iter().map(|&tint| {
            let row = cx.weak_entity();

            Button::new(tint.label(), tint.label())
                .glowing(tint.glow())
                .filling(true)
                .refused(refused.clone())
                .on_press(move |_, cx| tint_it(&row, tint, cx))
        });

        (!tints.is_empty()).then(|| grid(TINTS_IN_A_ROW, buttons).gap(px(8.0)))
    }

    fn colours(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_uneven = self.part.led.is_none() && !self.part.shown.get().is_even;
        let columns = if is_wide(window) { 1 } else { 2 };
        let channels = self.part.channels.iter().map(|(_, slider)| slider.clone());

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .when(self.lamp.leds > 1, |colours| colours.child(self.which(cx)))
            .when(is_uneven, |colours| {
                colours.child(div().text_color(skin.muted).child(Lamp::UNEVEN))
            })
            .children(self.tints(cx))
            .when(!self.part.channels.is_empty(), |colours| {
                colours.child(grid(columns, channels).gap_x(px(32.0)).gap_y(px(8.0)))
            })
    }
}

impl Part {
    fn of(
        connection: &Entity<Connection>,
        lamp: &Lamp,
        led: Option<usize>,
        cx: &mut Context<LampRow>,
    ) -> Self {
        let slider = |label: String, release: Release, cx: &mut Context<LampRow>| {
            let row = cx.weak_entity();
            let released = move |percent, _: &mut Window, cx: &mut App| release(&row, percent, cx);

            cx.new(|cx| Slider::new(label, 0.0, Lamp::SCALE, Lamp::UNIT, released, cx))
        };
        let channels = if lamp.has_colours() {
            lamp.channels(led)
        } else {
            Vec::new()
        };

        Self {
            led,
            shown: follow_the_light(connection, lamp, led, cx),
            brightness: slider(Lamp::brightness_label(led), Box::new(dim), cx),
            channels: channels
                .into_iter()
                .map(|channel| {
                    let mix: Release =
                        Box::new(move |row, percent, cx| mix(row, channel, percent, cx));

                    (channel, slider(channel.label().to_owned(), mix, cx))
                })
                .collect(),
        }
    }
}

type Release = Box<dyn Fn(&WeakEntity<LampRow>, f64, &mut App) -> Option<Answer>>;

fn follow_the_light(
    connection: &Entity<Connection>,
    lamp: &Lamp,
    led: Option<usize>,
    cx: &mut Context<LampRow>,
) -> Watch<ShownLight> {
    let object = lamp.object.clone();

    Watch::new(
        connection,
        Feed::Object(object.clone()),
        cx,
        move |session| ShownLight::of(session, &object, led),
    )
}

fn dim(row: &WeakEntity<LampRow>, percent: f64, cx: &mut App) -> Option<Answer> {
    press(row, cx, |lamp, led, session| {
        lamp.dimmed_to(session, led, percent)
    })
}

fn mix(row: &WeakEntity<LampRow>, channel: Channel, percent: f64, cx: &mut App) -> Option<Answer> {
    press(row, cx, |lamp, led, session| {
        lamp.with(session, led, channel, percent)
    })
}

fn tint_it(row: &WeakEntity<LampRow>, tint: Tint, cx: &mut App) {
    let _the_dot_shows_what_came_of_it = press(row, cx, |lamp, led, session| {
        lamp.tinted(session, led, tint)
    });
}

fn press(
    row: &WeakEntity<LampRow>,
    cx: &mut App,
    action: impl FnOnce(&Lamp, Option<usize>, &Session) -> Action,
) -> Option<Answer> {
    let row = row.upgrade()?;

    let connection = row.read(cx).connection.clone();
    let action = connection.read(cx).read(|session| {
        let LampRow { lamp, part, .. } = row.read(cx);

        action(lamp, part.led, session)
    });

    connection.update(cx, |connection, cx| connection.press(&action, cx))
}

impl Render for LightsCard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        follow_what_there_is(
            &mut self.rows,
            &self.lamps.get(),
            |row| &row.lamp,
            |lamp, cx| LampRow::new(&self.controls.connection, lamp, window, cx),
            cx,
        );

        let skin = Skin::of(cx);
        let rows = self.rows.iter().enumerate().map(|(index, row)| {
            div()
                .when(index > 0, |lamp| {
                    lamp.pt(px(16.0)).border_t_1().border_color(skin.border)
                })
                .child(row.show(window))
        });

        Card::new(DashboardCard::Lights.title())
            .said_once(self.shared.get().clone())
            .when(*self.is_old.get(), |card| card.tool(old_tag(skin)))
            .children(rows)
            .when(*self.has_strips.get(), |card| {
                card.child(
                    div()
                        .when(!self.rows.is_empty(), |strips| {
                            strips.pt(px(16.0)).border_t_1().border_color(skin.border)
                        })
                        .child(self.strips.clone()),
                )
            })
    }
}

impl Render for LampRow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let row = cx.entity();
        let more = self.lamp.has_more_to_set().then(|| {
            fold(
                Button::new("more", self.lamp.more())
                    .spoken(Some(
                        format!("{} of {}", self.lamp.more(), self.lamp.name).into(),
                    ))
                    .expanded(self.is_open)
                    .on_press(move |_, cx| row.update(cx, LampRow::turn_over)),
            )
        });

        div()
            .id("lamp")
            .role(Role::Group)
            .aria_label(self.lamp.name.clone())
            .w_full()
            .flex()
            .flex_col()
            .gap(px(4.0))
            .relative()
            .child(follow_the_width(Self::fit_into, cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(Glow::new(self.whole.get().glow))
                    .child(div().flex_1().min_w_0().child(self.switch.clone())),
            )
            .child(self.part.brightness.clone())
            .children(more)
            .when(self.is_open, |lamp| lamp.child(self.colours(window, cx)))
    }
}

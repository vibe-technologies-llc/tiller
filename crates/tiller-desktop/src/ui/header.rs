use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Role, SharedString,
    Window, div, prelude::*, px,
};
use tiller_client::{Action, STOP_KEY, Session, ShownJob, Tone};

use crate::{
    assistant::Assistant,
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::refusal_of,
        fonts::MONO,
        parts::{
            button::Button,
            icon::{Glyph, Icon},
            menu::Menu,
            progress::Progress,
            sight::KeepsInSight as _,
            tooltip::Tooltip,
        },
        skin::Skin,
    },
};

const ONE_ROW_FROM: f32 = 1100.0;
const PRINTER_WIDTH: f32 = 196.0;
const JOB_WIDTH: f32 = 640.0;
const SHARE_WIDTH: f32 = 64.0;
const TEMPERATURE_WIDTH: f32 = 76.0;
const TARGET_WIDTH: f32 = 64.0;

pub struct Header {
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    assistants: Vec<String>,
    printers: Entity<Menu>,
    state: Watch<(Tone, &'static str)>,
    job: Watch<Option<ShownJob>>,
    heaters: Watch<Vec<(String, String)>>,
    is_old: Watch<bool>,
    stop_refused: Watch<Option<SharedString>>,
    readouts: Vec<Entity<HeaterReadout>>,
    connection: Entity<Connection>,
    pub focus: FocusHandle,
    stop: FocusHandle,
}

struct HeaterReadout {
    object: String,
    name: SharedString,
    shown: Watch<ShownHeater>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct ShownHeater {
    temperature: String,
    target: String,
    is_on: bool,
    is_old: bool,
}

impl ShownHeater {
    fn of(session: &Session, object: &str) -> Self {
        let known = session.known();
        let heater = known.printer.heater(object);
        let degrees = known.printer.units().degrees;

        Self {
            temperature: degrees.temperature(heater.map(|heater| heater.temperature)),
            target: degrees.target(heater.map(|heater| heater.target)),
            is_on: heater.is_some_and(tiller_client::Heater::is_on),
            is_old: known.old_since.is_some(),
        }
    }
}

impl Header {
    pub fn new(
        desk: Entity<Desk>,
        assistant: Entity<Assistant>,
        connection: Entity<Connection>,
        printers: Entity<Menu>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&desk, |_, _, cx| cx.notify()).detach();
        cx.observe(&connection, |_, _, cx| cx.notify()).detach();
        cx.observe(&assistant, |header, assistant, cx| {
            let assistants = assistant.read(cx).clients();

            if header.assistants != assistants {
                header.assistants = assistants;
                cx.notify();
            }
        })
        .detach();

        Self {
            state: Watch::new(&connection, Feed::Printer, cx, |session| {
                let summary = session.summary();

                (summary.tone, summary.headline)
            }),
            job: Watch::new(&connection, Feed::Printer, cx, ShownJob::of),
            heaters: Watch::new(&connection, Feed::Printer, cx, |session| {
                session
                    .known()
                    .printer
                    .heaters()
                    .iter()
                    .map(|heater| (heater.object.clone(), heater.name.clone()))
                    .collect()
            }),
            is_old: Watch::new(&connection, Feed::Printer, cx, |session| {
                session.known().old_since.is_some()
            }),
            stop_refused: refusal_of(&connection, Action::EmergencyStop, cx),
            readouts: Vec::new(),
            desk,
            assistants: assistant.read(cx).clients(),
            assistant,
            printers,
            connection,
            focus: cx.focus_handle(),
            stop: cx.focus_handle().tab_stop(true),
        }
    }

    fn follow_the_heaters(&mut self, cx: &mut Context<Self>) {
        let heaters = self.heaters.get();
        let is_the_same = heaters.len() == self.readouts.len()
            && heaters
                .iter()
                .zip(&self.readouts)
                .all(|((object, _), readout)| *object == readout.read(cx).object);

        if is_the_same {
            return;
        }

        let readouts = heaters
            .iter()
            .map(|(object, name)| {
                let (object, name) = (object.clone(), name.clone());

                cx.new(|cx| HeaterReadout::new(&self.connection, object, name, cx))
            })
            .collect();

        drop(heaters);
        self.readouts = readouts;
    }

    fn place(&self, skin: Skin, cx: &Context<Self>) -> Option<AnyElement> {
        let connection = self.connection.read(cx);
        let place = connection.place().filter(|_| connection.leads_outside())?;

        Some(
            div()
                .id("place")
                .debug_selector(|| place.label().to_owned())
                .role(Role::Status)
                .aria_label(place.label())
                .flex_none()
                .tooltip(Tooltip::build(place.sentence(), None))
                .text_size(px(13.0))
                .line_height(px(18.0))
                .text_color(skin.muted)
                .child(place.label())
                .into_any_element(),
        )
    }

    fn printer(&self, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let (tone, words) = *self.state.get();

        div()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(4.0))
            .w(px(PRINTER_WIDTH))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(4.0))
                    .child(div().min_w_0().child(self.printers.clone()))
                    .children(self.place(skin, cx)),
            )
            .child(
                div()
                    .id("state")
                    .role(Role::Status)
                    .aria_label(words)
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .px(px(8.0))
                    .text_size(px(13.0))
                    .line_height(px(18.0))
                    .text_color(skin.muted)
                    .child(
                        div()
                            .flex_none()
                            .size(px(8.0))
                            .rounded_full()
                            .bg(skin.tone(tone)),
                    )
                    .child(div().min_w_0().truncate().child(words)),
            )
            .into_any_element()
    }

    fn job(&self, is_narrow: bool, skin: Skin) -> AnyElement {
        let job = self.job.get();
        let ink = if *self.is_old.get() {
            skin.muted
        } else {
            skin.text
        };

        let shown = job.as_ref().map(|job| {
            div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .when(!is_narrow, |column| column.max_w(px(JOB_WIDTH)))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(20.0))
                        .text_color(ink)
                        .child(div().flex_1().min_w_0().truncate().child(job.name.clone()))
                        .children(job.left.as_ref().map(|left| {
                            div()
                                .flex()
                                .flex_none()
                                .gap(px(6.0))
                                .text_size(px(13.0))
                                .text_color(skin.muted)
                                .child(div().font_family(MONO).child(left.clone()))
                                .child("left")
                        }))
                        .child(
                            div()
                                .flex_none()
                                .min_w(px(SHARE_WIDTH))
                                .text_right()
                                .font_family(MONO)
                                .child(job.share.clone()),
                        ),
                )
                .child(Progress::new("Print", job.progress, job.tone))
        });

        div().flex_1().min_w_0().children(shown).into_any_element()
    }

    fn sign_of_an_assistant(&self, is_narrow: bool) -> Option<AnyElement> {
        if self.assistants.is_empty() {
            return None;
        }

        let assistant = self.assistant.clone();
        let words = format!(
            "{} connected to tiller. Press to end it.",
            match &self.assistants[..] {
                [only] => format!("{only} is"),
                several => format!("{} are", several.join(" and ")),
            }
        );
        let button = if is_narrow {
            Button::icon_only("end-assistant", words.clone(), Icon::Assistant)
        } else {
            Button::new("end-assistant", "Assistant")
                .icon(Icon::Assistant)
                .spoken(Some(words.clone().into()))
        };

        Some(
            div()
                .id("assistant-sign")
                .debug_selector(|| "assistant-sign".to_owned())
                .flex_none()
                .when(!is_narrow, |sign| sign.tooltip(Tooltip::build(words, None)))
                .child(button.on_press(move |_, cx| {
                    assistant.update(cx, Assistant::end);
                }))
                .into_any_element(),
        )
    }

    fn stop(&self, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let refused = self.stop_refused.get().clone();
        let is_out_of_reach = refused.is_some();
        let connection = self.connection.clone();
        let desk = self.desk.read(cx);
        let name = desk
            .shown()
            .filter(|_| desk.printers().len() > 1)
            .map(|printer| tiller_client::OverviewRow::stop(&printer.name));
        let ink = if is_out_of_reach {
            skin.muted
        } else {
            skin.ground
        };

        div()
            .id("emergency-stop")
            .debug_selector(|| "emergency-stop".to_owned())
            .keeps_in_sight(&self.stop)
            .role(Role::Button)
            .aria_label(
                name.clone()
                    .unwrap_or_else(|| Action::EmergencyStop.label()),
            )
            .aria_keyshortcuts(STOP_KEY.spelled_out)
            .aria_disabled(is_out_of_reach)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .min_w(px(104.0))
            .h(px(48.0))
            .px(px(14.0))
            .rounded(px(6.0))
            .border_1()
            .cursor_pointer()
            .text_color(ink)
            .focus_visible(|button| skin.ring_in(skin.text, button))
            .when(is_out_of_reach, |button| button.border_color(skin.border))
            .when(!is_out_of_reach, |button| {
                button
                    .border_color(skin.danger)
                    .bg(skin.danger)
                    .hover(|button| button.border_color(skin.text))
            })
            .when_some(refused, |button, reason| {
                button.tooltip(Tooltip::build(reason, None))
            })
            .on_click(move |_, _, cx| {
                connection.update(cx, |connection, cx| {
                    connection.emergency_stop(cx);
                });
            })
            .child(Glyph::new(Icon::Stop))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(15.0))
                            .line_height(px(18.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .max_w(px(190.0))
                            .truncate()
                            .child(name.unwrap_or_else(|| "Stop".to_owned())),
                    )
                    .child(
                        div()
                            .text_size(px(11.0))
                            .line_height(px(14.0))
                            .child(STOP_KEY.shown),
                    ),
            )
            .into_any_element()
    }
}

impl Render for Header {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_the_heaters(cx);

        let skin = Skin::of(cx);
        let is_narrow = window.viewport_size().width < px(ONE_ROW_FROM);

        let job = self.job(is_narrow, skin);
        let has_a_job = self.job.get().is_some();
        let has_a_sign = !self.assistants.is_empty();

        let heaters = div()
            .id("temperatures")
            .role(Role::List)
            .aria_label("Temperatures")
            .flex()
            .gap(px(20.0))
            .min_w_0()
            .overflow_x_scroll()
            .children(self.readouts.iter().cloned());

        let first_row = div()
            .flex()
            .items_center()
            .gap(px(24.0))
            .child(self.printer(skin, cx));

        div()
            .id("header")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .gap(px(10.0))
            .min_h(px(72.0))
            .py(px(10.0))
            .pl(px(12.0))
            .pr(px(16.0))
            .border_b_1()
            .border_color(skin.border)
            .bg(skin.panel)
            .map(|header| {
                if is_narrow {
                    header
                        .child(
                            first_row
                                .when(has_a_sign, |row| row.gap(px(12.0)))
                                .child(
                                    div()
                                        .flex()
                                        .flex_1()
                                        .justify_end()
                                        .children(self.sign_of_an_assistant(true)),
                                )
                                .child(heaters)
                                .child(self.stop(skin, cx)),
                        )
                        .when(has_a_job, |header| {
                            header.child(div().flex().pl(px(8.0)).child(job))
                        })
                } else {
                    header.child(
                        first_row
                            .child(job)
                            .children(self.sign_of_an_assistant(false))
                            .child(heaters.flex_none())
                            .child(self.stop(skin, cx)),
                    )
                }
            })
    }
}

impl HeaterReadout {
    fn new(
        connection: &Entity<Connection>,
        object: String,
        name: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let read = object.clone();

        Self {
            shown: Watch::new(
                connection,
                Feed::Object(object.clone()),
                cx,
                move |session| ShownHeater::of(session, &read),
            ),
            object,
            name: name.into(),
        }
    }
}

impl Render for HeaterReadout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let shown = self.shown.get();

        let name = if shown.is_old {
            format!("{}, old", self.name)
        } else {
            self.name.to_string()
        };
        let ink = match (shown.is_old, shown.is_on) {
            (true, _) => skin.muted,
            (false, true) => skin.heat,
            (false, false) => skin.text,
        };

        div()
            .id("heater")
            .role(Role::ListItem)
            .aria_label(format!(
                "{name}: {}, target {}",
                shown.temperature, shown.target
            ))
            .flex()
            .flex_col()
            .flex_none()
            .child(
                div()
                    .text_size(px(12.0))
                    .line_height(px(17.0))
                    .text_color(skin.muted)
                    .whitespace_nowrap()
                    .child(name),
            )
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap(px(8.0))
                    .font_family(MONO)
                    .whitespace_nowrap()
                    .child(
                        div()
                            .min_w(px(TEMPERATURE_WIDTH))
                            .text_size(px(15.0))
                            .text_color(ink)
                            .child(shown.temperature.clone()),
                    )
                    .child(
                        div()
                            .min_w(px(TARGET_WIDTH))
                            .text_size(px(12.0))
                            .text_color(skin.muted)
                            .child(format!("/ {}", shown.target)),
                    ),
            )
    }
}

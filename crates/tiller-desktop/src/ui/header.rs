use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, OperatingSystem, Render,
    Role, SharedString, Window, div, prelude::*, px,
};
use tiller_client::{
    Action, OverviewRow, STOP_KEY, SWITCH_KEY, SWITCH_KEY_ON_A_MAC, Session, Switcher,
};

use crate::{
    assistant::Assistant,
    connection::{Connection, Feed, Watch},
    desk::Desk,
    ui::{
        controls::refusal_of,
        fonts::EvenFigures as _,
        frame::{holds_the_window, window_controls},
        keys::OpenSwitcher,
        navigation::Navigation,
        overlays::Overlays,
        parts::{
            button::Button,
            icon::{Glyph, Icon, lifted_beside_an_icon},
            sight::KeepsInSight as _,
            tooltip::Tooltip,
        },
        printer_face::PrinterFace,
        skin::Skin,
        stopping::StopButton,
    },
};

const WORDS_FROM: f32 = 1200.0;
const PRINTER_WIDTH: f32 = 196.0;
const TEMPERATURE_WIDTH: f32 = 64.0;
const TARGET_WIDTH: f32 = 56.0;

pub struct Header {
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    assistants: Vec<String>,
    face: Entity<PrinterFace>,
    heaters: Watch<Vec<(String, String)>>,
    stop_refused: Watch<Option<SharedString>>,
    readouts: Vec<Entity<HeaterReadout>>,
    connection: Entity<Connection>,
    pub focus: FocusHandle,
    stop: FocusHandle,
    stop_button: Entity<StopButton>,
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
    pub const HEIGHT: f32 = 64.0;

    pub fn new(
        desk: Entity<Desk>,
        assistant: Entity<Assistant>,
        connection: Entity<Connection>,
        face: Entity<PrinterFace>,
        overlays: Entity<Overlays>,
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
            heaters: Watch::new(&connection, Feed::Printer, cx, |session| {
                session
                    .known()
                    .printer
                    .heaters()
                    .iter()
                    .map(|heater| (heater.object.clone(), heater.name.clone()))
                    .collect()
            }),
            stop_refused: refusal_of(&connection, Action::EmergencyStop, cx),
            readouts: Vec::new(),
            stop_button: cx.new(|_| StopButton::new(desk.clone(), overlays)),
            desk,
            assistants: assistant.read(cx).clients(),
            assistant,
            face,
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

    fn switcher_button(is_narrow: bool, os: OperatingSystem) -> AnyElement {
        let keys = if os == OperatingSystem::Mac {
            SWITCH_KEY_ON_A_MAC
        } else {
            SWITCH_KEY
        };
        let button = if is_narrow {
            Button::icon_only("switcher", Switcher::BUTTON, Icon::Search)
        } else {
            Button::new("switcher", Switcher::BUTTON).icon(Icon::Search)
        };

        div()
            .debug_selector(|| "switcher".to_owned())
            .flex_none()
            .child(
                button
                    .keys(keys)
                    .told_below_the_header()
                    .on_press(|window, cx| {
                        window.dispatch_action(Box::new(OpenSwitcher), cx);
                    }),
            )
            .into_any_element()
    }

    fn stop(&self, skin: Skin, cx: &Context<Self>) -> AnyElement {
        let refused = self.stop_refused.get().clone();
        let is_out_of_reach = refused.is_some();
        let connection = self.connection.clone();
        let desk = self.desk.read(cx);
        let name = desk
            .shown()
            .filter(|_| desk.printers().len() > 1)
            .map(|printer| printer.name.clone());
        let named = name.as_deref().map(OverviewRow::stop);
        let button = self.stop_button.clone();
        let spoken = named
            .clone()
            .unwrap_or_else(|| Action::EmergencyStop.label());
        let ink = if is_out_of_reach {
            skin.muted
        } else {
            skin.ground
        };

        let (told, keys) = match refused {
            Some(reason) => (reason, None),
            None => (spoken.clone().into(), Some(STOP_KEY.shown.into())),
        };

        div()
            .id("emergency-stop")
            .debug_selector(|| "emergency-stop".to_owned())
            .keeps_in_sight(&self.stop)
            .role(Role::Button)
            .aria_label(spoken.clone())
            .aria_keyshortcuts(STOP_KEY.spelled_out)
            .aria_disabled(is_out_of_reach)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.0))
            .h(px(40.0))
            .pl(px(14.0))
            .pr(px(18.0))
            .rounded_full()
            .border_1()
            .cursor_pointer()
            .text_color(ink)
            .focus_visible(|button| skin.ring_in(skin.text, button))
            .when(is_out_of_reach, |button| {
                button.border_color(skin.clear()).bg(skin.sunken())
            })
            .when(!is_out_of_reach, |button| {
                button
                    .border_color(skin.danger)
                    .bg(skin.danger)
                    .hover(|button| button.border_color(skin.text))
            })
            .tooltip(Tooltip::build(told, keys))
            .on_click(move |_, window, cx| {
                button.update(cx, |button, cx| {
                    button.press(&connection, name.as_deref(), is_out_of_reach, window, cx);
                });
            })
            .child(Glyph::new(Icon::Stop))
            .child(
                lifted_beside_an_icon(named.unwrap_or_else(|| "Stop".to_owned()))
                    .max_w(px(190.0))
                    .truncate()
                    .text_size(px(15.0))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .into_any_element()
    }
}

impl Render for Header {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.follow_the_heaters(cx);

        let skin = Skin::of(cx);
        let holds_the_printer = Navigation::is_narrow(window);
        let is_short_of_room = window.viewport_size().width < px(WORDS_FROM);

        let heaters = div()
            .id("temperatures")
            .role(Role::List)
            .aria_label("Temperatures")
            .flex()
            .gap(px(24.0))
            .min_w_0()
            .overflow_x_scroll()
            .children(self.readouts.iter().cloned());
        let handle = div()
            .flex()
            .flex_1()
            .items_center()
            .min_w_0()
            .h_full()
            .when(holds_the_printer, Styled::justify_end)
            .child(heaters);
        let printer = holds_the_printer.then(|| {
            div()
                .flex_none()
                .w(px(PRINTER_WIDTH))
                .child(self.face.clone())
        });

        div()
            .id("header")
            .track_focus(&self.focus)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.0))
            .h(px(Self::HEIGHT))
            .pl(px(if holds_the_printer { 12.0 } else { 24.0 }))
            .pr(px(16.0))
            .children(printer)
            .child(holds_the_window(handle, window))
            .children(self.sign_of_an_assistant(is_short_of_room))
            .child(Self::switcher_button(
                is_short_of_room,
                cx.platform_info().os,
            ))
            .child(self.stop(skin, cx))
            .children(window_controls(window))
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
                    .even_figures()
                    .whitespace_nowrap()
                    .child(
                        div()
                            .min_w(px(TEMPERATURE_WIDTH))
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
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

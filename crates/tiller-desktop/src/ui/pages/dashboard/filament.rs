use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, Role, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use tiller_client::{FilamentSensor, Session, Tone};

use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        parts::{switch::HeldSwitch, tooltip::Tooltip},
        skin::Skin,
    },
};

pub const ROW: f32 = 44.0;
const GAP: f32 = 12.0;

pub struct FilamentRow {
    object: String,
    sensor: Watch<Option<FilamentSensor>>,
    refused: Watch<Option<SharedString>>,
    is_old: Watch<bool>,
    switch: Entity<HeldSwitch>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl FilamentRow {
    pub fn new(controls: &Controls, object: String, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let watched = object.clone();
        let asked = object.clone();

        let sensor = Watch::new(
            connection,
            Feed::Object(object.clone()),
            cx,
            move |session| find(session, &watched),
        );
        let refused = Watch::new(
            connection,
            Feed::Object(object.clone()),
            cx,
            move |session| {
                find(session, &asked).and_then(|sensor| sensor.refusal(session).map(Into::into))
            },
        );
        let is_old = Watch::new(connection, Feed::Object(object.clone()), cx, |session| {
            session.known().old_since.is_some()
        });
        let (name, is_enabled) = sensor.get().as_ref().map_or_else(
            || (String::new(), false),
            |sensor| (sensor.name.clone(), sensor.is_enabled),
        );

        let link = connection.clone();
        let switched = object.clone();

        let turn = move |is_on, _: &mut Window, cx: &mut App| {
            let action = link
                .read(cx)
                .read(|session| find(session, &switched).map(|sensor| sensor.turned(is_on)))?;

            link.update(cx, |connection, cx| connection.press(&action, cx))
        };
        let switch = cx.new(|cx| HeldSwitch::new(name, is_enabled, turn, cx).named_beside());

        cx.observe_self(Self::pass_on).detach();

        let mut row = Self {
            object,
            sensor,
            refused,
            is_old,
            switch,
            #[cfg(test)]
            times_drawn: 0,
        };

        row.pass_on(cx);
        row
    }

    pub fn object(&self) -> &str {
        &self.object
    }

    fn pass_on(&mut self, cx: &mut Context<Self>) {
        let sensor = self.sensor.get();
        let refused = self.refused.get().clone();

        self.switch.update(cx, |switch, cx| {
            if let Some(sensor) = sensor.as_ref() {
                switch.rename(sensor.name.clone(), cx);
                switch.report(sensor.is_enabled, cx);
            }

            switch.refuse(refused, cx);
        });
    }
}

fn find(session: &Session, object: &str) -> Option<FilamentSensor> {
    FilamentSensor::all(session)
        .into_iter()
        .find(|sensor| sensor.object == object)
}

pub fn filament_line(
    sensor: &FilamentSensor,
    is_old: bool,
    switch: AnyElement,
    skin: Skin,
) -> Stateful<Div> {
    let name = SharedString::from(sensor.name.clone());
    let words = sensor.words();
    let tone = if is_old { Tone::Quiet } else { sensor.tone() };
    let spoken = format!("{name}: {words}");
    let selector = format!("filament {spoken}");

    div()
        .id(SharedString::from(sensor.object.clone()))
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(spoken)
        .w_full()
        .h(px(ROW))
        .flex()
        .items_center()
        .gap(px(GAP))
        .border_t_1()
        .border_color(skin.border)
        .whitespace_nowrap()
        .child(
            div()
                .id(SharedString::from(format!(
                    "filament-name-{}",
                    sensor.object
                )))
                .flex_1()
                .min_w_0()
                .truncate()
                .tooltip(Tooltip::build(name.clone(), None))
                .when(is_old, |name| name.text_color(skin.muted))
                .child(name),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(
                    div()
                        .flex_none()
                        .size(px(8.0))
                        .rounded_full()
                        .bg(skin.tone(tone)),
                )
                .child(words),
        )
        .child(div().flex_none().child(switch))
}

impl Render for FilamentRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let Some(sensor) = self.sensor.get().clone() else {
            return div().into_any_element();
        };

        filament_line(
            &sensor,
            *self.is_old.get(),
            self.switch.clone().into_any_element(),
            Skin::of(cx),
        )
        .into_any_element()
    }
}

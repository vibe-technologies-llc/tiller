use gpui::{
    Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div, prelude::*, px,
};
use tiller_client::{Action, Measuring, MeshDeed, ProbeWay, Tone, Topic};

use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::Look,
            card::Card,
            choice::Choice,
            labelled::Labelled,
            progress::Progress,
            text_field::{TextField, TextFieldEvent},
        },
        skin::Skin,
    },
};

pub struct MeasureCard {
    profile: Entity<TextField>,
    way: ProbeWay,
    ways: Watch<Vec<ProbeWay>>,
    refusal: Watch<Option<SharedString>>,
    measuring: Watch<Option<Measuring>>,
    measure: Entity<ActionButton>,
    _typing: Subscription,
}

impl MeasureCard {
    pub fn new(controls: &Controls, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;
        let profile = cx.new(|cx| {
            let mut field = TextField::new(MeshDeed::KEEP_AS, "", window, cx);

            field.set_text(MeshDeed::USUAL_PROFILE.to_owned(), cx);
            field
        });
        let ways = Watch::new(connection, Feed::Printer, cx, |session| {
            ProbeWay::all_of(session.printer())
        });
        let way = ways.get().first().copied().unwrap_or_default();
        let deed = deed(MeshDeed::USUAL_PROFILE, way);

        Self {
            _typing: cx.subscribe_in(&profile, window, |card, _, event, window, cx| match event {
                TextFieldEvent::Changed => card.aim(cx),

                TextFieldEvent::Submitted => {
                    card.measure
                        .update(cx, |measure, cx| measure.press(window, cx));
                }

                TextFieldEvent::Left => {}
            }),
            profile,
            way,
            ways,
            refusal: Watch::new(connection, Feed::Printer, cx, |session| {
                Measuring::refusal(session).map(Into::into)
            }),
            measuring: Watch::new(connection, Feed::Topic(Topic::Mesh), cx, Measuring::of),
            measure: cx.new(|cx| {
                ActionButton::new(controls.clone(), Action::Mesh(deed), Look::Primary, cx)
            }),
        }
    }

    fn aim(&mut self, cx: &mut Context<Self>) {
        let action = Action::Mesh(self.deed(cx));
        let label = action.label();

        self.measure
            .update(cx, |measure, cx| measure.turn_into(action, &label, cx));
        cx.notify();
    }

    fn deed(&self, cx: &Context<Self>) -> MeshDeed {
        deed(self.profile.read(cx).text(), self.way)
    }
}

fn deed(profile: &str, way: ProbeWay) -> MeshDeed {
    MeshDeed::Measure {
        profile: profile.to_owned(),
        way,
    }
}

impl Render for MeasureCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let ways = self.ways.get().clone();

        if let Some(&usual) = ways.first()
            && !ways.contains(&self.way)
        {
            self.way = usual;

            let action = Action::Mesh(self.deed(cx));
            let label = action.label();

            self.measure
                .update(cx, |measure, cx| measure.turn_into(action, &label, cx));
        }

        let choice = (ways.len() > 1).then(|| {
            let card = cx.entity();
            let chosen = ways
                .iter()
                .position(|way| *way == self.way)
                .unwrap_or_default();
            let names: Vec<_> = ways.iter().map(|way| way.label()).collect();

            div().flex().child(
                Choice::new(
                    "way",
                    ProbeWay::LABEL,
                    names,
                    chosen,
                    move |index, _, cx| {
                        card.update(cx, |card, cx| {
                            card.way = ways[index];
                            card.aim(cx);
                        });
                    },
                )
                .segmented(),
            )
        });
        let progress = self.measuring.get().as_ref().map(|measuring| {
            let selector = measuring.words.clone();

            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .debug_selector(|| selector)
                        .child(measuring.words.clone()),
                )
                .children(
                    measuring
                        .share
                        .map(|share| Progress::new(Measuring::NAME, share, Tone::Good)),
                )
        });

        Card::new(Measuring::TITLE)
            .children(
                self.refusal
                    .get()
                    .clone()
                    .map(|words| div().text_color(skin.muted).child(words)),
            )
            .child(
                Labelled::new(MeshDeed::KEEP_AS, &self.profile)
                    .problem(self.deed(cx).problem_with_the_name()),
            )
            .children(choice)
            .child(div().flex().child(self.measure.clone()))
            .children(progress)
    }
}

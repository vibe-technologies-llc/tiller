use gpui::{AnyElement, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};
use tiller_client::{Action, CameraFold, CameraSetup, Topic};

use crate::{
    connection::{Answer, Heard},
    ui::{
        controls::{ActionButton, Controls},
        pages::cameras::{eyes::Eyes, knobs::Knobs},
        parts::{
            button::{Button, Look},
            card::Card,
        },
        skin::Skin,
    },
};

const GAP: f32 = 16.0;
const EDGE_OF_A_BARE_BUTTON: f32 = 15.0;

pub struct Sheet {
    controls: Controls,
    eyes: Entity<Eyes>,
    uid: String,
    setup: Option<CameraSetup>,
    first: Entity<Knobs>,
    folds: Vec<Entity<Knobs>>,
    open: Vec<&'static str>,
    deeds: Option<[Entity<ActionButton>; 2]>,
    #[cfg(test)]
    pub times_drawn: usize,
}

fn changing(
    controls: &Controls,
    eyes: &Entity<Eyes>,
    uid: &str,
) -> impl Fn(&Action, &mut gpui::App) -> Option<Answer> + 'static {
    let (connection, eyes, uid) = (
        controls.connection.clone(),
        eyes.downgrade(),
        uid.to_owned(),
    );

    move |action, cx| {
        let _the_page_may_be_gone = eyes.update(cx, |eyes, cx| eyes.try_the_video_again(&uid, cx));

        connection.update(cx, |connection, cx| connection.press(action, cx))
    }
}

impl Sheet {
    pub fn new(
        controls: &Controls,
        eyes: &Entity<Eyes>,
        uid: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe_in(
            &controls.connection,
            window,
            |sheet, _, Heard(changes), window, cx| {
                if changes.is_about(Topic::Cameras) {
                    sheet.look_again(window, cx);
                }
            },
        )
        .detach();

        let mut sheet = Self {
            first: Self::knobs(controls, eyes, uid, cx),
            controls: controls.clone(),
            eyes: eyes.clone(),
            uid: uid.to_owned(),
            setup: None,
            folds: Vec::new(),
            open: Vec::new(),
            deeds: None,
            #[cfg(test)]
            times_drawn: 0,
        };

        sheet.look_again(window, cx);
        sheet
    }

    fn knobs(
        controls: &Controls,
        eyes: &Entity<Eyes>,
        uid: &str,
        cx: &mut Context<Self>,
    ) -> Entity<Knobs> {
        let knobs = cx.new(|_| Knobs::new(changing(controls, eyes, uid)));

        cx.observe(&knobs, |_, _, cx| cx.notify()).detach();
        knobs
    }

    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let setup = self.controls.connection.read(cx).read(CameraSetup::of);

        if self.setup == setup {
            return;
        }

        if let Some(setup) = &setup {
            self.fill_the_knobs(setup, window, cx);
            self.fill_the_deeds(setup, cx);
        }

        self.setup = setup;
        cx.notify();
    }

    fn fill_the_knobs(&mut self, setup: &CameraSetup, window: &mut Window, cx: &mut Context<Self>) {
        while self.folds.len() < setup.folds.len() {
            let knobs = Self::knobs(&self.controls, &self.eyes, &self.uid, cx);

            self.folds.push(knobs);
        }

        self.folds.truncate(setup.folds.len());
        self.first
            .update(cx, |knobs, cx| knobs.show(&setup.first, window, cx));

        for (knobs, fold) in self.folds.iter().zip(&setup.folds) {
            knobs.update(cx, |knobs, cx| knobs.show(&fold.settings, window, cx));
        }
    }

    fn fill_the_deeds(&mut self, setup: &CameraSetup, cx: &mut Context<Self>) {
        let actions = [
            (setup.switch.clone(), Look::Plain),
            (setup.remove.clone(), Look::Danger),
        ];

        if let Some(buttons) = &self.deeds {
            for (button, (action, _)) in buttons.iter().zip(actions) {
                let label = action.label();

                button.update(cx, |button, cx| button.turn_into(action, &label, cx));
            }

            return;
        }

        self.deeds = Some(actions.map(|(action, look)| {
            let button = cx.new(|cx| ActionButton::new(self.controls.clone(), action, look, cx));

            cx.observe(&button, |_, _, cx| cx.notify()).detach();
            button
        }));
    }

    fn turn_the_fold(&mut self, title: &'static str, cx: &mut Context<Self>) {
        let before = self.open.len();

        self.open.retain(|open| *open != title);

        if self.open.len() == before {
            self.open.push(title);
        }

        cx.notify();
    }

    fn inside(&self, fold: &CameraFold, knobs: &Entity<Knobs>, skin: Skin) -> impl IntoElement {
        let words = fold
            .words
            .iter()
            .map(|words| div().text_color(skin.muted).child(words.clone()));

        let deed = fold.deed.clone().map(|(label, action)| {
            let change = changing(&self.controls, &self.eyes, &self.uid);

            Button::new("fold deed", label).on_press(move |_, cx| {
                let _a_refusal_is_told_elsewhere = change(&action, cx);
            })
        });
        let encoders = fold.can_try_the_encoders_again().then(|| {
            let connection = self.controls.connection.clone();

            Button::new("encoders", CameraSetup::TRY_ENCODERS)
                .look(Look::Bare)
                .on_press(move |_, cx| connection.read(cx).try_the_encoders_again())
        });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .pt(px(8.0))
            .pb(px(GAP))
            .children(words)
            .child(knobs.clone())
            .children(deed.map(|deed| div().flex().child(deed)))
            .children(
                encoders
                    .map(|encoders| div().flex().ml(-px(EDGE_OF_A_BARE_BUTTON)).child(encoders)),
            )
    }

    fn fold(
        &self,
        fold: &CameraFold,
        knobs: &Entity<Knobs>,
        skin: Skin,
        cx: &Context<Self>,
    ) -> AnyElement {
        let title = fold.title;
        let is_open = self.open.contains(&title);
        let sheet = cx.weak_entity();

        let turn = Button::new(title, title)
            .look(Look::Bare)
            .expanded(is_open)
            .on_press(move |_, cx| {
                let _the_page_may_be_gone =
                    sheet.update(cx, |sheet, cx| sheet.turn_the_fold(title, cx));
            });

        div()
            .id(title)
            .border_t_1()
            .border_color(skin.border)
            .pt(px(8.0))
            .child(div().flex().ml(-px(EDGE_OF_A_BARE_BUTTON)).child(turn))
            .children(is_open.then(|| self.inside(fold, knobs, skin)))
            .into_any_element()
    }
}

impl Render for Sheet {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let folds: Vec<_> = self
            .setup
            .iter()
            .flat_map(|setup| &setup.folds)
            .zip(&self.folds)
            .map(|(fold, knobs)| self.fold(fold, knobs, skin, cx))
            .collect();
        let deeds = self.deeds.as_ref().map(|deeds| {
            div()
                .flex()
                .flex_wrap()
                .gap(px(8.0))
                .pt(px(GAP))
                .border_t_1()
                .border_color(skin.border)
                .children(deeds.clone())
        });

        Card::new(CameraSetup::SETTINGS)
            .child(self.first.clone())
            .children(folds)
            .children(deeds)
    }
}

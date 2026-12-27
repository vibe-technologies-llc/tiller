use gpui::{
    AnyElement, Context, Div, FontWeight, IntoElement, Role, div, prelude::*, px, relative,
};
use tiller_client::{Action, CodeInk, Session, ThemeForm};
use tiller_theme::{HEIGHTS, LINES, Theme, Token};

use super::form_dialog::{FieldOf, Form, FormDialog};
use crate::ui::{
    fonts::MONO,
    parts::{choice::Choice, labelled::Labelled, text_field::Lettering},
    skin::{CodeColours, HeightColours, Skin, paint},
};

const GAP: f32 = 16.0;

impl Form for ThemeForm {
    const BACK: &'static str = Self::BACK;
    const SAVE: &'static str = Self::SAVE;

    fn title(&self) -> &'static str {
        self.title()
    }

    fn fields(&self) -> Vec<FieldOf<Self>> {
        let name = FieldOf {
            label: Self::NAME.into(),
            example: "",
            text: self.name().to_owned(),
            lettering: Lettering::Words,
            is_masked: false,
            take: Box::new(Self::type_name),
        };
        let colours = tokens().map(|token| FieldOf {
            label: Self::label(token).into(),
            example: "",
            text: self.text(token).to_owned(),
            lettering: Lettering::Figures,
            is_masked: false,
            take: Box::new(move |form: &mut Self, text| form.type_colour(token, text)),
        });

        [name].into_iter().chain(colours).collect()
    }

    fn enter(&mut self, session: &Session) -> Option<Action> {
        self.enter(session)
    }

    fn draw(dialog: &FormDialog<Self>, cx: &mut Context<FormDialog<Self>>) -> AnyElement {
        let skin = Skin::of(cx);
        let form = &dialog.form;
        let Some((name, colours)) = dialog.fields.split_first() else {
            return gpui::Empty.into_any_element();
        };

        let mut colours = colours.iter();

        let groups: Vec<_> = Self::GROUPS
            .into_iter()
            .map(|(title, tokens)| {
                let fields = tokens.iter().zip(colours.by_ref()).map(|(token, field)| {
                    div()
                        .w(relative(0.5))
                        .p(px(GAP / 2.0))
                        .flex()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_none()
                                .mt(px(25.0))
                                .size(px(38.0))
                                .rounded(px(10.0))
                                .border_1()
                                .border_color(skin.border)
                                .bg(paint(form.colour(*token))),
                        )
                        .child(
                            div().flex_1().min_w_0().child(
                                Labelled::new(Self::label(*token), field)
                                    .problem(form.colour_problem(*token)),
                            ),
                        )
                });

                div()
                    .id(title)
                    .role(Role::Group)
                    .aria_label(title)
                    .flex()
                    .flex_col()
                    .child(title)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_start()
                            .m(px(-GAP / 2.0))
                            .mt(px(0.0))
                            .children(fields),
                    )
            })
            .collect();

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_color(skin.muted).child(Self::ABOUT))
            .child(Labelled::new(Self::NAME, name).problem(dialog.problem(Self::problem, cx)))
            .child(scheme(form, cx))
            .child(theme_sample(form.preview()))
            .children(form.faint().map(|words| {
                div()
                    .text_size(px(13.0))
                    .text_color(skin.warning)
                    .child(words)
            }))
            .children(groups)
            .into_any_element()
    }
}

fn tokens() -> impl Iterator<Item = Token> {
    ThemeForm::GROUPS
        .into_iter()
        .flat_map(|(_, tokens)| tokens.iter().copied())
}

fn scheme(form: &ThemeForm, cx: &Context<FormDialog<ThemeForm>>) -> impl IntoElement + use<> {
    let dialog = cx.entity();
    let chosen = ThemeForm::SCHEMES
        .iter()
        .position(|(scheme, _)| *scheme == form.scheme())
        .unwrap_or_default();

    Choice::new(
        "scheme",
        ThemeForm::SCHEME,
        ThemeForm::SCHEMES.map(|(_, name)| name),
        chosen,
        move |index, _, cx| {
            dialog.update(cx, |dialog, cx| {
                dialog.form.choose_scheme(ThemeForm::SCHEMES[index].0);
                cx.notify();
            });
        },
    )
}

pub fn theme_sample(theme: &Theme) -> impl IntoElement + use<> {
    let (skin, heights) = (Skin::from(theme), HeightColours::from(theme));
    let inks = CodeColours::from(theme);
    let row = || div().flex().flex_wrap().items_center().gap(px(12.0));
    let pressed = |words: &'static str| {
        div()
            .flex()
            .items_center()
            .h(px(32.0))
            .px(px(14.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(skin.border)
            .child(words)
    };

    let states = [
        ("Good", skin.good),
        ("Warning", skin.warning),
        ("Danger", skin.danger),
        ("Heater", skin.heat),
        ("Fan", paint(theme.palette.cool)),
    ]
    .map(|(name, ink)| div().text_color(ink).child(name));
    let spots = [
        (0, "-0.100"),
        (HEIGHTS / 2, "0.000"),
        (HEIGHTS - 1, "+0.100"),
    ]
    .map(|(shade, height)| {
        div()
            .px(px(8.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(heights.shade(shade))
            .text_color(heights.ink())
            .child(height)
    });
    let code = CodeInk::SAMPLES.map(|line| {
        div().flex().children(
            line.iter()
                .map(|(ink, words)| div().text_color(inks.ink(*ink)).child(*words)),
        )
    });
    let lines = (0..LINES).map(|line| {
        div()
            .flex_1()
            .h(px(4.0))
            .rounded(px(2.0))
            .bg(skin.line(line))
    });

    framed(skin, skin.ground).child(
        framed(skin, skin.panel)
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(
                row()
                    .child("Words")
                    .child(div().text_color(skin.muted).child("and quiet words")),
            )
            .child(row().children(states))
            .child(
                row()
                    .child(
                        pressed("Press")
                            .bg(skin.accent)
                            .border_color(skin.accent)
                            .text_color(skin.accent_ink)
                            .font_weight(FontWeight::SEMIBOLD),
                    )
                    .child(pressed("Plain").bg(skin.raised))
                    .child(
                        pressed("Stop")
                            .bg(skin.danger)
                            .border_color(skin.danger)
                            .text_color(skin.ground)
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(row().children(spots))
            .child(row().font_family(MONO).text_size(px(13.0)).children(code))
            .child(row().children(lines)),
    )
}

fn framed(skin: Skin, surface: gpui::Rgba) -> Div {
    div()
        .p(px(12.0))
        .rounded(px(10.0))
        .border_1()
        .border_color(skin.border)
        .bg(surface)
        .text_color(skin.text)
}

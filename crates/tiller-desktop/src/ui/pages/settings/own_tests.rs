use gpui::{
    AnyElement, App, Context, Div, IntoElement, Render, Role, SharedString, Stateful, Window, div,
    prelude::*, px,
};
use tiller_client::{Action, OwnTestForm, OwnTestKind, OwnTestRow, Session};

use super::{
    form_dialog::{self, FieldOf, Form, FormDialog},
    units::why_nothing_is_kept,
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::Controls,
        parts::{
            button::Button, card::Card, choice::Choice, icon::Icon, labelled::Labelled,
            text_field::Lettering,
        },
        skin::Skin,
    },
};

const GAP: f32 = 16.0;

pub struct OwnTestsCard {
    controls: Controls,
    rows: Watch<Vec<OwnTestRow>>,
    refused: Watch<Option<SharedString>>,
}

impl OwnTestsCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        Self {
            rows: Watch::new(&controls.connection, Feed::Printer, cx, OwnTestRow::all),
            refused: why_nothing_is_kept(&controls, cx),
            controls,
        }
    }
}

pub fn own_test_line(
    row: &OwnTestRow,
    refused: Option<SharedString>,
    on_delete: impl Fn(&mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let delete = Button::icon_only("delete", format!("Delete {}", row.title), Icon::Bin)
        .refused(refused)
        .on_press(on_delete);

    div()
        .id(SharedString::from(row.title.clone()))
        .role(Role::ListItem)
        .aria_label(row.title.clone())
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(div().flex_1().min_w_0().child(row.title.clone()))
        .child(delete)
}

fn asked_for(kind: OwnTestKind) -> String {
    let unit = kind.unit();

    if unit.is_empty() {
        kind.label().to_owned()
    } else {
        format!("{}, {unit}", kind.label())
    }
}

impl Render for OwnTestsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let rows = self.rows.get();
        let refused = self.refused.get().clone();

        let lines: Vec<_> = rows
            .iter()
            .map(|row| {
                let (controls, deletion) = (self.controls.clone(), row.deletion.clone());

                own_test_line(row, refused.clone(), move |window, cx| {
                    controls.press(&deletion, |_, _| {}, window, cx);
                })
            })
            .collect();
        let nothing = rows
            .is_empty()
            .then(|| div().text_color(skin.muted).child(OwnTestRow::NONE));

        let controls = self.controls.clone();
        let new = Button::new("new-test", OwnTestForm::NEW)
            .icon(Icon::Plus)
            .refused(refused)
            .on_press(move |window, cx| {
                form_dialog::open(&controls, OwnTestForm::default(), window, cx);
            });

        Card::new(OwnTestRow::TITLE)
            .children(nothing)
            .when(!lines.is_empty(), |card| {
                card.child(
                    div()
                        .id("own-tests")
                        .role(Role::List)
                        .aria_label(OwnTestRow::TITLE)
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .children(lines),
                )
            })
            .child(div().flex().child(new))
    }
}

impl Form for OwnTestForm {
    const BACK: &'static str = Self::BACK;
    const SAVE: &'static str = Self::SAVE;

    fn title(&self) -> &'static str {
        Self::NEW
    }

    fn fields(&self) -> Vec<FieldOf<Self>> {
        vec![FieldOf {
            label: asked_for(self.kind()).into(),
            example: self.kind().example(),
            text: self.text().to_owned(),
            lettering: Lettering::Code,
            is_masked: false,
            take: Box::new(Self::type_text),
        }]
    }

    fn enter(&mut self, session: &Session) -> Option<Action> {
        self.enter(session)
    }

    fn draw(dialog: &FormDialog<Self>, cx: &mut Context<FormDialog<Self>>) -> AnyElement {
        let kind = dialog.form.kind();
        let choosing = cx.entity();

        let chosen = OwnTestKind::ALL
            .iter()
            .position(|one| *one == kind)
            .unwrap_or_default();
        let choose = move |index: usize, _: &mut Window, cx: &mut App| {
            choosing.update(cx, |dialog, cx| {
                dialog.form.choose(OwnTestKind::ALL[index]);
                ask_again(dialog, cx);
            });
        };
        let field = dialog.fields.first().map(|field| {
            Labelled::new(asked_for(kind), field).problem(dialog.problem(Self::problem, cx))
        });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(
                Choice::new(
                    "kind",
                    Self::KIND,
                    OwnTestKind::ALL.map(OwnTestKind::label),
                    chosen,
                    choose,
                )
                .in_a_grid(),
            )
            .children(field)
            .into_any_element()
    }
}

fn ask_again(dialog: &FormDialog<OwnTestForm>, cx: &mut Context<FormDialog<OwnTestForm>>) {
    let kind = dialog.form.kind();

    for field in &dialog.fields {
        field.update(cx, |field, cx| {
            field.ask_for(asked_for(kind), kind.example(), cx);
        });
    }

    cx.notify();
}

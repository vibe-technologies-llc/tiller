use gpui::{
    AnyElement, App, Context, Div, Entity, IntoElement, Render, Role, SharedString, Stateful,
    Window, div, prelude::*, px, relative,
};
use tiller_client::{Action, OfferedPreset, Preset, PresetForm, PresetRow, Session};

use super::{
    form_dialog::{self, FieldOf, Form, FormDialog},
    quiet,
    units::why_nothing_is_kept,
};
use crate::{
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        parts::{
            button::{Button, Look},
            card::Card,
            icon::Icon,
            labelled::Labelled,
            text_field::Lettering,
        },
        skin::Skin,
    },
};

const GAP: f32 = 16.0;

pub struct PresetsCard {
    controls: Controls,
    rows: Watch<Vec<PresetRow>>,
    nothing: Watch<String>,
    refused: Watch<Option<SharedString>>,
    unkept: Watch<Option<SharedString>>,
    offered: Watch<Vec<OfferedPreset>>,
    takers: Vec<(Action, Entity<ActionButton>)>,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl PresetsCard {
    pub fn new(controls: Controls, cx: &mut Context<Self>) -> Self {
        let connection = &controls.connection;

        Self {
            rows: Watch::new(connection, Feed::Printer, cx, PresetRow::all),
            nothing: Watch::new(connection, Feed::Printer, cx, Preset::words_for_none),
            refused: Watch::new(connection, Feed::Printer, cx, |session| {
                PresetForm::why_not(session).map(Into::into)
            }),
            unkept: why_nothing_is_kept(&controls, cx),
            offered: Watch::new(connection, Feed::Printer, cx, OfferedPreset::all),
            takers: Vec::new(),
            controls,
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn line(&self, row: &PresetRow, skin: Skin) -> Stateful<Div> {
        let (editing, deleting) = (self.controls.clone(), self.controls.clone());
        let (known, deletion) = (row.clone(), row.deletion.clone());

        preset_line(
            row,
            self.unkept.get().clone(),
            move |window, cx| {
                let form = editing
                    .connection
                    .read(cx)
                    .read(|session| PresetForm::of(session, &known.id, &known.preset));

                form_dialog::open(&editing, form, window, cx);
            },
            move |window, cx| deleting.press(&deletion, |_, _| {}, window, cx),
            skin,
        )
    }

    fn follow_the_offers(&mut self, cx: &mut Context<Self>) {
        let offered = self.offered.get();
        let mut kept = std::mem::take(&mut self.takers);

        let each = offered.iter().map(|one| {
            let spoken = format!("Take {} over from {}", one.name, one.from);

            (one.press.clone(), OfferedPreset::TAKE, spoken)
        });
        let all = OfferedPreset::take_all(&offered).map(|all| {
            (
                all,
                OfferedPreset::TAKE_ALL,
                OfferedPreset::TAKE_ALL.to_owned(),
            )
        });

        self.takers = each
            .chain(all)
            .map(|(action, label, spoken)| {
                if let Some(index) = kept.iter().position(|(known, _)| *known == action) {
                    return kept.swap_remove(index);
                }

                let button = cx.new(|cx| {
                    ActionButton::new(self.controls.clone(), action.clone(), Look::Plain, cx)
                        .named(label, spoken)
                });

                (action, button)
            })
            .collect();
    }

    fn offers(&self, skin: Skin) -> Option<Div> {
        let offered = self.offered.get();

        if offered.is_empty() {
            return None;
        }

        let mut takers = self.takers.iter().map(|(_, button)| button.clone());

        let lines: Vec<_> = offered
            .iter()
            .zip(takers.by_ref())
            .map(|(offered, taker)| offered_line(offered, taker, skin))
            .collect();

        Some(
            list(lines)
                .child(div().flex().children(takers))
                .pt(px(12.0))
                .border_t_1()
                .border_color(skin.border),
        )
    }
}

fn list(lines: impl IntoIterator<Item = impl IntoElement>) -> Div {
    div().flex().flex_col().gap(px(12.0)).children(lines)
}

fn a_line(name: String, words: String, note: Option<String>, skin: Skin) -> Div {
    div().flex().flex_wrap().items_center().gap(px(8.0)).child(
        div()
            .flex_1()
            .min_w(px(140.0))
            .child(name)
            .child(quiet(words, skin))
            .children(note.map(|note| quiet(note, skin))),
    )
}

pub fn preset_line(
    row: &PresetRow,
    refused: Option<SharedString>,
    on_edit: impl Fn(&mut Window, &mut App) + 'static,
    on_delete: impl Fn(&mut Window, &mut App) + 'static,
    skin: Skin,
) -> Stateful<Div> {
    let edit = Button::icon_only("edit", format!("Change {}", row.name), Icon::Pencil)
        .refused(refused.clone());
    let delete =
        Button::icon_only("delete", format!("Delete {}", row.name), Icon::Bin).refused(refused);

    a_line(row.name.clone(), row.words.clone(), None, skin)
        .id(SharedString::from(row.id.clone()))
        .role(Role::Group)
        .aria_label(format!("{}: {}", row.name, row.words))
        .child(edit.on_press(on_edit))
        .child(delete.on_press(on_delete))
}

pub fn offered_line(offered: &OfferedPreset, taker: impl IntoElement, skin: Skin) -> Stateful<Div> {
    let name = format!("{}, {}", offered.name, offered.from);
    let id = format!("{name}: {}", offered.words);

    a_line(name, offered.words.clone(), offered.note.clone(), skin)
        .id(SharedString::from(id.clone()))
        .role(Role::Group)
        .aria_label(id)
        .child(taker.into_any_element())
}

impl Render for PresetsCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        self.follow_the_offers(cx);

        let skin = Skin::of(cx);
        let rows = self.rows.get();

        let lines: Vec<_> = rows.iter().map(|row| self.line(row, skin)).collect();
        let nothing = rows.is_empty().then(|| self.nothing.get().clone());

        let controls = self.controls.clone();
        let new = Button::new("new-preset", PresetForm::NEW)
            .icon(Icon::Plus)
            .refused(self.refused.get().clone())
            .on_press(move |window, cx| {
                let form = controls.connection.read(cx).read(PresetForm::new);

                form_dialog::open(&controls, form, window, cx);
            });

        Card::new(Preset::TITLE)
            .child(quiet(Preset::ABOUT, skin))
            .children(nothing)
            .when(!lines.is_empty(), |card| card.child(list(lines)))
            .child(div().flex().child(new))
            .children(self.offers(skin).map(|offers| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .child(OfferedPreset::TITLE)
                    .child(offers)
            }))
    }
}

impl Form for PresetForm {
    const BACK: &'static str = Self::BACK;
    const SAVE: &'static str = Self::SAVE;

    fn title(&self) -> &'static str {
        self.title()
    }

    fn fields(&self) -> Vec<FieldOf<Self>> {
        let name = FieldOf {
            label: Self::NAME.into(),
            example: Self::NAME_EXAMPLE,
            text: self.name().to_owned(),
            lettering: Lettering::Words,
            is_masked: false,
            take: Box::new(Self::type_name),
        };
        let targets = self.heaters().enumerate().map(|(index, heater)| FieldOf {
            label: format!("{heater}, {}", self.unit()).into(),
            example: Self::LEFT_ALONE,
            text: self.target(index).to_owned(),
            lettering: Lettering::Figures,
            is_masked: false,
            take: Box::new(move |form: &mut Self, text| form.type_target(index, text)),
        });

        [name].into_iter().chain(targets).collect()
    }

    fn enter(&mut self, session: &Session) -> Option<Action> {
        self.enter(session)
    }

    fn draw(dialog: &FormDialog<Self>, cx: &mut Context<FormDialog<Self>>) -> AnyElement {
        let form = &dialog.form;
        let Some((name, targets)) = dialog.fields.split_first() else {
            return gpui::Empty.into_any_element();
        };

        let targets = form
            .heaters()
            .zip(targets)
            .enumerate()
            .map(|(index, (heater, field))| {
                div().w(relative(0.5)).p(px(GAP / 2.0)).child(
                    Labelled::new(format!("{heater}, {}", form.unit()), field)
                        .problem(form.target_problem(index)),
                )
            });

        div()
            .flex()
            .flex_col()
            .gap(px(GAP))
            .child(div().text_color(Skin::of(cx).muted).child(Self::ABOUT))
            .child(Labelled::new(Self::NAME, name).problem(dialog.problem(Self::problem, cx)))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .m(px(-GAP / 2.0))
                    .mt(px(0.0))
                    .children(targets),
            )
            .into_any_element()
    }
}

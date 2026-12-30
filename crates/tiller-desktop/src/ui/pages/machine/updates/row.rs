use gpui::{Context, Div, IntoElement, Render, Role, Window, div, prelude::*, px};
use tiller_client::{Action, CommitRow, UpdateRow, UpdatesHead};

use super::super::{Buttons, heading, quiet};
use crate::{
    clock::seconds_east,
    connection::{Feed, Watch},
    ui::{
        controls::{ActionButton, Controls},
        fonts::MONO,
        pages::state_line,
        parts::button::{Button, Look},
        skin::Skin,
    },
};

const DETAILS: f32 = 100.0;

pub struct Program {
    controls: Controls,
    pub name: String,
    row: Watch<Option<UpdateRow>>,
    buttons: Buttons<Action>,
    is_open: bool,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl Program {
    pub fn new(controls: &Controls, name: String, cx: &mut Context<Self>) -> Self {
        let wanted = name.clone();

        Self {
            row: Watch::new(&controls.connection, Feed::Printer, cx, move |session| {
                UpdateRow::all(session, seconds_east)
                    .into_iter()
                    .find(|row| row.name == wanted)
            }),
            controls: controls.clone(),
            name,
            buttons: Buttons::default(),
            is_open: false,
            #[cfg(test)]
            times_drawn: 0,
        }
    }
}

pub fn update_line(
    row: &UpdateRow,
    first: impl IntoElement,
    others: impl IntoIterator<Item = impl IntoElement>,
    is_open: bool,
    turn: impl Fn(&mut Window, &mut gpui::App) + 'static,
    skin: Skin,
) -> Div {
    let spoken = format!("{}: {}", row.title, row.headline);
    let selector = spoken.clone();

    let details = row.has_details().then(|| {
        Button::new("details", UpdatesHead::DETAILS)
            .spoken(Some(row.label_of_its_details().into()))
            .look(Look::Bare)
            .expanded(is_open)
            .on_press(turn)
    });
    let line = div()
        .id("program")
        .debug_selector(|| selector)
        .role(Role::Group)
        .aria_label(spoken)
        .w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.0))
        .gap_y(px(4.0))
        .child(heading(row.title.clone(), &row.versions, skin).min_w(px(140.0)))
        .child(state_line(row.headline.clone(), row.tone, skin))
        .child(
            div()
                .flex()
                .ml_auto()
                .gap(px(8.0))
                .child(first)
                .child(div().flex_none().w(px(DETAILS)).children(details)),
        );

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(line)
        .when(is_open && row.has_details(), |shown| {
            shown.child(inside(row, others, skin))
        })
}

fn inside(
    row: &UpdateRow,
    others: impl IntoIterator<Item = impl IntoElement>,
    skin: Skin,
) -> impl IntoElement {
    let commits = row
        .commits
        .iter()
        .enumerate()
        .map(|(index, commit)| commit_line(index, commit, skin));

    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(px(12.0))
        .py(px(4.0))
        .pl(px(14.0))
        .border_l_2()
        .border_color(skin.border)
        .text_size(px(13.0))
        .children(row.words.iter().map(|words| div().child(words.clone())))
        .children(
            row.packages
                .iter()
                .map(|packages| quiet(packages.clone(), skin)),
        )
        .children(commits)
        .children(row.more.iter().map(|more| quiet(more.clone(), skin)))
        .child(div().flex().flex_wrap().gap(px(8.0)).children(others))
}

fn commit_line(index: usize, commit: &CommitRow, skin: Skin) -> impl IntoElement + use<> {
    let spoken = format!("{}, {}", commit.subject, commit.about);
    let selector = commit.subject.clone();
    let tag = commit.tag.clone().map(|tag| {
        div()
            .flex_none()
            .px(px(6.0))
            .rounded(px(4.0))
            .border_1()
            .border_color(skin.border)
            .text_color(skin.muted)
            .child(tag)
    });

    div()
        .id(("commit", index))
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(spoken)
        .flex()
        .items_start()
        .gap(px(12.0))
        .child(
            div()
                .flex_none()
                .font_family(MONO)
                .text_color(skin.muted)
                .child(commit.sign.clone()),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(commit.subject.clone())
                .child(quiet(commit.about.clone(), skin)),
        )
        .children(tag)
}

impl Render for Program {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let Some(row) = self.row.get().clone() else {
            return div();
        };

        let deeds = [&row.first].into_iter().chain(&row.others).cloned();
        let labels: Vec<_> = deeds.collect();

        self.buttons.follow(
            labels.iter().map(|deed| deed.action.clone()),
            |action, cx| {
                let short = labels
                    .iter()
                    .find(|deed| deed.action == *action)
                    .map_or_default(|deed| deed.label.clone());

                ActionButton::new(self.controls.clone(), action.clone(), Look::Plain, cx)
                    .named(short, action.label())
            },
            cx,
        );

        let skin = Skin::of(cx);
        let program = cx.entity();
        let mut buttons = self.buttons.shown();

        let first = div().children(buttons.next());

        update_line(
            &row,
            first,
            buttons,
            self.is_open,
            move |_, cx| {
                program.update(cx, |program, cx| {
                    program.is_open = !program.is_open;
                    cx.notify();
                });
            },
            skin,
        )
    }
}

use std::collections::BTreeSet;

use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, IntoElement, Render, Rgba, Role, Window,
    div, prelude::*, px,
};
use tiller_client::{FilePath, FindingGroup, Section, ShownCheck, ShownFinding, Topic};

use super::super::sections::facts;
use crate::{
    connection::{Connection, Feed, Watch},
    ui::{
        parts::{
            button::{Button, Look},
            card::Card,
            icon::{Glyph, Icon},
        },
        skin::Skin,
    },
};

const ALONGSIDE_THE_WORDS: f32 = 15.0;

pub struct FileCheck {
    shown: Watch<Option<ShownCheck>>,
    unfolded: BTreeSet<&'static str>,
}

impl FileCheck {
    pub fn new(connection: &Entity<Connection>, file: FilePath, cx: &mut Context<Self>) -> Self {
        connection.read(cx).read_check(&file);

        Self {
            shown: Watch::new(connection, Feed::Topic(Topic::Checks), cx, move |session| {
                ShownCheck::of(session, &file)
            }),
            unfolded: BTreeSet::new(),
        }
    }

    fn turn_over(&mut self, title: &'static str, cx: &mut Context<Self>) {
        if !self.unfolded.remove(title) {
            self.unfolded.insert(title);
        }

        cx.notify();
    }
}

impl Render for FileCheck {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let card = cx.entity();

        let shown = self.shown.get().as_ref().map(|shown| {
            Card::new(ShownCheck::TITLE).children(check_shown(
                shown,
                &self.unfolded,
                move |title, cx| card.update(cx, |card, cx| card.turn_over(title, cx)),
                skin,
            ))
        });

        div().w_full().children(shown)
    }
}

pub fn check_shown(
    shown: &ShownCheck,
    unfolded: &BTreeSet<&'static str>,
    turn: impl Fn(&'static str, &mut App) + Clone + 'static,
    skin: Skin,
) -> Vec<AnyElement> {
    let words = shown.words.clone();
    let said = div()
        .id("said")
        .debug_selector(|| words)
        .role(Role::Status)
        .aria_label(shown.words.clone())
        .child(beside_an_icon(
            shown.icon,
            skin.tone(shown.tone),
            shown.words.clone(),
        ));
    let groups = shown.groups.iter().map(|group| {
        let turn = turn.clone();
        let is_unfolded = unfolded.contains(group.title);

        group_shown(group, is_unfolded, turn, skin)
    });
    let not_listed = shown.not_listed.iter().map(|words| {
        div()
            .text_color(skin.muted)
            .child(words.clone())
            .into_any_element()
    });
    let looked_at = shown.looked_at.iter().map(|section| {
        let is_unfolded = unfolded.contains(section.title);

        looked_at(section, is_unfolded, turn.clone(), skin)
    });

    std::iter::once(said.into_any_element())
        .chain(groups)
        .chain(not_listed)
        .chain(looked_at)
        .collect()
}

fn beside_an_icon(icon: Icon, ink: Rgba, words: String) -> Div {
    div()
        .flex()
        .gap(px(8.0))
        .child(Glyph::new(icon).colour(ink))
        .child(div().flex_1().min_w_0().child(words))
}

fn group_shown(
    group: &FindingGroup,
    is_unfolded: bool,
    turn: impl Fn(&'static str, &mut App) + 'static,
    skin: Skin,
) -> AnyElement {
    let title = group.title;
    let heading = group.in_words();
    let selector = heading.clone();

    let findings: Vec<_> = group
        .shown(is_unfolded)
        .iter()
        .enumerate()
        .map(|(index, finding)| finding_shown(index, finding, skin))
        .collect();
    let fold = group.fold(is_unfolded).map(|label| {
        div().flex().ml(px(-ALONGSIDE_THE_WORDS)).child(
            Button::new("fold", label)
                .spoken(group.fold_in_words(is_unfolded).map(Into::into))
                .look(Look::Bare)
                .expanded(is_unfolded)
                .on_press(move |_, cx| turn(title, cx)),
        )
    });

    div()
        .id(title)
        .role(Role::Group)
        .aria_label(heading.clone())
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            beside_an_icon(group.icon, skin.tone(group.tone), heading)
                .debug_selector(|| selector)
                .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            div()
                .id("findings")
                .role(Role::List)
                .flex()
                .flex_col()
                .gap(px(12.0))
                .children(findings),
        )
        .children(fold)
        .into_any_element()
}

fn finding_shown(index: usize, finding: &ShownFinding, skin: Skin) -> impl IntoElement + use<> {
    let place = finding.place.clone().unwrap_or_default();
    let spoken = [&finding.title, &place, &finding.explanation]
        .into_iter()
        .filter(|words| !words.is_empty())
        .cloned()
        .collect::<Vec<_>>()
        .join(". ");
    let selector = format!("{}, {place}", finding.title);

    let quiet = |words: String| {
        div()
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(words)
    };

    div()
        .id(index)
        .debug_selector(|| selector)
        .role(Role::ListItem)
        .aria_label(spoken)
        .flex()
        .flex_col()
        .min_w_0()
        .pl(px(14.0))
        .border_l_2()
        .border_color(skin.border)
        .child(finding.title.clone())
        .children(finding.place.clone().map(quiet))
        .child(quiet(finding.explanation.clone()))
}

fn looked_at(
    section: &Section,
    is_unfolded: bool,
    turn: impl Fn(&'static str, &mut App) + 'static,
    skin: Skin,
) -> AnyElement {
    let title = section.title;
    let list = is_unfolded.then(|| facts(section, skin));

    div()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(12.0))
        .child(
            div().flex().ml(px(-ALONGSIDE_THE_WORDS)).child(
                Button::new("looked-at", title)
                    .look(Look::Bare)
                    .expanded(is_unfolded)
                    .on_press(move |_, cx| turn(title, cx)),
            ),
        )
        .children(list)
        .into_any_element()
}

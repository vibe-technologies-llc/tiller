use std::rc::Rc;

use gpui::{
    App, Div, ElementId, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Stateful,
    Window, div, prelude::*, px,
};

use crate::ui::{
    fonts::MONO,
    parts::{reach::Reach, sight::KeepsInSight as _, tooltip::Tooltip},
    skin::Skin,
};

const WIDTH: f32 = 208.0;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Named,
    NamedBeside,
    Segmented,
    Grid,
}

#[derive(IntoElement)]
pub struct Choice {
    id: ElementId,
    label: SharedString,
    look: Look,
    names: Vec<SharedString>,
    chosen: usize,
    refused: Option<SharedString>,
    refused_ones: Vec<usize>,
    on_choose: OnChoose,
}

impl Choice {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
        chosen: usize,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            look: Look::Named,
            names: names.into_iter().map(Into::into).collect(),
            chosen,
            refused: None,
            refused_ones: Vec::new(),
            on_choose: Rc::new(on_choose),
        }
    }

    pub fn refused(self, reason: Option<impl Into<SharedString>>) -> Self {
        Self {
            refused: reason.map(Into::into),
            ..self
        }
    }

    pub fn refused_ones(self, refused_ones: Vec<usize>) -> Self {
        Self {
            refused_ones,
            ..self
        }
    }

    pub fn named_beside(self) -> Self {
        Self {
            look: Look::NamedBeside,
            ..self
        }
    }

    pub fn in_a_grid(self) -> Self {
        Self {
            look: Look::Grid,
            ..self
        }
    }

    pub fn segmented(self) -> Self {
        Self {
            look: Look::Segmented,
            ..self
        }
    }
}

impl RenderOnce for Choice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let mut reach = Reach::of(&self.id, None, self.refused.as_ref(), window, cx);
        let is_offered = self.refused.is_none();

        let (count, chosen) = (self.names.len(), self.chosen);
        let by_key = Rc::clone(&self.on_choose);
        let on_choose = self.on_choose;
        let label = self.label.clone();
        let look = self.look;
        let refused_ones = self.refused_ones;
        let not_by_key = refused_ones.clone();
        let has_words = self
            .names
            .iter()
            .any(|name| name.contains(char::is_alphabetic));

        let options = self
            .names
            .into_iter()
            .enumerate()
            .map(move |(index, name)| {
                let is_chosen = index == chosen;
                let is_offered = is_offered && !refused_ones.contains(&index);
                let on_choose = Rc::clone(&on_choose);
                let selector = format!("{label} {name}");

                let option = div()
                    .id(index)
                    .debug_selector(|| selector)
                    .role(Role::RadioButton)
                    .aria_label(name.clone())
                    .aria_toggled(is_chosen.into())
                    .aria_disabled(!is_offered)
                    .flex()
                    .items_center()
                    .when(is_offered, |option| {
                        option
                            .cursor_pointer()
                            .on_click(move |_, window, cx| on_choose(index, window, cx))
                    })
                    .child(name);

                let option = match look {
                    Look::Segmented => segment(option, index, count, is_chosen, skin),
                    Look::Named | Look::NamedBeside => column(option, is_chosen, skin),
                    Look::Grid => tile(option, is_chosen, skin),
                };

                option.when(!is_offered, |option| option.text_color(skin.muted))
            });

        let options = div()
            .id(self.id)
            .keeps_in_sight(&reach.focus)
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .relative()
            .rounded(px(6.0))
            .map(|options| match look {
                Look::Grid => options.flex_wrap().gap(px(8.0)),

                Look::Segmented => options.h(px(36.0)).border_1().border_color(skin.border),

                Look::Named | Look::NamedBeside => options
                    .h(px(36.0))
                    .border_1()
                    .border_color(skin.border)
                    .w(px(WIDTH))
                    .bg(skin.ground)
                    .when(!has_words, |options| options.font_family(MONO))
                    .text_size(px(13.0)),
            })
            .focus_visible(|options| skin.ring(options))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let next = moved_past(&not_by_key, &event.keystroke.key, chosen, count)
                    .filter(|_| is_offered);

                if let Some(next) = next {
                    cx.stop_propagation();
                    by_key(next, window, cx);
                }
            })
            .children(options)
            .children(reach.told.take())
            .map(|options| match self.refused {
                Some(reason) => {
                    let options = options.tooltip(Tooltip::build(reason.clone(), None));

                    reach.explain(options, reason)
                }

                None => options,
            });

        if matches!(look, Look::Segmented | Look::Grid) {
            return options.into_any_element();
        }

        let name = (look == Look::Named).then_some(self.label);

        beside_its_name(name, options, skin).into_any_element()
    }
}

fn beside_its_name(name: Option<SharedString>, options: impl IntoElement, skin: Skin) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .flex_wrap()
        .gap_x(px(12.0))
        .gap_y(px(4.0))
        .children(name.map(|name| {
            div()
                .min_w_0()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(name)
        }))
        .child(options)
}

fn tile(option: Stateful<Div>, is_chosen: bool, skin: Skin) -> Stateful<Div> {
    let option = option
        .h(px(32.0))
        .px(px(12.0))
        .rounded(px(6.0))
        .border_1()
        .text_size(px(13.0));

    if is_chosen {
        option
            .bg(skin.raised)
            .border_color(skin.accent)
            .text_color(skin.accent)
    } else {
        option.border_color(skin.border).text_color(skin.muted)
    }
}

fn column(option: Stateful<Div>, is_chosen: bool, skin: Skin) -> Stateful<Div> {
    let option = option
        .flex_1()
        .min_w_0()
        .justify_center()
        .h_full()
        .rounded(px(5.0))
        .border_1();

    if is_chosen {
        option
            .bg(skin.raised)
            .border_color(skin.accent)
            .text_color(skin.accent)
    } else {
        option
            .border_color(skin.clear())
            .text_color(skin.muted)
            .hover(|option| option.text_color(skin.text))
    }
}

fn segment(
    segment: Stateful<Div>,
    index: usize,
    count: usize,
    is_chosen: bool,
    skin: Skin,
) -> Stateful<Div> {
    let is_last = index + 1 == count;

    segment
        .px(px(14.0))
        .when(!is_last, |segment| {
            segment.border_r_1().border_color(skin.border)
        })
        .when(index == 0, |segment| segment.rounded_l(px(5.0)))
        .when(is_last, |segment| segment.rounded_r(px(5.0)))
        .when(is_chosen, |segment| segment.bg(skin.raised))
        .text_color(if is_chosen { skin.accent } else { skin.muted })
        .whitespace_nowrap()
        .hover(|segment| segment.bg(skin.hover))
}

pub fn moved_past(refused: &[usize], key: &str, chosen: usize, count: usize) -> Option<usize> {
    let onwards = match key {
        "home" => "right",
        "end" => "left",
        key => key,
    };
    let mut next = moved_by(key, chosen, count)?;

    for _ in 0..count {
        if !refused.contains(&next) {
            return Some(next);
        }

        next = moved_by(onwards, next, count)?;
    }

    None
}

fn moved_by(key: &str, chosen: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;

    match key {
        "left" | "up" => Some(
            chosen
                .checked_sub(1)
                .map_or(last, |before| before.min(last)),
        ),
        "right" | "down" => Some(if chosen >= last { 0 } else { chosen + 1 }),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_go_round_the_choices() {
        assert_eq!(moved_by("right", 3, 4), Some(0));
        assert_eq!(moved_by("up", 0, 4), Some(3));
        assert_eq!(moved_by("end", 0, 4), Some(3));
        assert_eq!(moved_by("enter", 1, 4), None);
        assert_eq!(moved_by("down", 0, 0), None);
    }

    #[test]
    fn the_arrows_pass_over_what_cannot_be_chosen() {
        assert_eq!(moved_past(&[1, 2], "right", 0, 4), Some(3));
        assert_eq!(moved_past(&[0], "home", 3, 4), Some(1));
        assert_eq!(moved_past(&[3], "end", 0, 4), Some(2));
        assert_eq!(moved_past(&[0, 1], "right", 0, 2), None);
    }
}

use std::rc::Rc;

use gpui::{
    App, Div, ElementId, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::{
    parts::{choice::moved_past, reach::Reach, sight::KeepsInSight as _},
    skin::Skin,
};

const DOT: f32 = 16.0;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(Clone)]
pub struct ListedOption {
    pub label: SharedString,
    pub note: Option<SharedString>,
    pub refused: Option<SharedString>,
}

#[derive(IntoElement)]
pub struct OptionList {
    id: ElementId,
    label: SharedString,
    options: Vec<ListedOption>,
    chosen: Option<usize>,
    on_choose: OnChoose,
}

impl OptionList {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        options: Vec<ListedOption>,
        chosen: Option<usize>,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            options,
            chosen,
            on_choose: Rc::new(on_choose),
        }
    }
}

impl RenderOnce for OptionList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let reach = Reach::of(&self.id, None, None, window, cx);

        let (count, chosen) = (self.options.len(), self.chosen);
        let refused: Vec<_> = self
            .options
            .iter()
            .enumerate()
            .filter(|(_, option)| option.refused.is_some())
            .map(|(at, _)| at)
            .collect();
        let by_key = Rc::clone(&self.on_choose);
        let on_choose = self.on_choose;
        let label = self.label.clone();

        let rows = self.options.into_iter().enumerate().map(|(at, option)| {
            let is_chosen = chosen == Some(at);
            let is_offered = option.refused.is_none();
            let on_choose = Rc::clone(&on_choose);
            let selector = format!("{label} {}", option.label);
            let notes = [option.note, option.refused].into_iter().flatten();

            div()
                .id(at)
                .debug_selector(|| selector)
                .role(Role::RadioButton)
                .aria_label(option.label.clone())
                .aria_toggled(is_chosen.into())
                .aria_disabled(!is_offered)
                .flex()
                .gap(px(10.0))
                .px(px(8.0))
                .py(px(6.0))
                .rounded(px(10.0))
                .when(is_chosen, |row| row.bg(skin.raised))
                .when(is_offered, |row| {
                    row.cursor_pointer()
                        .hover(|row| row.bg(skin.hover))
                        .on_click(move |_, window, cx| on_choose(at, window, cx))
                })
                .child(div().pt(px(3.0)).child(dot(is_chosen, skin)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .when(!is_offered, |words| words.text_color(skin.muted))
                        .child(option.label)
                        .children(notes.map(|note| {
                            div().text_size(px(13.0)).text_color(skin.muted).child(note)
                        })),
                )
        });

        div()
            .id(self.id)
            .keeps_in_sight(&reach.focus)
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .flex()
            .flex_col()
            .gap(px(4.0))
            .rounded(px(10.0))
            .focus_visible(|list| skin.ring(list))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let before = chosen.unwrap_or_default();
                let next = moved_past(&refused, &event.keystroke.key, before, count);

                if let Some(next) = next {
                    cx.stop_propagation();
                    by_key(next, window, cx);
                }
            })
            .children(rows)
    }
}

fn dot(is_chosen: bool, skin: Skin) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(DOT))
        .rounded_full()
        .border_1()
        .border_color(if is_chosen { skin.accent } else { skin.muted })
        .when(is_chosen, |rim| {
            rim.child(div().size(px(8.0)).rounded_full().bg(skin.accent))
        })
}

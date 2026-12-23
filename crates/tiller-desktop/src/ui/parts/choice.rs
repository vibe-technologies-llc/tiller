use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::{fonts::MONO, skin::Skin};

const WIDTH: f32 = 208.0;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Choice {
    id: ElementId,
    label: SharedString,
    is_named_beside: bool,
    names: Vec<SharedString>,
    chosen: usize,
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
            is_named_beside: false,
            names: names.into_iter().map(Into::into).collect(),
            chosen,
            on_choose: Rc::new(on_choose),
        }
    }

    pub fn named_beside(self) -> Self {
        Self {
            is_named_beside: true,
            ..self
        }
    }
}

impl RenderOnce for Choice {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();

        let (count, chosen) = (self.names.len(), self.chosen);
        let by_key = Rc::clone(&self.on_choose);
        let on_choose = self.on_choose;
        let label = self.label.clone();

        let options = self
            .names
            .into_iter()
            .enumerate()
            .map(move |(index, name)| {
                let is_chosen = index == chosen;
                let on_choose = Rc::clone(&on_choose);
                let selector = format!("{label} {name}");

                div()
                    .id(index)
                    .debug_selector(|| selector)
                    .role(Role::RadioButton)
                    .aria_label(name.clone())
                    .aria_toggled(is_chosen.into())
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_center()
                    .h_full()
                    .rounded(px(5.0))
                    .border_1()
                    .cursor_pointer()
                    .map(|option| {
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
                    })
                    .on_click(move |_, window, cx| on_choose(index, window, cx))
                    .child(name)
            });

        let options = div()
            .id(self.id)
            .track_focus(&focus)
            .role(Role::RadioGroup)
            .aria_label(self.label.clone())
            .flex()
            .flex_none()
            .w(px(WIDTH))
            .h(px(36.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(skin.border)
            .bg(skin.ground)
            .font_family(MONO)
            .text_size(px(13.0))
            .focus_visible(|options| skin.ring(options))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(next) = moved_by(&event.keystroke.key, chosen, count) {
                    cx.stop_propagation();
                    by_key(next, window, cx);
                }
            })
            .children(options);

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .when(!self.is_named_beside, |choice| {
                choice.child(
                    div()
                        .min_w_0()
                        .text_size(px(13.0))
                        .text_color(skin.muted)
                        .child(self.label),
                )
            })
            .child(options)
    }
}

fn moved_by(key: &str, chosen: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;

    match key {
        "left" | "up" => Some(chosen.checked_sub(1).unwrap_or(last)),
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
}

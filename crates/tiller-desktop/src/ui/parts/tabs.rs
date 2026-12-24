use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::{parts::sight::KeepsInSight as _, skin::Skin};

type OnSelect = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    label: SharedString,
    names: Vec<SharedString>,
    selected: usize,
    on_select: OnSelect,
}

impl Tabs {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
        on_select: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            names: names.into_iter().map(Into::into).collect(),
            selected,
            on_select: Rc::new(on_select),
        }
    }
}

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();

        let is_reached_by_keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
        let (count, selected) = (self.names.len(), self.selected);
        let by_key = Rc::clone(&self.on_select);
        let on_select = self.on_select;

        let tabs = self
            .names
            .into_iter()
            .enumerate()
            .map(move |(index, name)| {
                let is_selected = index == selected;
                let on_select = Rc::clone(&on_select);
                let selector = name.to_string();

                div()
                    .id(index)
                    .debug_selector(|| selector)
                    .role(Role::Tab)
                    .aria_label(name.clone())
                    .aria_selected(is_selected)
                    .flex()
                    .items_center()
                    .h(px(40.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .border_b_2()
                    .border_color(if is_selected {
                        skin.accent
                    } else {
                        skin.clear()
                    })
                    .text_color(if is_selected { skin.accent } else { skin.muted })
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|tab| tab.text_color(if is_selected { skin.accent } else { skin.text }))
                    .when(is_selected && is_reached_by_keyboard, |tab| skin.ring(tab))
                    .on_click(move |_, window, cx| on_select(index, window, cx))
                    .child(name)
            });

        div()
            .id(self.id)
            .keeps_in_sight(&focus)
            .role(Role::TabList)
            .aria_label(self.label)
            .flex()
            .gap(px(4.0))
            .border_b_1()
            .border_color(skin.border)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if let Some(next) = moved_by(&event.keystroke.key, selected, count) {
                    cx.stop_propagation();
                    by_key(next, window, cx);
                }
            })
            .children(tabs)
    }
}

fn moved_by(key: &str, selected: usize, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;

    match key {
        "left" => Some(selected.checked_sub(1).unwrap_or(last)),
        "right" => Some(if selected >= last { 0 } else { selected + 1 }),
        "home" => Some(0),
        "end" => Some(last),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrows_go_round_the_tabs() {
        assert_eq!(moved_by("right", 2, 3), Some(0));
        assert_eq!(moved_by("left", 0, 3), Some(2));
        assert_eq!(moved_by("end", 0, 3), Some(2));
        assert_eq!(moved_by("home", 2, 3), Some(0));
        assert_eq!(moved_by("a", 1, 3), None);
        assert_eq!(moved_by("right", 0, 0), None);
    }
}

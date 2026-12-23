use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, KeyDownEvent, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px,
};

use crate::ui::skin::Skin;

type OnChoose = Rc<dyn Fn(usize, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct Segments {
    id: ElementId,
    label: SharedString,
    names: Vec<SharedString>,
    selected: usize,
    on_choose: OnChoose,
}

impl Segments {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        names: impl IntoIterator<Item = impl Into<SharedString>>,
        selected: usize,
        on_choose: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            names: names.into_iter().map(Into::into).collect(),
            selected,
            on_choose: Rc::new(on_choose),
        }
    }
}

impl RenderOnce for Segments {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| {
                cx.focus_handle().tab_stop(true)
            })
            .read(cx)
            .clone();

        let is_reached_by_keyboard = focus.is_focused(window) && window.last_input_was_keyboard();
        let (selected, last) = (self.selected, self.names.len().saturating_sub(1));
        let by_key = Rc::clone(&self.on_choose);
        let on_choose = self.on_choose;

        let segments = self
            .names
            .into_iter()
            .enumerate()
            .map(move |(index, name)| {
                let is_chosen = index == selected;
                let on_choose = Rc::clone(&on_choose);
                let selector = name.to_string();

                div()
                    .id(index)
                    .debug_selector(|| selector)
                    .role(Role::RadioButton)
                    .aria_label(name.clone())
                    .aria_selected(is_chosen)
                    .flex()
                    .items_center()
                    .px(px(14.0))
                    .when(index < last, |segment| {
                        segment.border_r_1().border_color(skin.border)
                    })
                    .when(index == 0, |segment| segment.rounded_l(px(5.0)))
                    .when(index == last, |segment| segment.rounded_r(px(5.0)))
                    .when(is_chosen, |segment| segment.bg(skin.raised))
                    .text_color(if is_chosen { skin.accent } else { skin.muted })
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|segment| segment.bg(skin.hover))
                    .on_click(move |_, window, cx| on_choose(index, window, cx))
                    .child(name)
            });

        div()
            .id(self.id)
            .track_focus(&focus)
            .role(Role::RadioGroup)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .h(px(36.0))
            .rounded(px(6.0))
            .border_1()
            .border_color(skin.border)
            .when(is_reached_by_keyboard, |segments| skin.ring(segments))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let next = match event.keystroke.key.as_str() {
                    "left" => selected.saturating_sub(1),
                    "right" => (selected + 1).min(last),
                    "home" => 0,
                    "end" => last,
                    _ => return,
                };

                cx.stop_propagation();
                by_key(next, window, cx);
            })
            .children(segments)
    }
}

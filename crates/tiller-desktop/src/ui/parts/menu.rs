use std::rc::Rc;

use gpui::{
    Anchor, AnyElement, App, Bounds, Context, FocusHandle, IntoElement, MouseDownEvent, Pixels,
    Point, Render, Role, SharedString, Size, Window, anchored, canvas, deferred, div, point,
    prelude::*, px,
};

use crate::ui::{
    keys::{self, MENU},
    parts::{
        icon::{Glyph, Icon},
        sight::{KeepsInSight as _, stays_where_it_is},
    },
    pressed::spend_the_key_down,
    skin::{Gives as _, Skin},
};

const NARROWEST: f32 = 220.0;
const ABOVE_THE_PAGE: usize = 15;

type OnChoose = Rc<dyn Fn(&mut Window, &mut App)>;
type DrawFace = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

#[derive(Clone)]
pub struct MenuItem {
    label: SharedString,
    icon: Option<Icon>,
    is_current: bool,
    starts_a_group: bool,
    refused: Option<SharedString>,
    on_choose: OnChoose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Trigger {
    #[default]
    Button,
    Bare,
    Nowhere,
}

pub struct Menu {
    label: SharedString,
    says: Option<SharedString>,
    trigger: Trigger,
    draw_face: DrawFace,
    items: Vec<MenuItem>,
    reached: Option<usize>,
    is_open: bool,
    focus: FocusHandle,
    opened_from: Option<FocusHandle>,
    inside: FocusHandle,
    bounds: Bounds<Pixels>,
}

impl MenuItem {
    pub fn new(
        label: impl Into<SharedString>,
        on_choose: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            icon: None,
            is_current: false,
            starts_a_group: false,
            refused: None,
            on_choose: Rc::new(on_choose),
        }
    }

    pub fn icon(self, icon: Icon) -> Self {
        Self {
            icon: Some(icon),
            ..self
        }
    }

    pub fn current(self, is_current: bool) -> Self {
        Self { is_current, ..self }
    }

    pub fn refused(self, reason: Option<impl Into<SharedString>>) -> Self {
        Self {
            refused: reason.map(Into::into),
            ..self
        }
    }

    pub fn starting_a_group(self) -> Self {
        Self {
            starts_a_group: true,
            ..self
        }
    }
}

impl Menu {
    pub fn new(
        label: impl Into<SharedString>,
        trigger: Trigger,
        draw_face: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let inside = cx.focus_handle();

        cx.on_blur(&inside, window, |menu, _, cx| {
            menu.is_open = false;
            cx.notify();
        })
        .detach();

        Self {
            label: label.into(),
            says: None,
            trigger,
            draw_face: Box::new(draw_face),
            items: Vec::new(),
            reached: None,
            is_open: false,
            focus: cx.focus_handle().tab_stop(true),
            opened_from: None,
            inside,
            bounds: Bounds::default(),
        }
    }

    pub fn without_a_button(
        label: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let no_face = |_: &mut Window, _: &mut App| gpui::Empty.into_any_element();

        Self::new(label, Trigger::Nowhere, no_face, window, cx)
    }

    pub fn open_at(
        &mut self,
        place: Point<Pixels>,
        opened_from: &FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.bounds = Bounds::new(place, Size::default());
        self.opened_from = Some(opened_from.clone());
        self.show(window, cx);
    }

    pub fn offer(&mut self, items: Vec<MenuItem>, cx: &mut Context<Self>) {
        self.items = items;
        self.reached = None;
        cx.notify();
    }

    pub fn say(&mut self, chosen: &str, cx: &mut Context<Self>) {
        self.says = Some(format!("{}: {chosen}", self.label).into());
        cx.notify();
    }

    fn turn(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_open {
            self.close(window, cx);
        } else {
            self.show(window, cx);
        }
    }

    fn show(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = true;
        self.reached = window
            .last_input_was_keyboard()
            .then(|| self.items.iter().position(|item| item.is_current))
            .map(Option::unwrap_or_default);

        spend_the_key_down(window, cx);
        window.focus(&self.inside, cx);
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open {
            return;
        }

        self.is_open = false;
        spend_the_key_down(window, cx);

        if self.inside.is_focused(window) {
            let opener = self.opened_from.as_ref().unwrap_or(&self.focus);

            window.focus(opener, cx);
            stays_where_it_is(opener, cx);
        }

        cx.notify();
    }

    fn choose(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.items.get(index).cloned() else {
            return;
        };

        if item.refused.is_some() {
            return;
        }

        self.close(window, cx);
        window.defer(cx, move |window, cx| (item.on_choose)(window, cx));
    }

    fn step(&mut self, forward: bool, cx: &mut Context<Self>) {
        let count = self.items.len();

        self.reached = match self.reached {
            _ if count == 0 => None,
            None => Some(if forward { 0 } else { count - 1 }),
            Some(at) if forward => Some((at + 1) % count),
            Some(at) => Some((at + count - 1) % count),
        };

        cx.notify();
    }

    fn row(
        &self,
        index: usize,
        item: &MenuItem,
        skin: Skin,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_reached = self.reached == Some(index);
        let selector = item.label.to_string();
        let spoken = match &item.refused {
            Some(reason) => format!("{}. {reason}", item.label).into(),
            None => item.label.clone(),
        };
        let is_offered = item.refused.is_none();
        let reason = item.refused.clone().map(|reason| {
            div()
                .truncate()
                .text_size(px(12.0))
                .line_height(px(16.0))
                .child(reason)
        });

        div()
            .when(item.starts_a_group, |group| {
                group
                    .mt(px(4.0))
                    .pt(px(4.0))
                    .border_t_1()
                    .border_color(skin.border)
            })
            .child(
                div()
                    .id(index)
                    .debug_selector(|| selector)
                    .role(Role::MenuItem)
                    .aria_label(spoken)
                    .aria_selected(item.is_current)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .min_h(px(40.0))
                    .py(px(4.0))
                    .px(px(12.0))
                    .rounded(px(8.0))
                    .when(is_offered, Styled::cursor_pointer)
                    .text_color(match (is_offered, item.is_current) {
                        (false, _) => skin.muted,
                        (true, true) => skin.accent,
                        (true, false) => skin.text,
                    })
                    .when(is_reached, |row| row.bg(skin.hover))
                    .hover(|row| row.bg(skin.hover))
                    .when(is_offered, |row| row.gives_when_held(skin))
                    .on_click(cx.listener(move |menu, _, window, cx| {
                        menu.choose(index, window, cx);
                    }))
                    .children(item.icon.map(Glyph::new))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(item.label.clone()))
                            .children(reason),
                    )
                    .when(item.is_current, |row| {
                        row.child(Glyph::new(Icon::Check).size(px(16.0)))
                    }),
            )
    }

    fn list(&self, skin: Skin, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let items = self
            .items
            .iter()
            .enumerate()
            .map(|(index, item)| self.row(index, item, skin, cx));

        let panel = div()
            .id("items")
            .track_focus(&self.inside)
            .key_context(MENU)
            .role(Role::Menu)
            .aria_label(self.label.clone())
            .occlude()
            .min_w(px(NARROWEST))
            .max_w(px(360.0))
            .p(px(6.0))
            .rounded(px(14.0))
            .shadow_lg()
            .border_1()
            .border_color(skin.border)
            .bg(skin.raised)
            .text_size(px(14.0))
            .text_color(skin.text)
            .on_mouse_down_out(cx.listener(|menu, event: &MouseDownEvent, window, cx| {
                if !menu.bounds.contains(&event.position) {
                    menu.close(window, cx);
                }
            }))
            .on_action(cx.listener(|menu, _: &keys::Previous, _, cx| menu.step(false, cx)))
            .on_action(cx.listener(|menu, _: &keys::Next, _, cx| menu.step(true, cx)))
            .on_action(cx.listener(|menu, _: &keys::First, _, cx| {
                menu.reached = Some(0);
                cx.notify();
            }))
            .on_action(cx.listener(|menu, _: &keys::Last, _, cx| {
                menu.reached = menu.items.len().checked_sub(1);
                cx.notify();
            }))
            .on_action(cx.listener(|menu, _: &keys::Choose, window, cx| {
                if let Some(reached) = menu.reached {
                    menu.choose(reached, window, cx);
                }
            }))
            .on_action(cx.listener(|menu, _: &keys::Dismiss, window, cx| menu.close(window, cx)))
            .children(items);

        deferred(
            anchored()
                .attach(self.bounds, Anchor::BottomLeft)
                .offset(point(px(0.0), px(4.0)))
                .snap_to_window_with_margin(px(8.0))
                .child(panel),
        )
        .with_priority(ABOVE_THE_PAGE)
    }
}

impl Render for Menu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let face = (self.draw_face)(window, cx);
        let list = self.is_open.then(|| self.list(skin, cx));

        if self.trigger == Trigger::Nowhere {
            return div().children(list).into_any_element();
        }

        let menu = cx.entity();
        let selector = self.label.to_string();

        let measure = canvas(
            move |bounds, _, cx| menu.update(cx, |menu, _| menu.bounds = bounds),
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();

        div()
            .id("menu")
            .debug_selector(|| selector)
            .keeps_in_sight(&self.focus)
            .role(Role::Button)
            .aria_label(self.says.clone().unwrap_or_else(|| self.label.clone()))
            .aria_expanded(self.is_open)
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .rounded(px(10.0))
            .cursor_pointer()
            .hover(|trigger| trigger.bg(skin.hover))
            .gives_when_held(skin)
            .focus_visible(|trigger| skin.ring(trigger))
            .when(self.trigger == Trigger::Button, |trigger| {
                trigger
                    .rounded_full()
                    .gap(px(8.0))
                    .h(px(36.0))
                    .px(px(14.0))
                    .bg(skin.raised)
            })
            .on_click(cx.listener(|menu, _, window, cx| menu.turn(window, cx)))
            .child(measure)
            .child(face)
            .children(list)
            .into_any_element()
    }
}

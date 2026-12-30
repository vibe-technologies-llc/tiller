use gpui::{
    App, Div, ElementId, FocusHandle, IntoElement, RenderOnce, Role, SharedString, Stateful,
    Window, div, prelude::*, px,
};
use tiller_client::Shortcut;

use crate::ui::{
    parts::{
        glow::Glow,
        icon::{Glyph, Icon},
        reach::Reach,
        sight::KeepsInSight as _,
        tooltip::{Tooltip, below_the_header},
    },
    skin::{Gives as _, Skin},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Plain,
    Primary,
    Danger,
    Bare,
}

type OnPress = Box<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bubble {
    AtThePointer,
    BelowTheHeader,
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    spoken: Option<SharedString>,
    face: Face,
    look: Look,
    refused: Option<SharedString>,
    is_busy: bool,
    is_filling: bool,
    is_at_the_start: bool,
    glow: Option<[u8; 3]>,
    is_expanded: Option<bool>,
    focus: Option<FocusHandle>,
    keys: Option<Shortcut>,
    bubble: Bubble,
    on_press: Option<OnPress>,
}

#[derive(Clone, Copy)]
enum Face {
    Words(Option<Icon>),
    Icon(Icon),
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            spoken: None,
            face: Face::Words(None),
            look: Look::default(),
            refused: None,
            is_busy: false,
            is_filling: false,
            is_at_the_start: false,
            glow: None,
            is_expanded: None,
            focus: None,
            keys: None,
            bubble: Bubble::AtThePointer,
            on_press: None,
        }
    }

    pub fn icon_only(id: impl Into<ElementId>, label: impl Into<SharedString>, icon: Icon) -> Self {
        Self {
            face: Face::Icon(icon),
            look: Look::Bare,
            ..Self::new(id, label)
        }
    }

    pub fn icon(self, icon: Icon) -> Self {
        Self {
            face: Face::Words(Some(icon)),
            ..self
        }
    }

    pub fn spoken(self, spoken: Option<SharedString>) -> Self {
        Self { spoken, ..self }
    }

    pub fn look(self, look: Look) -> Self {
        Self { look, ..self }
    }

    pub fn refused(self, reason: Option<impl Into<SharedString>>) -> Self {
        Self {
            refused: reason.map(Into::into),
            ..self
        }
    }

    pub fn busy(self, is_busy: bool) -> Self {
        Self { is_busy, ..self }
    }

    pub fn filling(self, is_filling: bool) -> Self {
        Self { is_filling, ..self }
    }

    pub fn glowing(self, glow: [u8; 3]) -> Self {
        Self {
            glow: Some(glow),
            is_at_the_start: true,
            ..self
        }
    }

    pub fn expanded(self, is_expanded: bool) -> Self {
        Self {
            is_expanded: Some(is_expanded),
            ..self
        }
    }

    pub fn focus(self, focus: &FocusHandle) -> Self {
        Self {
            focus: Some(focus.clone()),
            ..self
        }
    }

    pub fn told_below_the_header(mut self) -> Self {
        self.bubble = Bubble::BelowTheHeader;
        self
    }

    pub fn keys(self, keys: Shortcut) -> Self {
        Self {
            keys: Some(keys),
            ..self
        }
    }

    pub fn on_press(self, press: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        Self {
            on_press: Some(Box::new(press)),
            ..self
        }
    }

    fn dressed(&self, button: Stateful<Div>, skin: Skin) -> Stateful<Div> {
        let is_icon = matches!(self.face, Face::Icon(_));

        if self.refused.is_some() {
            return button
                .text_color(skin.muted)
                .border_color(skin.clear())
                .when(self.look != Look::Bare, |button| button.bg(skin.sunken()));
        }

        let button = button.cursor_pointer();

        match self.look {
            Look::Plain => button
                .bg(skin.raised)
                .border_color(skin.clear())
                .text_color(skin.text)
                .hover(|button| button.bg(skin.hover))
                .gives_when_held(skin),

            Look::Primary => button
                .bg(skin.accent)
                .border_color(skin.accent)
                .text_color(skin.accent_ink)
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .hover(|button| button.border_color(skin.text))
                .active(|button| {
                    button
                        .bg(skin.accent_pressed())
                        .border_color(skin.accent_pressed())
                }),

            Look::Danger => button
                .bg(skin.raised)
                .border_color(skin.clear())
                .text_color(skin.danger)
                .hover(|button| button.bg(skin.hover))
                .gives_when_held(skin),

            Look::Bare => button
                .border_color(skin.clear())
                .text_color(if is_icon { skin.text } else { skin.accent })
                .when(is_icon && self.is_expanded == Some(true), |button| {
                    button.bg(skin.raised)
                })
                .hover(|button| button.bg(skin.hover))
                .gives_when_held(skin),
        }
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = Skin::of(cx);
        let mut reach = Reach::of(
            &self.id,
            self.focus.as_ref(),
            self.refused.as_ref(),
            window,
            cx,
        );
        let told_by_pointer = match (&self.refused, self.face) {
            (Some(reason), _) => Some(reason.clone()),
            (None, Face::Icon(_)) => Some(self.label.clone()),
            (None, Face::Words(_)) => None,
        };

        let spoken = self.spoken.clone().unwrap_or_else(|| self.label.clone());
        let name = spoken.to_string();

        let button = div()
            .id(self.id.clone())
            .debug_selector(|| name)
            .keeps_in_sight(&reach.focus)
            .role(Role::Button)
            .aria_label(spoken)
            .when_some(self.keys, |button, keys| {
                button.aria_keyshortcuts(keys.spelled_out)
            })
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .map(|button| {
                if self.is_at_the_start {
                    button.justify_start()
                } else {
                    button.justify_center()
                }
            })
            .when_some(self.is_expanded, Stateful::aria_expanded)
            .gap(px(8.0))
            .h(px(36.0))
            .rounded_full()
            .border_1()
            .whitespace_nowrap()
            .focus_visible(|button| skin.ring(button));

        let button = self.dressed(button, skin);
        let button = match self.face {
            Face::Words(icon) => button
                .px(px(match (self.is_at_the_start, self.is_filling) {
                    (true, _) => 10.0,
                    (false, true) => 4.0,
                    (false, false) => 14.0,
                }))
                .when(self.is_filling, Styled::w_full)
                .children(self.glow.map(|glow| Glow::new(Some(glow))))
                .children(icon.map(Glyph::new))
                .child(self.label.clone())
                .children(self.is_expanded.map(way_to_go))
                .children(self.keys.map(|keys| {
                    div()
                        .text_size(px(12.0))
                        .text_color(skin.muted)
                        .child(keys.shown)
                })),

            Face::Icon(icon) if self.is_filling => button.size_full().child(Glyph::new(icon)),
            Face::Icon(icon) => button.w(px(36.0)).child(Glyph::new(icon)),
        };

        let keys = self.keys.map(|keys| SharedString::from(keys.shown));

        button
            .when(self.is_busy, |button| {
                button.child(
                    div()
                        .size(px(6.0))
                        .when(self.is_filling, |dot| {
                            dot.absolute().top(px(5.0)).right(px(5.0))
                        })
                        .rounded_full()
                        .bg(if self.look == Look::Primary {
                            skin.accent_ink
                        } else {
                            skin.accent
                        }),
                )
            })
            .map(|button| match told_by_pointer {
                Some(words) if self.bubble == Bubble::BelowTheHeader => {
                    reach.follow_the_pointer(button).children(
                        reach
                            .is_pointed_at
                            .then(|| below_the_header(words, keys, skin)),
                    )
                }

                Some(words) => button.tooltip(Tooltip::build(words, keys)),
                None => button,
            })
            .children(reach.told.take())
            .map(|button| match (self.refused, self.on_press) {
                (Some(reason), _) => reach.explain(button, reason),
                (None, Some(press)) => button.on_click(move |_, window, cx| press(window, cx)),
                (None, None) => button,
            })
    }
}

fn way_to_go(is_expanded: bool) -> Glyph {
    Glyph::new(if is_expanded { Icon::Up } else { Icon::Down })
}

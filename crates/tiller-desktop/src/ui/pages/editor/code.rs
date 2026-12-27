use std::{rc::Rc, time::Duration};

use gpui::{
    Action, AnyElement, App, Bounds, ClipboardItem, Context, CursorStyle, Entity, FocusHandle,
    Focusable, FontFeatures, IntoElement, MouseButton, Pixels, Point, Render, Role, ScrollHandle,
    SharedString, Stateful, Task, Window, div, point, prelude::*, px,
};
use tiller_client::{Caret, CaretStep, ClipboardDeed, Editor, EditorDeed, Removal, Suggestions};

use super::{lines::Lines, painted::Painted, pointer::Grip};
use crate::{
    editing::Editing,
    ui::{
        fonts::{MONO, SANS},
        keys::{self, CODE},
        parts::{
            menu::{Menu, MenuItem},
            sight::KeepsInSight as _,
            suggestion::{ROW, suggestion},
        },
        skin::Skin,
    },
};

const BLINK: Duration = Duration::from_millis(530);
const ROWS_SEEN: f32 = 5.5;
pub const WIDEST_SUGGESTIONS: f32 = 520.0;

pub struct Code {
    pub(super) editing: Entity<Editing>,
    pub(super) focus: FocusHandle,
    pub(super) painted: Option<Rc<Painted>>,
    pub(super) aside: Pixels,
    pub(super) widest: Pixels,
    pub(super) brought: Option<Caret>,
    pub(super) grip: Grip,
    pub(super) pulling: Option<Task<()>>,
    is_caret_lit: bool,
    blinking: Task<()>,
    menu: Entity<Menu>,
    reached: ScrollHandle,
}

impl Focusable for Code {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Code {
    pub fn new(editing: &Entity<Editing>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle().tab_stop(true);

        cx.on_focus(&focus, window, Self::touched).detach();
        cx.on_blur(&focus, window, |code, window, cx| {
            code.touched(window, cx);

            if code.editing.read(cx).editor().suggestions().is_open() {
                code.turn(cx, Editor::close_the_suggestions);
            }
        })
        .detach();
        cx.observe_window_activation(window, Self::touched).detach();
        cx.observe(editing, |code, editing, cx| {
            let reached = editing.read(cx).editor().suggestions().reached();

            code.reached.scroll_to_item(reached.unwrap_or_default());
            cx.notify();
        })
        .detach();

        Self {
            editing: editing.clone(),
            focus,
            painted: None,
            aside: px(0.0),
            widest: px(0.0),
            brought: None,
            grip: Grip::default(),
            pulling: None,
            is_caret_lit: false,
            blinking: Task::ready(()),
            menu: cx.new(|cx| Menu::without_a_button(Editor::DEEDS, window, cx)),
            reached: ScrollHandle::new(),
        }
    }

    pub(super) fn shows_the_caret(&self, window: &Window) -> bool {
        self.is_caret_lit || !self.focus.is_focused(window)
    }

    pub(super) fn touched(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_caret_lit = true;
        self.blinking = if self.focus.is_focused(window) && window.is_window_active() {
            Self::blink(cx)
        } else {
            Task::ready(())
        };

        cx.notify();
    }

    fn blink(cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(BLINK).await;

                let turned = this.update(cx, |code, cx| {
                    code.is_caret_lit = !code.is_caret_lit;
                    cx.notify();
                });

                if turned.is_err() {
                    return;
                }
            }
        })
    }

    pub(super) fn turn<T>(&self, cx: &mut Context<Self>, turn: impl FnOnce(&mut Editor) -> T) -> T {
        self.editing
            .update(cx, |editing, cx| editing.turn(cx, turn))
    }

    pub(super) fn write(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        write: impl FnOnce(&mut Editor),
    ) {
        self.turn(cx, write);
        self.touched(window, cx);
    }

    fn does(&mut self, deed: EditorDeed, window: &mut Window, cx: &mut Context<Self>) {
        self.editing
            .update(cx, |editing, cx| editing.press(deed, cx));
        self.touched(window, cx);
    }

    fn take_or_pass_on(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        take: impl FnOnce(&mut Editor) -> bool,
    ) {
        if self.turn(cx, take) {
            self.touched(window, cx);
        } else {
            cx.propagate();
        }
    }

    pub fn at_the_clipboard(
        &mut self,
        deed: ClipboardDeed,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match deed {
            ClipboardDeed::Copy => {
                if let Some(copied) = self.editing.read(cx).editor().copied() {
                    cx.write_to_clipboard(ClipboardItem::new_string(copied));
                }
            }

            ClipboardDeed::Cut => {
                if let Some(cut) = self.turn(cx, Editor::cut) {
                    cx.write_to_clipboard(ClipboardItem::new_string(cut));
                }
            }

            ClipboardDeed::Paste => {
                let pasted = cx.read_from_clipboard().and_then(|item| item.text());

                if let Some(pasted) = pasted.filter(|pasted| !pasted.is_empty()) {
                    self.turn(cx, |editor| editor.paste(&pasted));
                }
            }

            ClipboardDeed::SelectAll => self.turn(cx, Editor::select_all),
        }

        self.touched(window, cx);
    }

    pub(super) fn open_the_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let code = cx.entity();
        let editor = self.editing.read(cx).editor();

        let items = ClipboardDeed::ALL
            .into_iter()
            .map(|deed| {
                let code = code.clone();
                let refused = editor
                    .refuses_at_the_clipboard(deed)
                    .map(|reason| reason.to_string());

                MenuItem::new(deed.label(), move |window, cx| {
                    code.update(cx, |code, cx| code.at_the_clipboard(deed, window, cx));
                })
                .refused(refused)
            })
            .collect();
        let focus = self.focus.clone();

        self.menu.update(cx, |menu, cx| {
            menu.offer(items, cx);
            menu.open_at(at, &focus, window, cx);
        });
    }

    fn open_the_menu_at_the_caret(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let at = self
            .painted
            .as_ref()
            .map_or_else(Point::default, |painted| {
                painted.caret.map_or(painted.bounds.origin, |caret| {
                    point(caret.left(), caret.bottom())
                })
            });

        self.open_the_menu(at, window, cx);
    }

    pub(super) fn suggestions(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let skin = Skin::of(cx);
        let suggestions = self.editing.read(cx).editor().suggestions();

        if !suggestions.is_open() {
            return None;
        }

        let reached = suggestions.reached();
        let rows: Vec<_> = suggestions
            .list()
            .iter()
            .enumerate()
            .map(|(index, completion)| {
                suggestion(index, completion, reached == Some(index), skin).on_click(cx.listener(
                    move |code, _, window, cx| {
                        code.turn(cx, |editor| editor.take_a_suggestion(index));
                        code.touched(window, cx);
                    },
                ))
            })
            .collect();

        Some(
            div()
                .id("suggestions")
                .debug_selector(|| Suggestions::TITLE.to_owned())
                .role(Role::ListBox)
                .aria_label(Suggestions::TITLE)
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .w_full()
                .max_h(px(ROW * ROWS_SEEN))
                .overflow_y_scroll()
                .track_scroll(&self.reached)
                .p(px(4.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.raised)
                .font_family(SANS)
                .children(rows)
                .into_any_element(),
        )
    }

    fn described(&self, cx: &App) -> Option<SharedString> {
        let suggestions = self.editing.read(cx).editor().suggestions();

        suggestions
            .reached()
            .and_then(|reached| suggestions.list().get(reached))
            .map(|completion| format!("{}. {}", completion.name, completion.words))
            .or_else(|| suggestions.in_words())
            .map(SharedString::from)
    }

    #[cfg(test)]
    pub fn painted(&self) -> Option<Rc<Painted>> {
        self.painted.clone()
    }

    fn walked(area: Stateful<gpui::Div>, cx: &Context<Self>) -> Stateful<gpui::Div> {
        area.on_action(going::<keys::Left>(CaretStep::Left, cx))
            .on_action(going::<keys::Right>(CaretStep::Right, cx))
            .on_action(going::<keys::WordLeft>(CaretStep::WordLeft, cx))
            .on_action(going::<keys::WordRight>(CaretStep::WordRight, cx))
            .on_action(going::<keys::Start>(CaretStep::LineStart, cx))
            .on_action(going::<keys::End>(CaretStep::LineEnd, cx))
            .on_action(going::<keys::Previous>(CaretStep::Up, cx))
            .on_action(going::<keys::Next>(CaretStep::Down, cx))
            .on_action(going::<keys::PreviousPage>(CaretStep::PageUp, cx))
            .on_action(going::<keys::NextPage>(CaretStep::PageDown, cx))
            .on_action(going::<keys::First>(CaretStep::TextStart, cx))
            .on_action(going::<keys::Last>(CaretStep::TextEnd, cx))
            .on_action(selecting::<keys::SelectLeft>(CaretStep::Left, cx))
            .on_action(selecting::<keys::SelectRight>(CaretStep::Right, cx))
            .on_action(selecting::<keys::SelectWordLeft>(CaretStep::WordLeft, cx))
            .on_action(selecting::<keys::SelectWordRight>(CaretStep::WordRight, cx))
            .on_action(selecting::<keys::SelectToStart>(CaretStep::LineStart, cx))
            .on_action(selecting::<keys::SelectToEnd>(CaretStep::LineEnd, cx))
            .on_action(selecting::<keys::ExtendUp>(CaretStep::Up, cx))
            .on_action(selecting::<keys::ExtendDown>(CaretStep::Down, cx))
            .on_action(selecting::<keys::ExtendPageUp>(CaretStep::PageUp, cx))
            .on_action(selecting::<keys::ExtendPageDown>(CaretStep::PageDown, cx))
            .on_action(selecting::<keys::ExtendToFirst>(CaretStep::TextStart, cx))
            .on_action(selecting::<keys::ExtendToLast>(CaretStep::TextEnd, cx))
    }

    fn written(area: Stateful<gpui::Div>, cx: &Context<Self>) -> Stateful<gpui::Div> {
        area.on_action(removing::<keys::DeleteBack>(Removal::CharacterBefore, cx))
            .on_action(removing::<keys::DeleteForward>(Removal::CharacterAfter, cx))
            .on_action(removing::<keys::DeleteWordBack>(Removal::WordBefore, cx))
            .on_action(removing::<keys::DeleteWordForward>(Removal::WordAfter, cx))
            .on_action(removing::<keys::DeleteToStart>(Removal::ToTheLineStart, cx))
            .on_action(removing::<keys::DeleteToEnd>(Removal::ToTheLineEnd, cx))
            .on_action(at_the_clipboard::<keys::Copy>(ClipboardDeed::Copy, cx))
            .on_action(at_the_clipboard::<keys::Cut>(ClipboardDeed::Cut, cx))
            .on_action(at_the_clipboard::<keys::Paste>(ClipboardDeed::Paste, cx))
            .on_action(at_the_clipboard::<keys::SelectAll>(
                ClipboardDeed::SelectAll,
                cx,
            ))
            .on_action(cx.listener(|code, _: &keys::Submit, window, cx| {
                code.write(window, cx, Editor::enter);
            }))
            .on_action(cx.listener(|code, _: &keys::Undo, window, cx| {
                code.does(EditorDeed::Undo, window, cx);
            }))
            .on_action(cx.listener(|code, _: &keys::Redo, window, cx| {
                code.does(EditorDeed::Redo, window, cx);
            }))
            .on_action(cx.listener(|code, _: &keys::Choose, window, cx| {
                code.take_or_pass_on(window, cx, Editor::take_the_reached_suggestion);
            }))
            .on_action(cx.listener(|code, _: &keys::Dismiss, window, cx| {
                code.take_or_pass_on(window, cx, Editor::escape);
            }))
            .on_action(cx.listener(|code, _: &keys::OpenMenu, window, cx| {
                code.open_the_menu_at_the_caret(window, cx);
            }))
    }
}

fn going<A: Action>(
    step: CaretStep,
    cx: &Context<Code>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |code, _: &A, window, cx| {
        code.write(window, cx, |editor| editor.go(step, false));
    })
}

fn selecting<A: Action>(
    step: CaretStep,
    cx: &Context<Code>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |code, _: &A, window, cx| {
        code.write(window, cx, |editor| editor.go(step, true));
    })
}

fn removing<A: Action>(
    removal: Removal,
    cx: &Context<Code>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |code, _: &A, window, cx| {
        code.write(window, cx, |editor| editor.remove(removal));
    })
}

fn at_the_clipboard<A: Action>(
    deed: ClipboardDeed,
    cx: &Context<Code>,
) -> impl Fn(&A, &mut Window, &mut App) + 'static {
    cx.listener(move |code, _: &A, window, cx| code.at_the_clipboard(deed, window, cx))
}

impl Render for Code {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let is_focused = self.focus.is_focused(window);
        let editor = self.editing.read(cx).editor();
        let (label, line) = (editor.title().to_owned(), editor.line_in_words());
        let is_open = editor.is_open();

        let area = div()
            .id("code")
            .debug_selector(|| "code".to_owned())
            .keeps_in_sight(&self.focus)
            .key_context(CODE)
            .role(Role::MultilineTextInput)
            .aria_label(label)
            .aria_value(line)
            .when(!is_open, |area| area.aria_disabled(true))
            .when_some(self.described(cx), Stateful::aria_description)
            .size_full()
            .overflow_hidden()
            .rounded(px(10.0))
            .border_1()
            .border_color(if is_focused { skin.accent } else { skin.border })
            .bg(skin.panel)
            .cursor(CursorStyle::IBeam)
            .font_family(MONO)
            .font_features(FontFeatures::disable_ligatures())
            .text_size(px(14.0))
            .line_height(px(20.0));

        Self::written(Self::walked(area, cx), cx)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::press))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::press_for_the_menu))
            .on_scroll(cx.listener(Self::roll))
            .child(Lines::of(cx.entity()))
            .child(div().absolute().font_family(SANS).child(self.menu.clone()))
    }
}

pub fn place_of_the_suggestions(
    caret: Bounds<Pixels>,
    within: Bounds<Pixels>,
    height: Pixels,
    window: &Window,
) -> Point<Pixels> {
    let gap = px(4.0);
    let below = caret.bottom() + gap;

    let is_room_below = below + height <= window.viewport_size().height - gap;

    let furthest = (within.right() - width_of_the_suggestions(within) - gap).max(within.left());

    point(
        caret
            .left()
            .clamp(within.left() + gap, furthest.max(within.left() + gap)),
        if is_room_below {
            below
        } else {
            (caret.top() - gap - height).max(px(0.0))
        },
    )
}

pub fn width_of_the_suggestions(within: Bounds<Pixels>) -> Pixels {
    px(WIDEST_SUGGESTIONS).min(within.size.width - px(8.0))
}

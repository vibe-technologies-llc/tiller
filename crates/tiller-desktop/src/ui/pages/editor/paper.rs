use std::time::Duration;

use gpui::{
    AnyElement, AnyView, App, Context, Div, Entity, Focusable as _, IntoElement, Render, Role,
    SharedString, Stateful, StyleRefinement, Task, Window, div, prelude::*, px,
};
use tiller_client::{
    Action, Editor, EditorBlank, EditorDeed, FoundInstruction, Search, ShownExplanation,
    ShownSaving, Tone,
};

use super::{
    Room,
    code::Code,
    find::{FindBar, PutAway},
    name::NameBar,
    side::{BackToTheText, Panel, Side},
};
use crate::{
    clock::since_the_epoch,
    editing::Editing,
    ui::{
        controls::{ActionButton, Controls},
        fonts::EvenFigures as _,
        keys::{self, EDITOR},
        parts::{
            button::{Button, Look},
            empty::Empty,
            icon::Icon,
            progress::Progress,
            sight::{KeepsInSight as _, a_stop},
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const LATE_AFTER: Duration = Duration::from_millis(400);
const SIDE: f32 = 360.0;
const LOWEST_TEXT: f32 = 160.0;
const ROOM_FOR_THE_MISTAKES: f32 = 240.0;

pub struct Paper {
    editing: Entity<Editing>,
    code: Entity<Code>,
    side: Entity<Side>,
    find: Option<Entity<FindBar>>,
    name: Option<Entity<NameBar>>,
    controls: Option<Controls>,
    restart: Option<(Action, Entity<ActionButton>)>,
    room: Room,
    waits: Option<Task<()>>,
    has_waited_long: bool,
}

impl Paper {
    pub fn new(
        editing: &Entity<Editing>,
        room: Room,
        controls: Option<Controls>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let code = cx.new(|cx| Code::new(editing, window, cx));
        let side = cx.new(|cx| Side::new(editing, room, window, cx));

        cx.observe_in(editing, window, |paper, _, window, cx| {
            paper.follow(window, cx);
        })
        .detach();
        cx.observe(&side, |_, _, cx| cx.notify()).detach();
        cx.subscribe_in(&side, window, |paper, _, _: &BackToTheText, window, cx| {
            paper.take_the_focus(window, cx);
        })
        .detach();

        let mut paper = Self {
            editing: editing.clone(),
            code,
            side,
            find: None,
            name: None,
            controls,
            restart: None,
            room,
            waits: None,
            has_waited_long: false,
        };

        paper.follow(window, cx);
        paper
    }

    pub fn take_the_focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.code.focus_handle(cx), cx);
    }

    #[cfg(test)]
    pub fn code(&self) -> &Entity<Code> {
        &self.code
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let editor = self.editing.read(cx).editor();
        let (is_waiting, restart) = (editor.is_waiting_to_be_checked(), editor.after_saving());
        let proposed = editor.naming().map(|naming| naming.proposed.clone());

        self.offer_the_restart(restart, cx);
        self.offer_the_name(proposed, window, cx);

        if !is_waiting {
            self.waits = None;
            self.has_waited_long = false;
        } else if self.waits.is_none() {
            self.waits = Some(Self::wait(cx));
        }

        cx.notify();
    }

    fn offer_the_name(
        &mut self,
        proposed: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match proposed {
            Some(proposed) if self.name.is_none() => {
                let bar = cx.new(|cx| NameBar::new(&self.editing, proposed, window, cx));

                spend_the_key_down(window, cx);
                window.focus(&bar.read(cx).first(cx), cx);
                bar.update(cx, NameBar::choose_the_name);
                self.name = Some(bar);
                self.side.update(cx, Side::uncover_the_text);
            }

            None if self.name.take().is_some() => {
                spend_the_key_down(window, cx);
                self.take_the_focus(window, cx);
            }

            _ => {}
        }
    }

    fn wait(cx: &Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LATE_AFTER).await;

            let _the_page_may_be_gone = this.update(cx, |paper, cx| {
                paper.has_waited_long = true;
                cx.notify();
            });
        })
    }

    fn offer_the_restart(&mut self, restart: Option<Action>, cx: &mut Context<Self>) {
        let is_the_same = self.restart.as_ref().map(|(action, _)| action) == restart.as_ref();

        if is_the_same {
            return;
        }

        self.restart = restart
            .zip(self.controls.clone())
            .map(|(action, controls)| {
                let button =
                    cx.new(|cx| ActionButton::new(controls, action.clone(), Look::Plain, cx));

                (action, button)
            });
    }

    fn does(&self, deed: EditorDeed, cx: &mut Context<Self>) {
        self.editing
            .update(cx, |editing, cx| editing.press(deed, cx));
    }

    fn find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let bar = self.find.clone().unwrap_or_else(|| {
            let bar = cx.new(|cx| FindBar::new(&self.editing, window, cx));

            cx.subscribe_in(&bar, window, |paper, _, _: &PutAway, window, cx| {
                paper.find = None;
                spend_the_key_down(window, cx);
                paper.take_the_focus(window, cx);
                cx.notify();
            })
            .detach();
            bar
        });

        window.focus(&bar.read(cx).first(cx), cx);
        self.find = Some(bar);
        self.side.update(cx, Side::uncover_the_text);
        cx.notify();
    }

    fn covers_the_text(&self, window: &Window, cx: &Context<Self>) -> bool {
        !self.room.is_wide(window) && self.side.read(cx).panel().is_some()
    }

    fn shown_find_bar(&self, window: &Window, cx: &Context<Self>) -> Option<Entity<FindBar>> {
        self.find
            .clone()
            .filter(|_| !self.covers_the_text(window, cx))
    }

    fn turn_the_find_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.shown_find_bar(window, cx) {
            Some(bar) => bar.update(cx, FindBar::put_away),
            None => self.find(window, cx),
        }
    }

    fn turn_over(&self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.side
            .update(cx, |side, cx| side.turn_over(panel, window, cx));
    }

    fn tools(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let deeds = self
            .editing
            .read(cx)
            .read(cx, |session, editor| editor.deeds(session));

        let deeds = deeds.into_iter().map(|shown| {
            let (paper, deed) = (cx.entity(), shown.deed);

            let button = if deed == EditorDeed::SaveAs {
                Button::icon_only(shown.label, shown.label, Icon::SaveAs)
            } else {
                Button::new(shown.label, shown.label)
            };

            button
                .look(if deed == EditorDeed::Save {
                    Look::Primary
                } else {
                    Look::Plain
                })
                .refused(shown.refused)
                .on_press(move |_, cx| paper.update(cx, |paper, cx| paper.does(deed, cx)))
        });

        let finding = cx.entity();
        let find = Button::new("find-in-the-text", Search::LABEL)
            .expanded(self.shown_find_bar(window, cx).is_some())
            .on_press(move |window, cx| {
                finding.update(cx, |paper, cx| paper.turn_the_find_bar(window, cx));
            });

        let look_up = (!self.room.is_wide(window)).then(|| {
            let paper = cx.entity();

            Button::new("look-up", FoundInstruction::LABEL)
                .expanded(self.side.read(cx).panel() == Some(Panel::LookUp))
                .on_press(move |window, cx| {
                    paper.update(cx, |paper, cx| {
                        paper.turn_over(Panel::LookUp, window, cx);
                    });
                })
        });

        div()
            .id("tools")
            .role(Role::Toolbar)
            .aria_label(Editor::DEEDS)
            .capture_any_mouse_down(|_, window, _| window.prevent_default())
            .flex()
            .flex_none()
            .flex_wrap()
            .gap(px(8.0))
            .children(deeds)
            .child(find)
            .children(look_up)
            .into_any_element()
    }

    fn blank(&self, blank: &EditorBlank, cx: &Context<Self>) -> AnyElement {
        let editing = self.editing.clone();
        let on_again = move |_: &mut Window, cx: &mut App| {
            editing.update(cx, |editing, cx| editing.change(cx, Editor::try_again));
        };

        no_text(blank, on_again, Skin::of(cx))
    }

    fn arriving(blank: &EditorBlank, skin: Skin) -> AnyElement {
        div()
            .id("arriving")
            .role(Role::Status)
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(6.0))
            .children(coming(blank, skin))
            .child(div().text_color(skin.muted).child(blank.words.clone()))
            .into_any_element()
    }

    fn middle(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let is_wide = self.room.is_wide(window);
        let explained = self
            .side
            .read(cx)
            .explanation()
            .filter(|_| !is_wide)
            .map(ShownExplanation::in_a_line);

        let is_covered = self.covers_the_text(window, cx);
        let hint = explained.map(|words| Self::hint(words, window, cx));

        let around =
            || AnyView::from(self.side.clone()).cached(StyleRefinement::default().size_full());

        div()
            .relative()
            .flex()
            .flex_1()
            .gap(px(16.0))
            .min_h(px(LOWEST_TEXT))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .gap(px(4.0))
                    .min_w_0()
                    .min_h_0()
                    .child(div().flex_1().min_h_0().child(self.code.clone()))
                    .children(hint),
            )
            .when(is_wide, |middle| {
                middle.child(div().flex_none().w(px(SIDE)).h_full().child(around()))
            })
            .when(is_covered, |middle| {
                middle.child(
                    div()
                        .absolute()
                        .inset_0()
                        .occlude()
                        .bg(Skin::of(cx).ground)
                        .child(around()),
                )
            })
            .into_any_element()
    }

    fn hint(words: String, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        Self::line_that_opens(Panel::Explanation, words, window, cx)
            .debug_selector(|| "hint".to_owned())
            .w_full()
            .text_color(Skin::of(cx).muted)
            .into_any_element()
    }

    fn line_that_opens(
        panel: Panel,
        words: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let skin = Skin::of(cx);
        let stop = a_stop(
            SharedString::from(format!("stop {}", panel.title())),
            window,
            cx,
        );
        let paper = cx.entity();

        div()
            .id(panel.title())
            .role(Role::Button)
            .aria_label(format!("{}. {words}", panel.title()))
            .keeps_in_sight(&stop)
            .flex_none()
            .h(px(32.0))
            .px(px(8.0))
            .rounded(px(10.0))
            .line_height(px(32.0))
            .truncate()
            .cursor_pointer()
            .hover(|line| line.bg(skin.hover))
            .focus_visible(|line| skin.ring(line))
            .on_click(move |_, window, cx| {
                paper.update(cx, |paper, cx| paper.turn_over(panel, window, cx));
            })
            .child(words)
    }

    fn foot(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let skin = Skin::of(cx);
        let in_words = self.side.read(cx).in_words().to_owned();

        let mistakes = (!self.room.is_wide(window)).then(|| {
            Self::line_that_opens(Panel::Mistakes, in_words.clone(), window, cx)
                .debug_selector(|| "mistakes-in-words".to_owned())
                .flex_1()
                .min_w(px(ROOM_FOR_THE_MISTAKES))
                .text_color(skin.accent)
        });

        let editing = self.editing.read(cx);
        let editor = editing.editor();
        let working = editing
            .fraction()
            .map(|fraction| Progress::new(in_words, fraction, Tone::Quiet));
        let refused = editing.refused().map(|words| {
            div()
                .id("refused")
                .role(Role::Status)
                .text_color(skin.warning)
                .child(words.to_owned())
        });

        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .gap_x(px(20.0))
            .gap_y(px(4.0))
            .min_h(px(36.0))
            .children(
                editor
                    .place_in_words()
                    .map(|place| div().even_figures().text_color(skin.muted).child(place)),
            )
            .children(mistakes)
            .children(working.map(|working| div().w(px(120.0)).child(working)))
            .children(
                editor
                    .saving(since_the_epoch())
                    .map(|saving| saving_line(&saving, skin)),
            )
            .children(refused)
            .when(self.has_waited_long, |foot| {
                foot.child(self.without_the_check())
            })
            .children(self.restart.as_ref().map(|(_, button)| button.clone()))
            .into_any_element()
    }

    fn without_the_check(&self) -> AnyElement {
        let (saving, calling_off) = (self.editing.clone(), self.editing.clone());

        div()
            .flex()
            .flex_wrap()
            .gap(px(8.0))
            .child(
                Button::new("without-the-check", ShownSaving::WITHOUT_THE_CHECK).on_press(
                    move |_, cx| {
                        saving.update(cx, |editing, cx| {
                            editing.change(cx, Editor::save_without_the_check);
                        });
                    },
                ),
            )
            .child(
                Button::new("call-off", ShownSaving::CALL_OFF).on_press(move |_, cx| {
                    calling_off.update(cx, |editing, cx| {
                        editing.turn(cx, Editor::call_off_saving);
                    });
                }),
            )
            .into_any_element()
    }
}

pub fn no_text(
    blank: &EditorBlank,
    on_again: impl Fn(&mut Window, &mut App) + 'static,
    skin: Skin,
) -> AnyElement {
    let again = blank
        .can_be_tried_again
        .then(|| Button::new("again", EditorBlank::TRY_AGAIN).on_press(on_again));
    let coming = coming(blank, skin).map(|coming| div().w(px(320.0)).child(coming));

    Empty::new(Icon::Code, blank.title.clone(), blank.words.clone())
        .children(coming)
        .children(again)
        .into_any_element()
}

fn coming(blank: &EditorBlank, skin: Skin) -> Option<AnyElement> {
    let transfer = blank.transfer.as_ref()?;

    Some(
        div()
            .flex()
            .flex_col()
            .gap(px(6.0))
            .child(div().text_color(skin.text).child(transfer.words.clone()))
            .child(Progress::new(
                blank.title.clone(),
                transfer.fraction.unwrap_or_default(),
                transfer.tone,
            ))
            .into_any_element(),
    )
}

pub fn saving_line(saving: &ShownSaving, skin: Skin) -> AnyElement {
    div()
        .id("saving")
        .debug_selector(|| "saving".to_owned())
        .role(Role::Status)
        .flex()
        .flex_col()
        .gap(px(4.0))
        .min_w_0()
        .child(crate::ui::pages::state_line(
            saving.words.clone(),
            saving.tone,
            skin,
        ))
        .children(
            saving
                .fraction
                .map(|fraction| Progress::new(saving.words.clone(), fraction, saving.tone)),
        )
        .into_any_element()
}

impl Render for Paper {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = self.editing.read(cx).editor();
        let has_text = editor.is_open() || !editor.text().is_empty();
        let blank = editor.blank(since_the_epoch());

        let paper = div()
            .key_context(EDITOR)
            .on_action(cx.listener(|paper, _: &keys::Save, _, cx| {
                paper.does(EditorDeed::Save, cx);
            }))
            .on_action(cx.listener(|paper, _: &keys::SaveAs, _, cx| {
                paper.does(EditorDeed::SaveAs, cx);
            }))
            .on_action(cx.listener(|paper, _: &keys::Find, window, cx| paper.find(window, cx)))
            .flex()
            .flex_1()
            .flex_col()
            .gap(px(12.0))
            .min_h_0()
            .w_full();

        match blank {
            Some(blank) if !has_text => paper.child(self.blank(&blank, cx)),

            blank => paper
                .child(self.tools(window, cx))
                .children(self.shown_find_bar(window, cx))
                .children(self.name.clone())
                .children(blank.map(|blank| Self::arriving(&blank, Skin::of(cx))))
                .child(self.middle(window, cx))
                .child(self.foot(window, cx)),
        }
    }
}

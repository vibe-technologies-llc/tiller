use std::time::{Duration, Instant};

use gpui::{
    Context, Entity, FocusHandle, FontWeight, IntoElement, Render, Role, Task, Window, div,
    prelude::*, px,
};

use crate::{
    assistant::{Asking, Assistant, Stage, shown},
    ui::{
        fonts::MONO,
        parts::{
            button::{Button, Look},
            icon::{Glyph, Icon},
            sight::covers_what_is_below,
        },
        pressed::spend_the_key_down,
        skin::Skin,
    },
};

const WIDTH: f32 = 560.0;
const TALLEST_SCRIPT: f32 = 220.0;
const TALLEST_MACRO: f32 = 127.0;
const AROUND_A_TEXT: f32 = 22.0;
const ROW: f32 = 21.0;
const LETTERS_IN_A_ROW: usize = 60;
const BETWEEN_COUNTS: Duration = Duration::from_millis(500);
const NOT_YET: &str = "Read it first. It can be pressed in a moment.";
const NOT_THE_OPEN_ONE: &str = "This is not the printer open in the window.";
const MACRO_DOES: &str = "What the macro does";

pub struct AssistantAsks {
    assistant: Entity<Assistant>,
    serial: Option<u64>,
    no: FocusHandle,
    yes: FocusHandle,
    counting: Task<()>,
}

impl AssistantAsks {
    pub fn new(assistant: Entity<Assistant>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe_in(&assistant, window, |asks, _, window, cx| {
            asks.look_again(window, cx);
        })
        .detach();

        let mut asks = Self {
            assistant,
            serial: None,
            no: cx.focus_handle(),
            yes: cx.focus_handle(),
            counting: Task::ready(()),
        };

        asks.look_again(window, cx);
        asks
    }

    pub fn holds_focus(&self, window: &Window) -> bool {
        self.no.is_focused(window) || self.yes.is_focused(window)
    }

    fn look_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let asking = self.assistant.read(cx).asking();
        let serial = asking.map(|asking| asking.serial);

        if serial == self.serial {
            return;
        }

        self.serial = serial;
        self.no = cx.focus_handle().tab_stop(true);
        self.yes = cx.focus_handle().tab_stop(true);
        self.counting = Task::ready(());

        if serial.is_some() {
            window.request_attention();
            self.counting = cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor().timer(BETWEEN_COUNTS).await;

                    if this.update(cx, |_, cx| cx.notify()).is_err() {
                        return;
                    }
                }
            });
        }

        cx.notify();
    }

    fn buttons(&self, asking: &Asking, now: Instant) -> impl IntoElement {
        let serial = asking.serial;
        let is_armed = asking.is_armed(now);
        let is_checking = asking.stage == Stage::Checking;
        let (refusing, allowing) = (self.assistant.clone(), self.assistant.clone());

        let no = Button::new(("assistant-no", serial), "No")
            .focus(&self.no)
            .on_press(move |window, cx| {
                spend_the_key_down(window, cx);
                refusing.update(cx, |assistant, cx| assistant.say_no(serial, cx));
            });
        let yes = Button::new(("assistant-yes", serial), "Allow")
            .look(Look::Danger)
            .focus(&self.yes)
            .busy(is_checking)
            .refused((!is_armed && !is_checking).then_some(NOT_YET))
            .on_press(move |window, cx| {
                spend_the_key_down(window, cx);
                allowing.update(cx, |assistant, cx| assistant.say_yes(serial, cx));
            });

        div().flex().gap(px(8.0)).child(no).child(yes)
    }
}

fn said_of_what_is_out_of_sight(text: &str, tallest: f32) -> Option<String> {
    let rows: usize = text
        .lines()
        .map(|line| line.chars().count().div_ceil(LETTERS_IN_A_ROW).max(1))
        .sum();
    let lines = text.lines().count();
    let is_all_in_sight = f32::from(u16::try_from(rows).unwrap_or(u16::MAX)) * ROW <= tallest;

    (!is_all_in_sight).then(|| match lines {
        1 => "One long line. Scroll to read all of it.".to_owned(),
        _ => format!("{lines} lines in all. Scroll to read every one."),
    })
}

fn a_text(id: &'static str, text: &str, tallest: f32, skin: Skin) -> impl IntoElement {
    let text = shown(text);
    let out_of_sight = said_of_what_is_out_of_sight(&text, tallest - AROUND_A_TEXT);

    let lines: Vec<_> = text
        .lines()
        .map(|line| div().min_h(px(ROW)).child(line.to_owned()))
        .collect();

    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .id(id)
                .debug_selector(|| id.to_owned())
                .max_h(px(tallest))
                .overflow_y_scroll()
                .p(px(10.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(skin.border)
                .bg(skin.ground)
                .font_family(MONO)
                .text_size(px(13.0))
                .children(lines),
        )
        .children(out_of_sight.map(|words| {
            div()
                .text_size(px(13.0))
                .text_color(skin.warning)
                .child(words)
        }))
}

fn what_a_macro_does(text: &str, skin: Skin) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap(px(4.0))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(skin.muted)
                .child(MACRO_DOES),
        )
        .child(a_text("assistant-macro", text, TALLEST_MACRO, skin))
}

fn for_which_printer(printer: &str, who: String, is_another: bool, skin: Skin) -> impl IntoElement {
    let printer = div()
        .debug_selector(|| format!("asked for {printer}"))
        .text_size(px(16.0))
        .font_weight(FontWeight::SEMIBOLD)
        .child(printer.to_owned());
    let another = is_another.then(|| {
        div()
            .debug_selector(|| "asked-for-another".to_owned())
            .text_size(px(13.0))
            .text_color(skin.muted)
            .child(NOT_THE_OPEN_ONE)
    });

    div()
        .flex()
        .gap(px(8.0))
        .child(Glyph::new(Icon::Assistant).colour(skin.warning))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(printer)
                .children(another)
                .child(div().text_color(skin.warning).truncate().child(who)),
        )
}

impl Render for AssistantAsks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);
        let now = cx.background_executor().now();
        let assistant = self.assistant.read(cx);
        let is_another = assistant.asks_about_another_printer(cx);
        let Some(asking) = assistant.asking() else {
            return div();
        };

        let proposal = asking.proposal().clone();
        let printer = asking.printer.clone();
        let who = format!("An assistant asks · {}", asking.client);
        let title = shown(&proposal.title);
        let words = match asking.about_the_file() {
            Some(facts) => format!("{} {}.", proposal.words, shown(facts)),
            None => proposal.words.clone(),
        };
        let left = asking.left(now).as_secs();

        let panel = div()
            .id("assistant-asks")
            .debug_selector(|| "assistant-asks".to_owned())
            .role(Role::Alert)
            .aria_label(format!("{printer}: {title} {who}"))
            .occlude()
            .relative()
            .child(covers_what_is_below())
            .flex()
            .flex_col()
            .gap(px(10.0))
            .w_full()
            .max_w(px(WIDTH))
            .p(px(16.0))
            .rounded(px(10.0))
            .border_1()
            .border_color(skin.warning)
            .bg(skin.raised)
            .child(for_which_printer(&printer, who, is_another, skin))
            .child(
                div()
                    .text_size(px(18.0))
                    .line_height(px(24.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().text_color(skin.muted).child(words))
            .children(
                proposal
                    .script
                    .as_deref()
                    .map(|script| a_text("assistant-script", script, TALLEST_SCRIPT, skin)),
            )
            .children(
                proposal
                    .behind
                    .as_deref()
                    .map(|behind| what_a_macro_does(behind, skin)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(4.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(skin.muted)
                            .child(format!("Not done unless you allow it. {left} s left.")),
                    )
                    .child(self.buttons(asking, now)),
            );

        div()
            .absolute()
            .bottom(px(16.0))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .px(px(16.0))
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_is_asked_is_told_of_lines_below_the_edge() {
        let said = |text: &str| said_of_what_is_out_of_sight(text, 200.0);

        assert_eq!(said("G28\nG1 X10"), None);
        assert_eq!(
            said(&format!("G28{}M104 S300", "\n".repeat(30))).as_deref(),
            Some("31 lines in all. Scroll to read every one.")
        );
        assert_eq!(
            said(&format!("G28{};", " ".repeat(900))).as_deref(),
            Some("One long line. Scroll to read all of it.")
        );
    }
}

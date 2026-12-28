use std::{cell::RefCell, rc::Rc};

use gpui::{
    Bounds, Entity, EntityInputHandler as _, Focusable as _, IntoElement, Modifiers, MouseButton,
    Pixels, Render, TestAppContext, VisualTestContext, div, point, prelude::*, px,
};
use tiller_client::{Degrees, Scale};

use super::{
    choice::Choice,
    list::{Chosen, List},
    number_field::{NumberField, Settled},
    slider::Slider,
    target_field::TargetField,
    text_field::TextField,
};
use crate::ui::prepare;

const PERCENT: Scale = Scale {
    lowest: 0.0,
    highest: 100.0,
    step: 5.0,
    decimals: 0,
};
const NOZZLE: Scale = Scale {
    lowest: 0.0,
    highest: 300.0,
    step: 5.0,
    decimals: 0,
};
const ONE_LINE: f32 = 24.0;

fn command(key: &str) -> String {
    let held = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };

    format!("{held}-{key}")
}

fn show<V: Render>(
    cx: &mut TestAppContext,
    build: impl FnOnce(&mut gpui::Window, &mut gpui::Context<V>) -> V + 'static,
) -> (Entity<V>, VisualTestContext) {
    cx.update(prepare);

    let (view, window) = cx.add_window_view(build);

    window.run_until_parked_with_frame();
    (view, window)
}

fn typing(cx: &mut TestAppContext) -> (Entity<TextField>, VisualTestContext) {
    let (field, mut window) = show(cx, |window, cx| TextField::new("Name", "", window, cx));

    window.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    window.run_until_parked_with_frame();
    (field, window)
}

fn text(field: &Entity<TextField>, window: &VisualTestContext) -> String {
    window.read(|cx| field.read(cx).text().to_owned())
}

#[gpui::test]
fn typing_replaces_the_selection_and_can_be_undone(cx: &mut TestAppContext) {
    let (field, mut window) = typing(cx);

    window.simulate_input("benchy");
    window.simulate_keystrokes("shift-left shift-left");
    window.simulate_input("ż");

    assert_eq!(text(&field, &window), "bencż");

    window.simulate_keystrokes("backspace");

    assert_eq!(text(&field, &window), "benc");

    window.simulate_keystrokes(&command("z"));

    assert_eq!(text(&field, &window), "bencż");

    window.simulate_keystrokes(&command("shift-z"));

    assert_eq!(text(&field, &window), "benc");
}

#[gpui::test]
fn text_is_cut_and_pasted_as_one_line(cx: &mut TestAppContext) {
    let (field, mut window) = typing(cx);

    window.simulate_input("shed");
    window.simulate_keystrokes(&command("a"));
    window.simulate_keystrokes(&command("x"));

    assert_eq!(text(&field, &window), "");

    window.simulate_keystrokes(&command("v"));
    window.simulate_keystrokes(&command("v"));

    assert_eq!(text(&field, &window), "shedshed");

    window.update(|_, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("one\ntwo".to_owned()));
    });
    window.simulate_keystrokes(&command("a"));
    window.simulate_keystrokes(&command("v"));

    assert!(!text(&field, &window).contains('\n'));
}

#[gpui::test]
fn a_masked_field_gives_nothing_away(cx: &mut TestAppContext) {
    let (field, mut window) = show(cx, |window, cx| {
        TextField::new("Password", "", window, cx).masked()
    });

    window.update(|window, cx| {
        cx.write_to_clipboard(gpui::ClipboardItem::new_string("before".to_owned()));
        window.focus(&field.focus_handle(cx), cx);
    });
    window.run_until_parked_with_frame();
    window.simulate_input("two żwords");

    for keys in ["a", "c", "x"] {
        window.simulate_keystrokes(&command(keys));
    }

    let copied = window.read(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    let told = window.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.text_for_range(0..3, &mut None, window, cx)
        })
    });

    assert_eq!(text(&field, &window), "two żwords");
    assert_eq!(copied.as_deref(), Some("before"));
    assert_eq!(told, None);

    window.simulate_keystrokes("end");
    window.simulate_keystrokes(if cfg!(target_os = "macos") {
        "alt-backspace"
    } else {
        "ctrl-backspace"
    });

    assert_eq!(text(&field, &window), "");
}

#[gpui::test]
fn a_number_steps_by_key_and_is_told_only_when_it_fits(cx: &mut TestAppContext) {
    let (field, mut window) = show(cx, |window, cx| {
        NumberField::new("Fan", 95.0, PERCENT, "%", window, cx)
    });
    let told = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&told);

    window.update(|window, cx| {
        cx.subscribe(&field, move |_, Settled(value), _| {
            heard.borrow_mut().push(*value);
        })
        .detach();
        window.focus(&field.focus_handle(cx), cx);
    });
    window.run_until_parked_with_frame();
    window.simulate_keystrokes("up up down");

    assert_eq!(*told.borrow(), [100.0, 100.0, 95.0]);

    window.simulate_keystrokes(&command("a"));
    window.simulate_input("250");
    window.simulate_keystrokes("enter");

    assert_eq!(told.borrow().len(), 3);

    window.simulate_keystrokes(&command("a"));
    window.simulate_input("40");

    assert_eq!(told.borrow().len(), 3);

    window.simulate_keystrokes("enter");

    assert_eq!(told.borrow().last(), Some(&40.0));
}

struct Spans {
    chosen: usize,
}

impl Render for Spans {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
        let spans = cx.entity();

        Choice::new(
            "spans",
            "Time",
            ["7 days", "30 days", "All time"],
            self.chosen,
            move |chosen, _, cx| {
                spans.update(cx, |spans, cx| {
                    spans.chosen = chosen;
                    cx.notify();
                });
            },
        )
        .segmented()
    }
}

#[gpui::test]
fn the_arrows_go_round_a_segmented_choice(cx: &mut TestAppContext) {
    let (spans, mut window) = show(cx, |_, _| Spans { chosen: 0 });
    let chosen = |window: &VisualTestContext| window.read(|cx| spans.read(cx).chosen);
    let last = window.debug_bounds("Time All time").unwrap();

    window.simulate_click(last.center(), Modifiers::default());
    window.run_until_parked_with_frame();

    assert_eq!(chosen(&window), 2);

    for (key, then) in [("right", 0), ("left", 2), ("home", 0), ("end", 2)] {
        window.simulate_keystrokes(key);
        window.run_until_parked_with_frame();

        assert_eq!(chosen(&window), then, "{key}");
    }
}

#[gpui::test]
fn a_slider_sends_once_when_it_is_let_go(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let kept = Rc::clone(&sent);
    let (_, mut window) = show(cx, move |_, cx| {
        Slider::new(
            "Fan",
            0.0,
            PERCENT,
            "%",
            move |value, _, _| {
                kept.borrow_mut().push(value);
                None
            },
            cx,
        )
    });
    let track: Bounds<Pixels> = window.debug_bounds("Fan").unwrap();
    let nothing_held = Modifiers::default();

    window.simulate_mouse_down(track.center(), MouseButton::Left, nothing_held);

    for past_the_middle in [10.0, 40.0, 5000.0] {
        window.simulate_mouse_move(
            track.center() + point(px(past_the_middle), px(0.0)),
            MouseButton::Left,
            nothing_held,
        );
    }

    window.run_until_parked_with_frame();

    assert!(sent.borrow().is_empty());

    window.simulate_mouse_up(
        track.center() + point(px(5000.0), px(0.0)),
        MouseButton::Left,
        nothing_held,
    );
    window.run_until_parked_with_frame();

    assert_eq!(*sent.borrow(), [100.0]);
}

#[gpui::test]
fn a_long_list_draws_few_rows_and_is_walked_by_key(cx: &mut TestAppContext) {
    let drawn = Rc::new(RefCell::new(0));
    let counted = Rc::clone(&drawn);
    let (list, mut window) = show(cx, move |_, cx| {
        List::new(
            "Files",
            5000,
            move |index, _, _, _| {
                *counted.borrow_mut() += 1;
                gpui::IntoElement::into_any_element(index.to_string())
            },
            cx,
        )
    });
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&chosen);

    window.update(|window, cx| {
        cx.subscribe(&list, move |_, Chosen(index), _| {
            heard.borrow_mut().push(*index);
        })
        .detach();
        window.focus(&list.focus_handle(cx), cx);
    });
    window.run_until_parked_with_frame();
    window.simulate_keystrokes("down down enter end enter");

    assert_eq!(*chosen.borrow(), [1, 4999]);
    assert!(*drawn.borrow() < 500, "{} rows", drawn.borrow());
}

struct NarrowBox<V> {
    width: Pixels,
    inner: Entity<V>,
}

impl<V: Render> Render for NarrowBox<V> {
    fn render(&mut self, _: &mut gpui::Window, _: &mut gpui::Context<Self>) -> impl IntoElement {
        div()
            .w(self.width)
            .text_size(px(14.0))
            .line_height(px(21.0))
            .child(self.inner.clone())
    }
}

fn assert_unit_beside_number(
    window: &mut VisualTestContext,
    text_selector: &str,
    unit_selector: &str,
    context: &str,
) {
    let (text, unit) = window.update(|window, _| {
        (
            window.debug_bounds(text_selector).unwrap(),
            window.debug_bounds(unit_selector).unwrap(),
        )
    });

    assert!(
        unit.size.height <= px(ONE_LINE),
        "{context}: unit wrapped to height {:?}",
        unit.size.height
    );
    assert!(
        unit.top() >= text.top() && unit.bottom() <= text.bottom(),
        "{context}: unit {unit:?} is not on the line of text {text:?}"
    );
    assert!(
        unit.left() >= text.right() - px(1.0),
        "{context}: unit {unit:?} overlaps text {text:?}"
    );
}

#[gpui::test]
fn a_target_field_keeps_its_unit_on_one_line_beside_the_number(cx: &mut TestAppContext) {
    for degrees in [Degrees::Celsius, Degrees::Fahrenheit] {
        let (box_view, mut window) = show(cx, move |window, cx| {
            let inner = cx.new(|cx| {
                let mut field = TargetField::new("Hotend", 215.0, NOZZLE, |_, _| None, window, cx);

                field.measure_in(degrees, cx);
                field
            });

            NarrowBox {
                width: px(148.0),
                inner,
            }
        });

        let field = window.read(|cx| box_view.read(cx).inner.clone());

        assert_unit_beside_number(
            &mut window,
            "Target of Hotend",
            "unit of Hotend",
            &format!("{degrees:?} idle"),
        );

        window.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
        window.run_until_parked_with_frame();

        assert_unit_beside_number(
            &mut window,
            "Target of Hotend",
            "unit of Hotend",
            &format!("{degrees:?} focused"),
        );

        window.simulate_input("220");
        window.run_until_parked_with_frame();

        assert_unit_beside_number(
            &mut window,
            "Target of Hotend",
            "unit of Hotend",
            &format!("{degrees:?} typed"),
        );
    }
}

#[gpui::test]
fn a_number_field_keeps_its_unit_on_one_line_beside_the_number(cx: &mut TestAppContext) {
    for unit in ["°C", "°F", "%", "mm/s", "a second"] {
        let (_, mut window) = show(cx, move |window, cx| {
            let inner = cx.new(|cx| NumberField::new("Speed", 150.0, NOZZLE, unit, window, cx));

            NarrowBox {
                width: px(180.0),
                inner,
            }
        });

        assert_unit_beside_number(&mut window, "Speed", "unit of Speed", unit);
    }
}

#[gpui::test]
fn a_slider_keeps_its_unit_on_one_line_while_typed_in(cx: &mut TestAppContext) {
    for unit in ["%", "mm/s"] {
        let (_, mut window) = show(cx, move |_, cx| {
            let inner =
                cx.new(|cx| Slider::new("Part fan", 40.0, PERCENT, unit, |_, _, _| None, cx));

            NarrowBox {
                width: px(320.0),
                inner,
            }
        });
        let figure = window.debug_bounds("value of Part fan").unwrap();

        window.simulate_click(figure.center(), Modifiers::default());
        window.run_until_parked_with_frame();

        let (box_bounds, unit_bounds) = window.update(|window, _| {
            (
                window.debug_bounds("value of Part fan").unwrap(),
                window.debug_bounds("unit of Part fan").unwrap(),
            )
        });

        assert!(
            unit_bounds.size.height <= px(ONE_LINE),
            "{unit}: unit wrapped to height {:?}",
            unit_bounds.size.height
        );
        assert!(
            unit_bounds.top() >= box_bounds.top() && unit_bounds.bottom() <= box_bounds.bottom(),
            "{unit}: unit {unit_bounds:?} is not inside figure {box_bounds:?}"
        );
        assert!(
            unit_bounds.right() <= box_bounds.right(),
            "{unit}: unit {unit_bounds:?} sticks out of figure {box_bounds:?}"
        );
    }
}

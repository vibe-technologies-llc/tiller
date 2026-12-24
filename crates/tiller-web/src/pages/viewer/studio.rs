use std::time::Duration;

use leptos::{html, prelude::*};
use tiller_client::{Easel, Painting, PaintingDue, ViewerScene};
use wasm_bindgen::{Clamped, JsCast as _};
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement, ImageData};

use crate::browser::{uptime, wake_after};

const LONGEST_SLICE: Duration = Duration::from_millis(10);

#[derive(Clone, Copy)]
pub struct Studio(StoredValue<Bench, LocalStorage>);

#[derive(Default)]
struct Bench {
    canvas: NodeRef<html::Canvas>,
    easel: Easel,
    painting: Option<(Painting, bool)>,
    former: Option<Painting>,
    has_a_frame: bool,
}

enum Next {
    Frame,
    Nap(Duration),
    Rest,
}

impl Studio {
    pub fn with(canvas: NodeRef<html::Canvas>) -> Self {
        Self(StoredValue::new_local(Bench {
            canvas,
            ..Bench::default()
        }))
    }

    pub fn show(self, scene: Option<ViewerScene>) {
        let is_new = self
            .0
            .try_update_value(|bench| bench.put_up(scene))
            .unwrap_or_default();

        if is_new {
            self.ask_for_a_frame();
        }
    }

    fn ask_for_a_frame(self) {
        let had_one = self
            .0
            .try_update_value(|bench| std::mem::replace(&mut bench.has_a_frame, true));

        if had_one == Some(false) {
            request_animation_frame(move || self.go_on());
        }
    }

    fn go_on(self) {
        let next = self.0.try_update_value(|bench| {
            bench.has_a_frame = false;
            bench.paint_a_slice()
        });

        match next {
            Some(Next::Frame) => self.ask_for_a_frame(),

            Some(Next::Nap(nap)) => {
                let _it_is_painted_with_the_next_change =
                    wake_after(nap, move || self.ask_for_a_frame());
            }

            Some(Next::Rest) | None => {}
        }
    }
}

impl Bench {
    fn put_up(&mut self, scene: Option<ViewerScene>) -> bool {
        if scene.is_none() {
            self.painting = None;
            self.former = None;
            self.easel = Easel::default();
            return false;
        }

        self.easel.put_up(scene, uptime())
    }

    fn paint_a_slice(&mut self) -> Next {
        let ends = uptime() + LONGEST_SLICE;

        loop {
            if let Some((painting, is_quick)) = self.painting.take()
                && !self.easel.is_to_be_dropped(painting.scene(), is_quick)
            {
                self.paint(painting, is_quick, ends);
            } else {
                let now = uptime();

                self.painting = match self.easel.due(now) {
                    PaintingDue::Nothing => return Next::Rest,
                    PaintingDue::At(moment) => return Next::Nap(moment.saturating_sub(now)),
                    PaintingDue::Quick(scene) => Some((Painting::of(scene, true, None), true)),

                    PaintingDue::Whole(scene) => {
                        Some((Painting::of(scene, false, self.former.take()), false))
                    }
                };
            }

            if uptime() >= ends {
                return Next::Frame;
            }
        }
    }

    fn paint(&mut self, mut painting: Painting, is_quick: bool, ends: Duration) {
        let is_done = loop {
            if painting.go_on() {
                break true;
            }

            if uptime() >= ends {
                break false;
            }
        };

        if !is_done {
            self.painting = Some((painting, is_quick));
            return;
        }

        if let Some(canvas) = self.canvas.get_untracked() {
            let _without_a_context_the_words_remain = hang(&canvas, &painting);
        }

        self.easel.shows(painting.scene().clone(), is_quick);

        if !is_quick {
            self.former = Some(painting);
        }
    }
}

fn hang(canvas: &HtmlCanvasElement, painting: &Painting) -> Option<()> {
    let [width, height] = painting.size();

    let picture =
        ImageData::new_with_u8_clamped_array_and_sh(Clamped(painting.pixels()), width, height)
            .ok()?;
    let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;

    if [canvas.width(), canvas.height()] != [width, height] {
        canvas.set_width(width);
        canvas.set_height(height);
    }

    context.put_image_data(&picture, 0.0, 0.0).ok()
}

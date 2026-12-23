use gpui::{App, Entity, prelude::*};
use tiller_client::{Step, Strides};

use crate::ui::controls::{ActionButton, Controls};

pub struct StepButtons {
    pub strides: Strides,
    pub chosen: usize,
    pub back: Entity<ActionButton>,
    pub forth: Entity<ActionButton>,
}

impl StepButtons {
    pub fn new(controls: &Controls, strides: Strides, cx: &mut App) -> Self {
        let chosen = strides.usual;
        let stride = &strides.all[chosen];
        let button = |step: &Step, cx: &mut App| {
            cx.new(|cx| ActionButton::for_a_step(controls.clone(), step, cx))
        };

        Self {
            back: button(&stride.back, cx),
            forth: button(&stride.forth, cx),
            chosen,
            strides,
        }
    }

    pub fn choose(&mut self, chosen: usize, cx: &mut App) {
        let stride = &self.strides.all[chosen];

        self.back.update(cx, |back, cx| back.take(&stride.back, cx));
        self.forth
            .update(cx, |forth, cx| forth.take(&stride.forth, cx));
        self.chosen = chosen;
    }
}

use gpui::{Context, Entity, Window, prelude::*};
use tiller_client::{LightsSetting, StripPicture};

use super::Showcase;
use crate::ui::{
    pages::{LightsKnobs, StripDrawing},
    parts::card::Card,
};

pub struct StripsOfLights {
    drawings: [Entity<StripDrawing>; 2],
    knobs: Entity<LightsKnobs>,
}

impl StripsOfLights {
    pub fn new(window: &mut Window, cx: &mut Context<Showcase>) -> Self {
        let knobs = cx.new(|_| LightsKnobs::new(|_, _| {}));

        knobs.update(cx, |knobs, cx| {
            knobs.show(&LightsSetting::for_show(), window, cx);
        });

        Self {
            drawings: [12, 300]
                .map(|lights| cx.new(|_| StripDrawing::new(StripPicture::for_show(lights)))),
            knobs,
        }
    }

    pub fn card(&self) -> Card {
        Card::new("Strips of lights")
            .children(self.drawings.clone())
            .child(self.knobs.clone())
    }
}

use gpui::{
    Bounds, Context, IntoElement, Pixels, Point, ScrollHandle, Styled as _, canvas, point, px,
};
use tiller_client::{InSight, pull_at_an_edge};

const HEIGHT_BEFORE_IT_IS_MEASURED: f64 = 800.0;

pub struct Viewport {
    scroll: ScrollHandle,
    place: Option<Place>,
}

#[derive(Clone, Copy, PartialEq)]
struct Place {
    below_the_top_of_the_page: Pixels,
    width: Pixels,
}

impl Viewport {
    pub fn new(scroll: ScrollHandle) -> Self {
        Self {
            scroll,
            place: None,
        }
    }

    pub fn width(&self) -> Option<Pixels> {
        self.place.map(|place| place.width)
    }

    pub fn top_left(&self) -> Point<Pixels> {
        let below = self
            .place
            .map_or(px(0.0), |place| place.below_the_top_of_the_page);
        let page = self.scroll.bounds();

        point(page.left(), page.top() + self.scroll.offset().y + below)
    }

    pub fn is_narrower_than(&self, width: f32) -> bool {
        self.width().is_some_and(|measured| measured < px(width))
    }

    pub fn sight(&self, row: f32) -> InSight {
        let row = f64::from(row);

        match self.place {
            Some(place) => InSight {
                row,
                above: f64::from(f32::from(
                    -self.scroll.offset().y - place.below_the_top_of_the_page,
                )),
                height: f64::from(f32::from(self.scroll.bounds().size.height)),
            },

            None => InSight {
                row,
                above: 0.0,
                height: HEIGHT_BEFORE_IT_IS_MEASURED,
            },
        }
    }

    pub fn bring_into_sight(&self, row: f32, index: usize) {
        let sight = self.sight(row);

        if index == 0 && self.shows_the_first_at_the_top_of_the_page(row) {
            self.scroll.set_offset(Point::default());
            return;
        }

        if let Some(above) = sight.above_to_show(index) {
            let further = pixels(above - sight.above);
            let offset = self.scroll.offset();

            self.scroll.set_offset(point(offset.x, offset.y - further));
        }
    }

    pub fn pull(&self, held_at: Pixels) -> bool {
        let page = self.scroll.bounds();
        let before = self.scroll.offset();

        let by = pull_at_an_edge(
            f64::from(f32::from(held_at)),
            f64::from(f32::from(page.top())),
            f64::from(f32::from(page.bottom())),
        );
        let lowest = -self.scroll.max_offset().y;

        let after = (before.y - pixels(by)).clamp(lowest.min(px(0.0)), px(0.0));

        self.scroll.set_offset(point(before.x, after));
        after != before.y
    }

    fn shows_the_first_at_the_top_of_the_page(&self, row: f32) -> bool {
        self.place.is_some_and(|place| {
            place.below_the_top_of_the_page + px(row) <= self.scroll.bounds().size.height
        })
    }

    pub fn measuring<V: 'static>(
        cx: &Context<V>,
        viewport_of: fn(&mut V) -> &mut Self,
    ) -> impl IntoElement + use<V> {
        let list = cx.weak_entity();

        canvas(
            move |bounds, window, cx| {
                let list = list.clone();

                window.defer(cx, move |_, cx| {
                    let _the_list_may_be_gone = list.update(cx, |list, cx| {
                        if viewport_of(list).measured(bounds) {
                            cx.notify();
                        }
                    });
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn measured(&mut self, list: Bounds<Pixels>) -> bool {
        let place = Some(Place {
            below_the_top_of_the_page: list.top()
                - self.scroll.bounds().top()
                - self.scroll.offset().y,
            width: list.size.width,
        });
        let has_moved = self.place != place;

        self.place = place;
        has_moved
    }
}

#[allow(clippy::cast_possible_truncation)]
pub fn pixels(length: f64) -> Pixels {
    px(length as f32)
}

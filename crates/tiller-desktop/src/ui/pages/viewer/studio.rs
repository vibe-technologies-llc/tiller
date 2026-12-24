use std::{
    sync::{Arc, Weak},
    time::{Duration, Instant},
};

use gpui::{Context, ImageFrame, RenderImage, Task};
use tiller_client::{Easel, Painting, PaintingDue, ViewerScene};

pub struct Studio {
    easel: Easel,
    hung: Option<Arc<RenderImage>>,
    taken_down: Vec<Arc<RenderImage>>,
    former: Option<Painting>,
    under_way: Option<UnderWay>,
    nap: Option<Task<()>>,
    opened: Instant,
}

struct UnderWay {
    scene: ViewerScene,
    is_quick: bool,
    _is_wanted: Arc<()>,
    _painting: Task<()>,
}

struct Painted {
    painting: Painting,
    picture: Option<Arc<RenderImage>>,
}

pub trait HasAStudio: Sized + 'static {
    fn studio(&mut self) -> &mut Studio;
}

impl Studio {
    pub fn opened(now: Instant) -> Self {
        Self {
            easel: Easel::default(),
            hung: None,
            taken_down: Vec::new(),
            former: None,
            under_way: None,
            nap: None,
            opened: now,
        }
    }

    pub fn hung(&self) -> Option<Arc<RenderImage>> {
        self.hung.clone()
    }

    pub fn clear_away(&mut self) -> Vec<Arc<RenderImage>> {
        std::mem::take(&mut self.taken_down)
    }

    pub fn empty(&mut self) -> Vec<Arc<RenderImage>> {
        self.taken_down.extend(self.hung.take());
        self.clear_away()
    }

    pub fn put_up<V: HasAStudio>(&mut self, scene: Option<ViewerScene>, cx: &mut Context<V>) {
        let now = self.age(cx);

        if scene.is_none() {
            self.taken_down.extend(self.hung.take());
            self.former = None;
        }

        if self.easel.put_up(scene, now) {
            self.go_on(cx);
        }
    }

    fn age<V>(&self, cx: &Context<V>) -> Duration {
        cx.background_executor().now().duration_since(self.opened)
    }

    fn go_on<V: HasAStudio>(&mut self, cx: &mut Context<V>) {
        self.under_way
            .take_if(|work| self.easel.is_to_be_dropped(&work.scene, work.is_quick));

        if self.under_way.is_some() {
            return;
        }

        let now = self.age(cx);

        self.nap = None;

        match self.easel.due(now) {
            PaintingDue::Nothing => {}
            PaintingDue::Quick(scene) => self.paint(scene, true, cx),
            PaintingDue::Whole(scene) => self.paint(scene, false, cx),

            PaintingDue::At(moment) => {
                let resting = cx.background_executor().timer(moment.saturating_sub(now));

                self.nap = Some(cx.spawn(async move |this, cx| {
                    resting.await;

                    let _the_picture_may_be_gone =
                        this.update(cx, |view, cx| view.studio().go_on(cx));
                }));
            }
        }
    }

    fn paint<V: HasAStudio>(&mut self, scene: ViewerScene, is_quick: bool, cx: &mut Context<V>) {
        let is_wanted = Arc::new(());
        let still_wanted = Arc::downgrade(&is_wanted);
        let former = self.former.take_if(|_| !is_quick);
        let shown = scene.clone();

        let painting = cx.background_executor().spawn(async move {
            Painted::while_wanted(Painting::of(shown, is_quick, former), &still_wanted)
        });

        let hanging = cx.spawn(async move |this, cx| {
            if let Some(painted) = painting.await {
                let _the_picture_may_be_gone =
                    this.update(cx, |view, cx| view.studio().hang(painted, is_quick, cx));
            }
        });

        self.under_way = Some(UnderWay {
            scene,
            is_quick,
            _is_wanted: is_wanted,
            _painting: hanging,
        });
    }

    fn hang<V: HasAStudio>(&mut self, painted: Painted, is_quick: bool, cx: &mut Context<V>) {
        let Painted { painting, picture } = painted;

        if picture.is_some() {
            self.taken_down.extend(self.hung.take());
            self.hung = picture;
        }

        self.easel.shows(painting.scene().clone(), is_quick);

        if !is_quick {
            self.former = Some(painting);
        }

        self.under_way = None;
        self.go_on(cx);
        cx.notify();
    }
}

impl Painted {
    fn while_wanted(mut painting: Painting, still_wanted: &Weak<()>) -> Option<Self> {
        while !painting.go_on() {
            if still_wanted.strong_count() == 0 {
                return None;
            }
        }

        let [width, height] = painting.size();
        let pixels = painting.pixels_blue_first();

        let picture = ImageFrame::from_bgra(width, height, pixels, Duration::ZERO)
            .ok()
            .map(|frame| Arc::new(RenderImage::from_frames([frame])));

        Some(Self { painting, picture })
    }
}

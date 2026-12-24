use std::{
    io,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

use parking_lot::{Condvar, Mutex};
use tiller_client::{Easel, PaintedArea, Painting, PaintingDue, ViewerInks, ViewerScene};

use super::core::Core;
use crate::ShownViewerPicture;

const THREAD_NAME: &str = "tiller-painter";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureWish {
    pub area: PaintedArea,
    pub density: f64,
    pub inks: ViewerInks,
}

#[derive(Default)]
pub struct Painter {
    desk: Mutex<PainterDesk>,
    changes: AtomicU64,
}

#[derive(Default)]
struct PainterDesk {
    wish: Option<PictureWish>,
    run: Option<Run>,
    is_gone: bool,
}

struct Run {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    stirred: Condvar,
}

#[derive(Default)]
struct State {
    is_over: bool,
    is_stirred: bool,
    picture: Option<ShownViewerPicture>,
}

#[derive(Clone, Copy, PartialEq)]
enum Heard {
    Nothing,
    AStir,
    TheEnd,
}

impl Painter {
    pub fn wish_for(&self, wish: PictureWish) {
        self.desk.lock().wish = Some(wish);
    }

    pub fn wish(&self) -> Option<PictureWish> {
        self.desk.lock().wish
    }

    pub fn stir(&self, core: &Arc<Core>) -> Result<(), io::Error> {
        let mut desk = self.desk.lock();

        if desk.is_gone || desk.wish.is_none() {
            return Ok(());
        }

        if let Some(run) = desk.run.as_ref().filter(|run| !run.thread.is_finished()) {
            run.shared.stir();
            return Ok(());
        }

        let shared = Arc::new(Shared::default());
        let (core, painted_into) = (Arc::clone(core), Arc::clone(&shared));

        let thread = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || paint_on(&core, &painted_into))?;

        desk.run = Some(Run { shared, thread });
        Ok(())
    }

    pub fn picture(&self) -> Option<ShownViewerPicture> {
        let desk = self.desk.lock();

        desk.run.as_ref()?.shared.state.lock().picture.clone()
    }

    pub fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    pub fn end_the_thread(&self) {
        let ended = self.take_the_run(&mut self.desk.lock());

        drop(ended);
    }

    pub fn let_go_and_wait(&self) {
        let ended = {
            let mut desk = self.desk.lock();

            desk.wish = None;
            self.take_the_run(&mut desk)
        };

        if let Some(run) = ended {
            let _a_panic_has_been_printed = run.thread.join();
        }
    }

    pub fn be_gone(&self) {
        let mut desk = self.desk.lock();

        desk.is_gone = true;
        desk.wish = None;

        drop(self.take_the_run(&mut desk));
    }

    fn take_the_run(&self, desk: &mut PainterDesk) -> Option<Run> {
        let run = desk.run.take()?;
        let had_a_picture = run.shared.end();

        if had_a_picture {
            self.changed();
        }

        Some(run)
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::Release);
    }
}

impl Shared {
    fn stir(&self) {
        self.state.lock().is_stirred = true;
        self.stirred.notify_all();
    }

    fn end(&self) -> bool {
        let mut state = self.state.lock();

        state.is_over = true;

        let had_a_picture = state.picture.take().is_some();

        drop(state);

        self.stirred.notify_all();
        had_a_picture
    }

    fn heard(&self) -> Heard {
        let mut state = self.state.lock();

        if state.is_over {
            return Heard::TheEnd;
        }

        if std::mem::take(&mut state.is_stirred) {
            Heard::AStir
        } else {
            Heard::Nothing
        }
    }

    fn wait(&self, until: Option<Instant>) -> bool {
        let mut state = self.state.lock();

        loop {
            if state.is_over {
                return false;
            }

            let is_due = until.is_some_and(|moment| moment <= Instant::now());

            if std::mem::take(&mut state.is_stirred) || is_due {
                return true;
            }

            match until {
                Some(moment) => {
                    self.stirred.wait_until(&mut state, moment);
                }

                None => self.stirred.wait(&mut state),
            }
        }
    }

    fn hang(&self, picture: Option<ShownViewerPicture>) -> bool {
        let mut state = self.state.lock();

        if state.is_over || (state.picture.is_none() && picture.is_none()) {
            return false;
        }

        state.picture = picture;
        true
    }
}

fn paint_on(core: &Core, shared: &Shared) {
    let began = Instant::now();
    let mut easel = Easel::default();
    let mut former = None;
    let mut wake_at = Some(began);

    while shared.wait(wake_at) {
        if !put_up(core, &mut easel, began) {
            easel = Easel::default();
            former = None;
            tell(core, shared.hang(None));
        }

        wake_at = match easel.due(began.elapsed()) {
            PaintingDue::Nothing => None,
            PaintingDue::At(moment) => Some(began + moment),

            PaintingDue::Quick(scene) => {
                paint(core, shared, &mut easel, began, scene, true, &mut former);
                Some(Instant::now())
            }

            PaintingDue::Whole(scene) => {
                paint(core, shared, &mut easel, began, scene, false, &mut former);
                Some(Instant::now())
            }
        };
    }
}

fn paint(
    core: &Core,
    shared: &Shared,
    easel: &mut Easel,
    began: Instant,
    scene: ViewerScene,
    is_quick: bool,
    former: &mut Option<Painting>,
) {
    let former_ground = former.take_if(|_| !is_quick);
    let mut painting = Painting::of(scene.clone(), is_quick, former_ground);

    while !painting.go_on() {
        match shared.heard() {
            Heard::Nothing => {}
            Heard::TheEnd => return,

            Heard::AStir => {
                put_up(core, easel, began);

                if easel.is_to_be_dropped(&scene, is_quick) {
                    return;
                }
            }
        }
    }

    let [width, height] = painting.size();

    let picture = ShownViewerPicture {
        width,
        height,
        pixels: painting.pixels().to_vec(),
        is_whole: !is_quick,
    };

    tell(core, shared.hang(Some(picture)));
    easel.shows(painting.scene().clone(), is_quick);

    if !is_quick {
        *former = Some(painting);
    }
}

fn put_up(core: &Core, easel: &mut Easel, began: Instant) -> bool {
    let scene = core.painter.wish().and_then(|wish| {
        let desk = core.viewer.lock();

        desk.viewer
            .is_open_as_named()
            .then(|| desk.viewer.scene(wish.inks, wish.area, wish.density))
            .flatten()
    });
    let is_there = scene.is_some();

    easel.put_up(scene, began.elapsed());
    is_there
}

fn tell(core: &Core, has_changed: bool) {
    if has_changed {
        core.painter.changed();
        core.bell.nudge();
    }
}

use std::{fs, path::PathBuf, rc::Rc, time::Duration};

use gpui::{
    App, Div, DragMoveEvent, ExternalPaths, Global, HitboxBehavior, IntoElement, KeystrokeEvent,
    MouseMoveEvent, Task, Window, canvas, prelude::*,
};
use tiller_client::{Arrivals, DropWords, FilePath, Page};

use crate::ui::{keys, pages::Dragged};

const OPENS_AFTER: Duration = Duration::from_millis(800);
const LANDING_IS_SHOWN: Duration = Duration::from_millis(1400);

#[derive(Clone)]
pub enum Held {
    Items(Rc<Vec<FilePath>>),
    Arrivals(Arriving),
}

#[derive(Clone)]
pub struct Arriving {
    paths: Rc<Vec<PathBuf>>,
    pub known: Option<Arrivals>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Folder(FilePath),
    Page,
    Link(Page),
    Row,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Takes,
    Refuses,
}

#[derive(Default)]
struct InHand {
    held: Option<Held>,
    aim: Option<(Target, DropWords)>,
    dwelt_on: Option<Target>,
    dwelling: Option<Task<()>>,
    looking: Option<Task<()>>,
    landed: Option<(Target, Task<()>)>,
}

impl Global for InHand {}

type Open = Rc<dyn Fn(&mut Window, &mut App)>;

impl Arriving {
    pub fn names(&self) -> Vec<String> {
        self.paths
            .iter()
            .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
            .collect()
    }

    pub fn in_words(&self) -> String {
        self.known.map_or_else(
            || tiller_client::format::counted(self.paths.len(), "file"),
            Arrivals::in_words,
        )
    }
}

pub fn take(items: Rc<Vec<FilePath>>, cx: &mut App) {
    let_go(cx);
    cx.default_global::<InHand>().held = Some(Held::Items(items));
}

pub fn held(cx: &App) -> Option<Held> {
    cx.try_global::<InHand>()
        .filter(|_| cx.has_active_drag())?
        .held
        .clone()
}

pub fn holds_item(path: &FilePath, cx: &App) -> bool {
    matches!(held(cx), Some(Held::Items(items)) if items.contains(path))
}

pub fn says(cx: &App) -> Option<DropWords> {
    let hand = cx.try_global::<InHand>()?;

    hand.aim.as_ref().map(|(_, says)| says.clone())
}

pub fn is_about_to_open(cx: &App) -> bool {
    cx.try_global::<InHand>()
        .is_some_and(|hand| hand.dwelling.is_some())
}

pub fn verdict_on(target: &Target, cx: &App) -> Option<Verdict> {
    let hand = cx.try_global::<InHand>().filter(|_| cx.has_active_drag())?;
    let (_, says) = hand.aim.as_ref().filter(|(aimed, _)| aimed == target)?;

    Some(if says.is_refused {
        Verdict::Refuses
    } else {
        Verdict::Takes
    })
}

pub fn has_landed_on(target: &Target, cx: &App) -> bool {
    cx.try_global::<InHand>()
        .and_then(|hand| hand.landed.as_ref())
        .is_some_and(|(landed, _)| landed == target)
}

pub fn land_on(target: Target, cx: &mut App) {
    let fading = cx.spawn(async move |cx| {
        cx.background_executor().timer(LANDING_IS_SHOWN).await;
        cx.update(|cx| {
            cx.default_global::<InHand>().landed = None;
            cx.refresh_windows();
        });
    });

    cx.default_global::<InHand>().landed = Some((target, fading));
    cx.refresh_windows();
}

pub fn aim_at(target: Target, says: DropWords, cx: &mut App) {
    cx.default_global::<InHand>().aim = Some((target, says));
}

pub fn follows_what_is_held(frame: Div) -> Div {
    frame
        .on_drag_move(|_: &DragMoveEvent<Dragged>, _, cx| aim_at_nothing(cx))
        .on_drag_move(|event: &DragMoveEvent<ExternalPaths>, _, cx| {
            let paths = event.drag(cx).paths().to_vec();

            aim_at_nothing(cx);
            hold_what_arrives(paths, cx);
        })
        .child(
            canvas(
                |_, _, _| {},
                |_, (), window, _| {
                    window.on_mouse_event(|_: &MouseMoveEvent, phase, _, cx| {
                        if phase.bubble() && cx.has_active_drag() {
                            stop_dwelling_on_nothing(cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0(),
        )
}

fn aim_at_nothing(cx: &mut App) {
    cx.default_global::<InHand>().aim = None;
}

fn stop_dwelling_on_nothing(cx: &mut App) {
    let hand = cx.default_global::<InHand>();

    if hand.aim.is_none() {
        hand.dwelt_on = None;
        hand.dwelling = None;
    }
}

pub fn let_go(cx: &mut App) {
    let hand = cx.default_global::<InHand>();

    hand.held = None;
    hand.aim = None;
    hand.dwelt_on = None;
    hand.dwelling = None;
    hand.looking = None;
}

pub fn let_go_at_escape(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) {
    if keys::is_the_way_out(&event.keystroke) && cx.stop_active_drag(window) {
        let_go(cx);
        window.refresh();
        cx.stop_propagation();
    }
}

fn hold_what_arrives(paths: Vec<PathBuf>, cx: &mut App) {
    let hand = cx.default_global::<InHand>();

    if let Some(Held::Arrivals(arriving)) = &hand.held
        && *arriving.paths == paths
    {
        return;
    }

    let paths = Rc::new(paths);

    hand.held = Some(Held::Arrivals(Arriving {
        paths: Rc::clone(&paths),
        known: None,
    }));

    let looking = cx.background_executor().spawn({
        let paths = paths.to_vec();

        async move { counted(&paths) }
    });

    let looking = cx.spawn(async move |cx| {
        let known = looking.await;

        cx.update(|cx| {
            if let Some(Held::Arrivals(arriving)) = &mut cx.default_global::<InHand>().held {
                arriving.known = Some(known);
            }

            cx.refresh_windows();
        });
    });

    cx.default_global::<InHand>().looking = Some(looking);
}

fn counted(paths: &[PathBuf]) -> Arrivals {
    let mut arrivals = Arrivals::default();

    for path in paths {
        match fs::metadata(path) {
            Ok(about) if about.is_dir() => arrivals.folders += 1,

            about => {
                arrivals.files += 1;
                arrivals.size = arrivals
                    .size
                    .saturating_add(about.map_or(0, |about| about.len()));
            }
        }
    }

    arrivals
}

pub fn takes_aim(
    target: Target,
    judge: impl Fn(&Held, &App) -> Option<DropWords> + 'static,
    open: Option<Open>,
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.is_hovered(window) {
                    return;
                }

                let Some(says) = held(cx).and_then(|held| judge(&held, cx)) else {
                    return;
                };
                let may_open = open.clone().filter(|_| !says.is_refused);

                aim_at(target.clone(), says, cx);
                dwell_on(target.clone(), may_open, window, cx);
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn dwell_on(target: Target, open: Option<Open>, window: &Window, cx: &mut App) {
    if cx.default_global::<InHand>().dwelt_on.as_ref() == Some(&target) {
        return;
    }

    let dwelling = open.map(|open| {
        let target = target.clone();

        window.spawn(cx, async move |cx| {
            cx.background_executor().timer(OPENS_AFTER).await;

            let _the_window_may_be_gone = cx.update(|window, cx| {
                let is_still_there = verdict_on(&target, cx).is_some();
                let ended = cx.default_global::<InHand>().dwelling.take();

                if is_still_there {
                    open(window, cx);
                    window.refresh();
                }

                if let Some(ended) = ended {
                    ended.detach();
                }
            });
        })
    });
    let hand = cx.default_global::<InHand>();

    hand.dwelt_on = Some(target);
    hand.dwelling = dwelling;
}

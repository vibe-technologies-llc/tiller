use gpui::{
    AnyWindowHandle, App, AppContext as _, Bounds, Entity, Global, QuitMode, TitlebarOptions,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions, px, size,
};
use tiller_tray::Bus;

use crate::{
    assistant::{Assistant, Unasked},
    desk::{Departure, Desk},
    herald::Herald,
    instance::{Knock, Knocks},
    ui::{SMALLEST, Shell, Shown, USUAL},
};

const APP_ID: &str = "tiller";

pub struct TheWindow {
    desk: Entity<Desk>,
    assistant: Entity<Assistant>,
    herald: Entity<Herald>,
    decorations: WindowDecorations,
    state: State,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum State {
    Closed,
    Opening,
    Open(AnyWindowHandle),
}

impl Global for TheWindow {}

impl TheWindow {
    pub fn open(
        desk: Entity<Desk>,
        shown: Shown,
        decorations: WindowDecorations,
        bus: Option<Bus>,
        cx: &mut App,
    ) {
        Self::begin(desk, decorations, bus, cx);
        open(shown, cx);
    }

    pub fn start_in_the_tray(
        desk: Entity<Desk>,
        shown: Shown,
        decorations: WindowDecorations,
        bus: Option<Bus>,
        cx: &mut App,
    ) {
        let herald = Self::begin(desk, decorations, bus, cx);

        if herald.update(cx, Herald::wait_for_a_tray) {
            return;
        }

        open(shown, cx);
    }

    fn begin(
        desk: Entity<Desk>,
        decorations: WindowDecorations,
        bus: Option<Bus>,
        cx: &mut App,
    ) -> Entity<Herald> {
        let assistant = cx.new(|cx| Assistant::new(desk.clone(), cx));
        let herald = cx.new(|cx| Herald::new(desk.clone(), bus, cx));

        cx.subscribe(&assistant, {
            let herald = herald.clone();

            move |_, Unasked { printer }, cx| {
                herald.update(cx, |herald, cx| {
                    herald.an_assistant_found_nobody(printer, cx);
                });
            }
        })
        .detach();
        cx.set_global(Self {
            desk,
            assistant,
            herald: herald.clone(),
            decorations,
            state: State::Closed,
        });
        cx.set_app_identity(APP_ID, APP_ID);
        cx.set_quit_mode(QuitMode::Explicit);
        cx.on_system_notification_response({
            let herald = herald.clone();

            move |response, cx| {
                herald.update(cx, |herald, cx| {
                    herald.a_notice_was_pressed(&response.tag, cx);
                });
            }
        });
        cx.on_window_closed(|cx, _| Self::was_closed(cx)).detach();
        herald
    }

    fn was_closed(cx: &mut App) {
        let kept = cx.global::<Self>();
        let herald = kept.herald.clone();
        let is_about_to_open = kept.state == State::Opening;

        if !cx.windows().is_empty() || is_about_to_open || cfg!(target_os = "macos") {
            return;
        }

        if herald.read(cx).stays_without_a_window(cx) {
            herald.update(cx, Herald::the_window_is_gone);
        } else {
            cx.quit();
        }
    }

    pub fn show(cx: &mut App) {
        let Some(kept) = cx.try_global::<Self>() else {
            return;
        };
        let (state, page) = (kept.state, kept.desk.read(cx).page());

        match state {
            State::Opening => {}

            State::Open(window) if cx.windows().contains(&window) => {
                let _it_may_be_closing = window.update(cx, |_, window, _| window.activate_window());

                cx.activate(true);
            }

            State::Open(_) | State::Closed => open(Shown::Page(page), cx),
        }
    }

    #[cfg(test)]
    pub fn assistant(cx: &App) -> Entity<Assistant> {
        cx.global::<Self>().assistant.clone()
    }

    pub fn quit(cx: &mut App) {
        let desk = cx.try_global::<Self>().map(|kept| kept.desk.clone());
        let may_quit = desk
            .is_none_or(|desk| desk.update(cx, |desk, cx| desk.lets_go(Departure::Quitting, cx)));

        if may_quit {
            cx.quit();
        } else {
            Self::show(cx);
        }
    }

    pub fn answer(knocks: Knocks, cx: &App) {
        cx.spawn(async move |cx| {
            while let Some(knock) = knocks.next().await {
                match knock {
                    Knock::Raise(knock) => {
                        cx.update(|cx| {
                            if let Some(page) = knock.page {
                                let desk = cx.global::<Self>().desk.clone();

                                desk.update(cx, |desk, cx| desk.open_page(page, cx));
                            }

                            Self::show(cx);
                        });
                        knock.answer();
                    }

                    Knock::Stay(knock) => {
                        cx.update(|_| {});
                        knock.answer();
                    }

                    Knock::Assistant(visitor) => {
                        cx.update(|cx| {
                            let assistant = cx.global::<Self>().assistant.clone();

                            assistant.update(cx, |assistant, cx| assistant.welcome(visitor, cx));
                        });
                    }
                }
            }
        })
        .detach();
    }
}

fn open(shown: Shown, cx: &mut App) {
    let kept = cx.global_mut::<TheWindow>();
    let (desk, assistant) = (kept.desk.clone(), kept.assistant.clone());
    let decorations = kept.decorations;

    kept.state = State::Opening;

    let options = WindowOptions {
        window_bounds: Some(remembered_bounds(&desk, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_ID.into()),
            ..Default::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        window_min_size: Some(SMALLEST),
        window_decorations: Some(decorations),
        window_background: if decorations == WindowDecorations::Client {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Opaque
        },
        ..Default::default()
    };
    let opening = cx.open_window(options, move |window, cx| {
        cx.new(|cx| Shell::new(desk, assistant, shown, window, cx))
    });

    cx.spawn(async move |cx| {
        let opened = opening.await;

        cx.update(|cx| match opened {
            Ok(window) => {
                cx.global_mut::<TheWindow>().state = State::Open(window.into());
                cx.activate(true);
            }

            Err(error) => {
                eprintln!("tiller: the window could not be opened: {error:#}");
                cx.quit();
            }
        });
    })
    .detach();
}

fn remembered_bounds(desk: &Entity<Desk>, cx: &App) -> WindowBounds {
    let Some(remembered) = desk.read(cx).window() else {
        return WindowBounds::Windowed(Bounds::centered(None, USUAL, cx));
    };
    let at_least = |length: f32, smallest: gpui::Pixels| px(length).max(smallest);

    let bounds = Bounds::centered(
        None,
        size(
            at_least(remembered.width, SMALLEST.width),
            at_least(remembered.height, SMALLEST.height),
        ),
        cx,
    );

    if remembered.is_maximised {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        rc::Rc,
        thread,
        time::{Duration, Instant},
    };

    use gpui::{TestAppContext, TestBackgroundExecutorExt as _, VisualTestContext};
    use tempfile::TempDir;
    use tiller_client::Page;

    use super::*;
    use crate::{
        instance::{Arrival, Claim, Timing, claim},
        memory::Memory,
        test_folder,
        ui::prepare,
        vault::pretend::Pretend,
    };

    const PATIENCE: Duration = Duration::from_secs(5);
    const BETWEEN_LOOKS: Duration = Duration::from_millis(2);

    fn start(folder: &TempDir, cx: &mut TestAppContext) -> Entity<Desk> {
        let settings = folder.path().join("desktop.toml");
        let claimed = claim(folder.path(), Arrival::Raise(None), Timing::USUAL).unwrap();
        let Claim::Ours(door) = claimed else {
            panic!("somebody else has the folder");
        };

        cx.executor().allow_parking();

        let desk = cx.update(|cx| {
            prepare(cx);

            let desk =
                cx.new(|cx| Desk::new(Memory::open(Ok(settings)), Rc::new(Pretend::default()), cx));

            TheWindow::open(
                desk.clone(),
                Shown::Page(Page::Dashboard),
                WindowDecorations::Server,
                None,
                cx,
            );
            TheWindow::answer(door.open(), cx);
            desk
        });

        cx.run_until_parked();
        desk
    }

    fn start_again(folder: &TempDir, arrival: Arrival, cx: &mut TestAppContext) {
        let folder = folder.path().to_owned();
        let second = thread::spawn(move || claim(&folder, arrival, Timing::USUAL));
        let given_up_at = Instant::now() + PATIENCE;

        while !second.is_finished() {
            assert!(Instant::now() < given_up_at, "the second start still waits");

            cx.run_until_parked();
            thread::sleep(BETWEEN_LOOKS);
        }

        assert!(matches!(second.join().unwrap(), Ok(Claim::AlreadyOpen)));
    }

    #[gpui::test]
    fn a_second_start_raises_the_window_and_turns_to_its_page(cx: &mut TestAppContext) {
        let folder = test_folder::that_outlives_the_app(cx);
        let desk = start(&folder, cx);

        let window = cx.windows()[0];

        VisualTestContext::from_window(window, cx).deactivate_window();

        assert_eq!(cx.update(|cx| cx.active_window()), None);

        start_again(&folder, Arrival::Raise(Some(Page::Files)), cx);

        assert_eq!(cx.windows(), [window]);
        assert_eq!(cx.update(|cx| cx.active_window()), Some(window));
        assert_eq!(cx.read(|cx| desk.read(cx).page()), Page::Files);
    }

    #[gpui::test]
    fn a_second_start_in_the_tray_leaves_the_window_as_it_is(cx: &mut TestAppContext) {
        let folder = test_folder::that_outlives_the_app(cx);
        let desk = start(&folder, cx);

        let window = cx.windows()[0];

        VisualTestContext::from_window(window, cx).deactivate_window();

        assert_eq!(cx.update(|cx| cx.active_window()), None);

        start_again(&folder, Arrival::InTheTray, cx);

        assert_eq!(cx.windows(), [window]);
        assert_eq!(cx.update(|cx| cx.active_window()), None);
        assert_eq!(cx.read(|cx| desk.read(cx).page()), Page::Dashboard);

        window
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();

        assert_eq!(cx.windows(), []);

        start_again(&folder, Arrival::InTheTray, cx);

        assert_eq!(cx.windows(), []);
    }

    #[gpui::test]
    fn a_closed_window_comes_back_once_on_the_page_it_was_left_on(cx: &mut TestAppContext) {
        let folder = test_folder::that_outlives_the_app(cx);
        let desk = start(&folder, cx);

        let window = cx.windows()[0];

        desk.update(cx, |desk, cx| desk.open_page(Page::Console, cx));
        window
            .update(cx, |_, window, _| window.remove_window())
            .unwrap();
        cx.run_until_parked();

        assert_eq!(cx.windows(), []);

        cx.update(|cx| {
            TheWindow::show(cx);
            TheWindow::show(cx);
        });
        cx.run_until_parked();

        assert_eq!(cx.windows().len(), 1);
        assert_ne!(cx.windows(), [window]);
        assert_eq!(cx.read(|cx| desk.read(cx).page()), Page::Console);
    }
}

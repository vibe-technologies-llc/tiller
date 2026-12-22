mod assets;
mod checking;
mod clock;
mod connection;
mod desk;
mod error;
mod folders;
mod memory;
mod preferences;
mod ui;

use std::{error::Error as _, process::ExitCode};

use clap::Parser;
use gpui::{
    App, AppContext as _, Bounds, Entity, TitlebarOptions, WindowBounds, WindowDecorations,
    WindowOptions, px, size,
};
use tiller_client::Page;

use crate::{
    assets::Assets,
    desk::Desk,
    error::DesktopError,
    folders::settings_file,
    memory::Memory,
    ui::{Quit, SMALLEST, Shell, Shown, USUAL},
};

const APP_ID: &str = "tiller";
const PARTS: &str = "parts";

#[derive(Debug, Parser)]
#[command(name = "tiller", version, about = "Controls Klipper printers")]
struct Arguments {
    #[arg(long, help = "The page to open, instead of the last one")]
    page: Option<String>,
    #[arg(long, hide = true)]
    own_decorations: bool,
}

fn main() -> ExitCode {
    match start(&Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("tiller: {error}");

            let mut cause = error.source();

            while let Some(reason) = cause {
                eprintln!("  because {reason}");
                cause = reason.source();
            }

            ExitCode::FAILURE
        }
    }
}

fn start(arguments: &Arguments) -> Result<(), DesktopError> {
    let asked = arguments.page.as_deref().map(page_named).transpose()?;
    let decorations = if arguments.own_decorations {
        WindowDecorations::Client
    } else {
        WindowDecorations::Server
    };

    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            ui::prepare(cx);

            let desk = cx.new(|cx| Desk::new(Memory::open(settings_file()), cx));

            if let Some(Shown::Page(page)) = asked {
                desk.update(cx, |desk, cx| desk.open_page(page, cx));
            }

            let shown = asked.unwrap_or_else(|| Shown::Page(desk.read(cx).page()));

            cx.on_action(|_: &Quit, cx| cx.quit());
            open(&desk, shown, decorations, cx);
        });

    Ok(())
}

fn page_named(name: &str) -> Result<Shown, DesktopError> {
    if name == PARTS {
        return Ok(Shown::Parts);
    }

    Page::from_slug(name)
        .map(Shown::Page)
        .ok_or_else(|| DesktopError::UnknownPage(name.to_owned()))
}

fn open(desk: &Entity<Desk>, shown: Shown, decorations: WindowDecorations, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(remembered_bounds(desk, cx)),
        titlebar: Some(TitlebarOptions {
            title: Some(APP_ID.into()),
            ..Default::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        window_min_size: Some(SMALLEST),
        window_decorations: Some(decorations),
        ..Default::default()
    };

    let desk = desk.clone();
    let opening = cx.open_window(options, move |window, cx| {
        cx.new(|cx| Shell::new(desk, shown, window, cx))
    });

    cx.spawn(async move |cx| match opening.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => eprintln!("tiller: the window could not be opened: {error:#}"),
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

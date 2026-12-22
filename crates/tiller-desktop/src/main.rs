mod error;
mod ui;

use std::{error::Error as _, process::ExitCode};

use clap::Parser;
use gpui::{
    App, AppContext as _, Bounds, KeyBinding, TitlebarOptions, WindowBounds, WindowOptions,
    actions, px, size,
};
use tiller_client::Page;

use crate::{error::DesktopError, ui::Shell};

const APP_ID: &str = "tiller";

actions!(tiller, [Quit]);

#[derive(Debug, Parser)]
#[command(name = "tiller", version, about = "Controls Klipper printers")]
struct Arguments {
    #[arg(long, default_value = "dashboard")]
    page: String,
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
    let page = Page::from_slug(&arguments.page)
        .ok_or_else(|| DesktopError::UnknownPage(arguments.page.clone()))?;

    gpui_platform::application().run(move |cx| {
        if let Err(error) = ui::load_fonts(cx) {
            eprintln!("tiller: the bundled fonts could not be loaded: {error:#}");
        }

        cx.bind_keys([KeyBinding::new("ctrl-q", Quit, None)]);
        cx.on_action(|_: &Quit, cx| cx.quit());

        open(page, cx);
    });

    Ok(())
}

fn open(page: Page, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(1280.0), px(820.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("tiller".into()),
            ..Default::default()
        }),
        app_id: Some(APP_ID.to_owned()),
        window_min_size: Some(size(px(720.0), px(480.0))),
        ..Default::default()
    };

    let opening = cx.open_window(options, move |_, cx| cx.new(|_| Shell::new(page)));

    cx.spawn(async move |cx| match opening.await {
        Ok(_) => cx.update(|cx| cx.activate(true)),
        Err(error) => eprintln!("tiller: the window could not be opened: {error:#}"),
    })
    .detach();
}

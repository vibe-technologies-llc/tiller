mod assets;
mod checking;
mod clock;
mod connection;
mod desk;
mod error;
mod folders;
mod instance;
mod memory;
mod preferences;
mod ui;
mod window;

use std::{
    error::Error as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::Parser;
use gpui::{AppContext as _, WindowDecorations};
use tiller_client::Page;

use crate::{
    assets::Assets,
    desk::Desk,
    error::DesktopError,
    folders::settings_file,
    instance::{Claim, Door, Timing, claim},
    memory::Memory,
    ui::{Quit, Shown},
    window::TheWindow,
};

const PARTS: &str = "parts";

#[derive(Debug, Parser)]
#[command(name = "tiller", version, about = "Controls Klipper printers")]
struct Arguments {
    #[arg(long, help = "The page to open, instead of the last one")]
    page: Option<String>,
    #[arg(long, hide = true)]
    own_decorations: bool,
}

enum Place {
    Ours(Option<Door>),
    Taken,
}

fn main() -> ExitCode {
    match start(&Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            tell(&error);
            ExitCode::FAILURE
        }
    }
}

fn tell(error: &DesktopError) {
    eprintln!("tiller: {error}");

    let mut cause = error.source();

    while let Some(reason) = cause {
        eprintln!("  because {reason}");
        cause = reason.source();
    }
}

fn start(arguments: &Arguments) -> Result<(), DesktopError> {
    let asked = arguments.page.as_deref().map(page_named).transpose()?;
    let decorations = if arguments.own_decorations {
        WindowDecorations::Client
    } else {
        WindowDecorations::Server
    };
    let settings = settings_file();

    let Place::Ours(door) = find_a_place(&settings, asked) else {
        return Ok(());
    };

    let application = gpui_platform::application().with_assets(Assets);

    application.on_reopen(TheWindow::show);
    application.run(move |cx| {
        ui::prepare(cx);

        let desk = cx.new(|cx| Desk::new(Memory::open(settings), cx));

        if let Some(Shown::Page(page)) = asked {
            desk.update(cx, |desk, cx| desk.open_page(page, cx));
        }

        let shown = asked.unwrap_or_else(|| Shown::Page(desk.read(cx).page()));

        cx.on_action(|_: &Quit, cx| cx.quit());
        TheWindow::open(desk, shown, decorations, cx);

        if let Some(door) = door {
            TheWindow::answer(door.open(), cx);
        }
    });

    Ok(())
}

fn find_a_place(settings: &Result<PathBuf, DesktopError>, asked: Option<Shown>) -> Place {
    let Some(folder) = settings.as_deref().ok().and_then(Path::parent) else {
        return Place::Ours(None);
    };
    let page = match asked {
        Some(Shown::Page(page)) => Some(page),
        Some(Shown::Parts) | None => None,
    };

    match claim(folder, page, Timing::USUAL) {
        Ok(Claim::Ours(door)) => Place::Ours(Some(door)),

        Ok(Claim::AlreadyOpen) => {
            if asked == Some(Shown::Parts) {
                eprintln!("tiller: it is open already, and shows its parts only when it starts");
            }

            Place::Taken
        }

        Err(problem) => {
            tell(&problem);
            Place::Ours(None)
        }
    }
}

fn page_named(name: &str) -> Result<Shown, DesktopError> {
    if name == PARTS {
        return Ok(Shown::Parts);
    }

    Page::from_slug(name)
        .map(Shown::Page)
        .ok_or_else(|| DesktopError::UnknownPage(name.to_owned()))
}

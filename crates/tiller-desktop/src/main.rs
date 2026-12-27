#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod assets;
mod assistant;
mod autostart;
mod browser;
mod cameras;
mod checking;
mod clock;
mod connection;
mod console;
mod desk;
mod editing;
mod errand;
mod error;
mod films;
mod folders;
mod herald;
mod instance;
mod lookout;
mod memory;
mod preferences;
mod raster;
#[cfg(test)]
mod test_folder;
mod ui;
mod vault;
mod window;

use std::{
    path::{Path, PathBuf},
    process::ExitCode,
};

use clap::{Parser, Subcommand};
use gpui::{AppContext as _, WindowDecorations};
use tiller_client::Page;
use tiller_tray::Bus;

use crate::{
    assets::Assets,
    desk::Desk,
    error::{DesktopError, tell},
    folders::settings_file,
    instance::{Arrival, Claim, Door, Timing, claim},
    memory::Memory,
    ui::{Quit, Shown},
    window::TheWindow,
};

const PARTS: &str = "parts";
const SETUP: &str = "setup";

#[derive(Debug, Parser)]
#[command(name = "tiller", version, about = "Controls Klipper printers")]
struct Arguments {
    #[arg(long, help = "The page to open, instead of the last one")]
    page: Option<String>,
    #[arg(
        long,
        help = "Start in the tray with no window, until opened from there"
    )]
    in_the_tray: bool,
    #[arg(long, hide = true, conflicts_with = "system_decorations")]
    own_decorations: bool,
    #[arg(
        long,
        help = "Leave the title bar and the edges of the window to the desktop, on Wayland too"
    )]
    system_decorations: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    #[command(about = "Speaks the Model Context Protocol, for an assistant that starts it")]
    Mcp {
        #[arg(
            long,
            help = "The folder of tiller's settings, where it is not the usual one"
        )]
        folder: Option<PathBuf>,
    },
}

impl Arguments {
    fn decorations(&self, is_on_wayland: bool) -> WindowDecorations {
        if self.own_decorations || (is_on_wayland && !self.system_decorations) {
            WindowDecorations::Client
        } else {
            WindowDecorations::Server
        }
    }
}

fn is_on_wayland() -> bool {
    cfg!(target_os = "linux")
        && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|display| !display.is_empty())
}

enum Place {
    Ours(Option<Door>),
    Taken,
}

fn main() -> ExitCode {
    console::attach_to_parent();

    let arguments = Arguments::parse();
    let done = match &arguments.command {
        Some(Command::Mcp { folder }) => serve_an_assistant(folder.as_deref()),
        None => start(&arguments),
    };

    match done {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            tell(&error);
            ExitCode::FAILURE
        }
    }
}

fn serve_an_assistant(folder: Option<&Path>) -> Result<(), DesktopError> {
    let folder = match folder {
        Some(folder) => folder.to_owned(),
        None => settings_file()?
            .parent()
            .ok_or(DesktopError::NoConfigFolder)?
            .to_owned(),
    };

    assistant::serve(&folder).map_err(DesktopError::AssistantCutOff)
}

fn start(arguments: &Arguments) -> Result<(), DesktopError> {
    let asked = arguments.page.as_deref().map(page_named).transpose()?;
    let decorations = arguments.decorations(is_on_wayland());
    let settings = settings_file();
    let in_the_tray = arguments.in_the_tray;

    let Place::Ours(door) = find_a_place(&settings, asked, in_the_tray) else {
        return Ok(());
    };

    let application = gpui_platform::application().with_assets(Assets);

    application.on_reopen(TheWindow::show);
    application.run(move |cx| {
        ui::prepare(cx);

        let desk = cx.new(|cx| Desk::new(Memory::open(settings), vault::of_this_system(), cx));

        desk.update(cx, |desk, cx| match asked {
            Some(Shown::Page(page)) => desk.open_page(page, cx),
            Some(Shown::Overview) => desk.open_overview(cx),
            Some(Shown::Setup) => desk.open_the_setup(cx),
            Some(Shown::Editor | Shown::Camera | Shown::Parts) | None => {}
        });

        let shown = asked.unwrap_or_else(|| Shown::Page(desk.read(cx).page()));

        cx.on_action(|_: &Quit, cx| TheWindow::quit(cx));

        if in_the_tray {
            TheWindow::start_in_the_tray(desk, shown, decorations, Some(Bus::OfTheSession), cx);
        } else {
            TheWindow::open(desk, shown, decorations, Some(Bus::OfTheSession), cx);
        }

        if let Some(door) = door {
            TheWindow::answer(door.open(), cx);
        }
    });

    Ok(())
}

fn find_a_place(
    settings: &Result<PathBuf, DesktopError>,
    asked: Option<Shown>,
    in_the_tray: bool,
) -> Place {
    let Some(folder) = settings.as_deref().ok().and_then(Path::parent) else {
        return Place::Ours(None);
    };
    let arrival = if in_the_tray {
        Arrival::InTheTray
    } else {
        let page = match asked {
            Some(Shown::Page(page)) => Some(page),
            Some(Shown::Setup) => Some(Page::Machine),
            Some(Shown::Editor | Shown::Camera | Shown::Parts | Shown::Overview) | None => None,
        };

        Arrival::Raise(page)
    };

    match claim(folder, arrival, Timing::USUAL) {
        Ok(Claim::Ours(door)) => Place::Ours(Some(door)),

        Ok(Claim::AlreadyOpen) => {
            if !in_the_tray && asked == Some(Shown::Parts) {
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
    if name == "printers" {
        return Ok(Shown::Overview);
    }

    if name == PARTS {
        return Ok(Shown::Parts);
    }

    if name == SETUP {
        return Ok(Shown::Setup);
    }

    Page::from_slug(name)
        .map(Shown::Page)
        .ok_or_else(|| DesktopError::UnknownPage(name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked_for(arguments: &[&str], is_on_wayland: bool) -> WindowDecorations {
        Arguments::parse_from(["tiller"].iter().chain(arguments)).decorations(is_on_wayland)
    }

    #[test]
    fn the_window_draws_its_own_edges_on_wayland_unless_told_not_to() {
        assert_eq!(asked_for(&[], true), WindowDecorations::Client);
        assert_eq!(asked_for(&[], false), WindowDecorations::Server);
        assert_eq!(
            asked_for(&["--system-decorations"], true),
            WindowDecorations::Server
        );
    }
}

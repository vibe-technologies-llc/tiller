use crate::{Nudge, Page};

macro_rules! icons {
    ($($icon:ident = $name:literal,)*) => {
        #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
        pub enum Icon {
            $($icon,)*
        }

        impl Icon {
            pub const ALL: &[Self] = &[$(Self::$icon,)*];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$icon => $name,)*
                }
            }

            pub fn svg(self) -> &'static str {
                match self {
                    $(Self::$icon => {
                        include_str!(concat!("../../../assets/icons/", $name, ".svg"))
                    })*
                }
            }
        }
    };
}

icons! {
    Dashboard = "dashboard",
    Files = "files",
    Queue = "queue",
    History = "history",
    Console = "console",
    BedMesh = "bed-mesh",
    Viewer = "viewer",
    Cameras = "cameras",
    Machine = "machine",
    Settings = "settings",
    More = "more",
    Stop = "stop",
    Warning = "warning",
    Unplugged = "unplugged",
    Waiting = "waiting",
    Restart = "restart",
    Check = "check",
    Close = "close",
    Plus = "plus",
    Minus = "minus",
    Down = "down",
    Up = "up",
    Printer = "printer",
    Pencil = "pencil",
    Code = "code",
    Key = "key",
    Bin = "bin",
    Maximise = "maximise",
    Restore = "restore",
    Assistant = "assistant",
    Upload = "upload",
    Download = "download",
    NewFolder = "new-folder",
    MoveTo = "move-to",
    SaveAs = "save-as",
    File = "file",
    Deeds = "deeds",
    TurnLeft = "turn-left",
    TurnRight = "turn-right",
    Grip = "grip",
    ToFront = "to-front",
    ToEnd = "to-end",
    Timelapse = "timelapse",
    Lights = "lights",
    Play = "play",
    Pause = "pause",
    Across = "across",
    Seen = "seen",
    Hidden = "hidden",
    Search = "search",
}

impl From<Nudge> for Icon {
    fn from(nudge: Nudge) -> Self {
        match nudge {
            Nudge::Left => Self::TurnLeft,
            Nudge::Right => Self::TurnRight,
            Nudge::Higher => Self::Up,
            Nudge::Lower => Self::Down,
        }
    }
}

impl From<Page> for Icon {
    fn from(page: Page) -> Self {
        match page {
            Page::Dashboard => Self::Dashboard,
            Page::Files => Self::Files,
            Page::Queue => Self::Queue,
            Page::History => Self::History,
            Page::Console => Self::Console,
            Page::BedMesh => Self::BedMesh,
            Page::Viewer => Self::Viewer,
            Page::Cameras => Self::Cameras,
            Page::Timelapse => Self::Timelapse,
            Page::Lights => Self::Lights,
            Page::Machine => Self::Machine,
            Page::Settings => Self::Settings,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs};

    use super::*;

    const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/icons");
    const ONE_GRID_AND_ONE_STROKE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 \
                                           24 24\" fill=\"none\" stroke=\"#000\" \
                                           stroke-width=\"1.75\" stroke-linecap=\"round\" \
                                           stroke-linejoin=\"round\">";

    #[test]
    fn every_drawing_in_the_folder_is_an_icon() {
        let drawn: BTreeSet<String> = fs::read_dir(FOLDER)
            .unwrap()
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        let known: BTreeSet<String> = Icon::ALL
            .iter()
            .map(|icon| format!("{}.svg", icon.name()))
            .collect();

        assert_eq!(drawn, known);
    }

    #[test]
    fn all_icons_are_drawn_on_one_grid_with_one_stroke() {
        for icon in Icon::ALL {
            assert!(icon.svg().starts_with(ONE_GRID_AND_ONE_STROKE), "{icon:?}");
        }
    }
}

use gpui::{App, IntoElement, Pixels, RenderOnce, Rgba, Window, px, prelude::*, svg};
use tiller_client::Page;

const USUAL_SIZE: Pixels = px(20.0);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Icon {
    Dashboard,
    Files,
    Queue,
    History,
    Console,
    BedMesh,
    Viewer,
    Cameras,
    Machine,
    Settings,
    Stop,
    Warning,
    Unplugged,
    Waiting,
    Restart,
    Check,
    Close,
    Plus,
    Minus,
    Down,
    Printer,
    Pencil,
    Bin,
    Maximise,
    Restore,
}

#[derive(IntoElement)]
pub struct Glyph {
    icon: Icon,
    size: Pixels,
    colour: Option<Rgba>,
}

impl Icon {
    pub const ALL: [Self; 25] = [
        Self::Dashboard,
        Self::Files,
        Self::Queue,
        Self::History,
        Self::Console,
        Self::BedMesh,
        Self::Viewer,
        Self::Cameras,
        Self::Machine,
        Self::Settings,
        Self::Stop,
        Self::Warning,
        Self::Unplugged,
        Self::Waiting,
        Self::Restart,
        Self::Check,
        Self::Close,
        Self::Plus,
        Self::Minus,
        Self::Down,
        Self::Printer,
        Self::Pencil,
        Self::Bin,
        Self::Maximise,
        Self::Restore,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Dashboard => "dashboard",
            Self::Files => "files",
            Self::Queue => "queue",
            Self::History => "history",
            Self::Console => "console",
            Self::BedMesh => "bed-mesh",
            Self::Viewer => "viewer",
            Self::Cameras => "cameras",
            Self::Machine => "machine",
            Self::Settings => "settings",
            Self::Stop => "stop",
            Self::Warning => "warning",
            Self::Unplugged => "unplugged",
            Self::Waiting => "waiting",
            Self::Restart => "restart",
            Self::Check => "check",
            Self::Close => "close",
            Self::Plus => "plus",
            Self::Minus => "minus",
            Self::Down => "down",
            Self::Printer => "printer",
            Self::Pencil => "pencil",
            Self::Bin => "bin",
            Self::Maximise => "maximise",
            Self::Restore => "restore",
        }
    }

    pub fn path(self) -> String {
        format!("icons/{}.svg", self.name())
    }

    pub fn drawing(self) -> &'static [u8] {
        match self {
            Self::Dashboard => include_bytes!("../../../../../assets/icons/dashboard.svg"),
            Self::Files => include_bytes!("../../../../../assets/icons/files.svg"),
            Self::Queue => include_bytes!("../../../../../assets/icons/queue.svg"),
            Self::History => include_bytes!("../../../../../assets/icons/history.svg"),
            Self::Console => include_bytes!("../../../../../assets/icons/console.svg"),
            Self::BedMesh => include_bytes!("../../../../../assets/icons/bed-mesh.svg"),
            Self::Viewer => include_bytes!("../../../../../assets/icons/viewer.svg"),
            Self::Cameras => include_bytes!("../../../../../assets/icons/cameras.svg"),
            Self::Machine => include_bytes!("../../../../../assets/icons/machine.svg"),
            Self::Settings => include_bytes!("../../../../../assets/icons/settings.svg"),
            Self::Stop => include_bytes!("../../../../../assets/icons/stop.svg"),
            Self::Warning => include_bytes!("../../../../../assets/icons/warning.svg"),
            Self::Unplugged => include_bytes!("../../../../../assets/icons/unplugged.svg"),
            Self::Waiting => include_bytes!("../../../../../assets/icons/waiting.svg"),
            Self::Restart => include_bytes!("../../../../../assets/icons/restart.svg"),
            Self::Check => include_bytes!("../../../../../assets/icons/check.svg"),
            Self::Close => include_bytes!("../../../../../assets/icons/close.svg"),
            Self::Plus => include_bytes!("../../../../../assets/icons/plus.svg"),
            Self::Minus => include_bytes!("../../../../../assets/icons/minus.svg"),
            Self::Down => include_bytes!("../../../../../assets/icons/down.svg"),
            Self::Printer => include_bytes!("../../../../../assets/icons/printer.svg"),
            Self::Pencil => include_bytes!("../../../../../assets/icons/pencil.svg"),
            Self::Bin => include_bytes!("../../../../../assets/icons/bin.svg"),
            Self::Maximise => include_bytes!("../../../../../assets/icons/maximise.svg"),
            Self::Restore => include_bytes!("../../../../../assets/icons/restore.svg"),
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
            Page::Machine => Self::Machine,
            Page::Settings => Self::Settings,
        }
    }
}

impl Glyph {
    pub fn new(icon: Icon) -> Self {
        Self {
            icon,
            size: USUAL_SIZE,
            colour: None,
        }
    }

    pub fn size(self, size: Pixels) -> Self {
        Self { size, ..self }
    }

    pub fn colour(self, colour: Rgba) -> Self {
        Self {
            colour: Some(colour),
            ..self
        }
    }
}

impl RenderOnce for Glyph {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let ink = window.text_style().color;

        svg()
            .flex_none()
            .size(self.size)
            .path(self.icon.path())
            .text_color(self.colour.map_or(ink, Into::into))
    }
}

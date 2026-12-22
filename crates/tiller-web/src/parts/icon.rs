use leptos::prelude::*;
use tiller_client::Page;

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
    More,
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
}

impl Icon {
    pub const ALL: [Self; 21] = [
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
        Self::More,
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
    ];

    fn strokes(self) -> &'static str {
        match self {
            Self::Dashboard => "M4.5 18a9 9 0 1 1 15 0M12 13.5l4-4.5",

            Self::Files => {
                "M3.5 7v10.5a1.5 1.5 0 0 0 1.5 1.5h14a1.5 1.5 0 0 0 1.5-1.5v-8a1.5 1.5 0 0 0-1.5-1.5\
                 h-7l-2-2.5h-5a1.5 1.5 0 0 0-1.5 1.5z"
            }

            Self::Queue => "M4 6.5h16M4 12h9M4 17.5h9M18 11.5v6.5M15.5 15.5l2.5 2.5 2.5-2.5",
            Self::History => "M4 11.5a8 8 0 1 1 1.5 5.2M4 6.5v5h5M12 8v4.5l3 2",

            Self::Console => {
                "M5 4.5h14a1.5 1.5 0 0 1 1.5 1.5v12a1.5 1.5 0 0 1-1.5 1.5h-14a1.5 1.5 0 0 1-1.5-1.5\
                 v-12a1.5 1.5 0 0 1 1.5-1.5zM7.5 9.5l2.5 2.5-2.5 2.5M12.5 15h4"
            }

            Self::BedMesh => {
                "M3.5 7.5c3-2.5 5.5 2 8.5 0s5.5-2 8.5 0M3.5 12c3-2.5 5.5 2 8.5 0s5.5-2 8.5 0\
                 M3.5 16.5c3-2.5 5.5 2 8.5 0s5.5-2 8.5 0M3.5 7.5v9M12 7.5v9M20.5 7.5v9"
            }

            Self::Viewer => {
                "M12 3.5l7.5 4.25v8.5l-7.5 4.25-7.5-4.25v-8.5zM4.5 7.75l7.5 4.25 7.5-4.25M12 12v8.5"
            }

            Self::Cameras => {
                "M5 6.5h9a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5h-9a1.5 1.5 0 0 1-1.5-1.5v-8\
                 a1.5 1.5 0 0 1 1.5-1.5zM15.5 11l5-3v8l-5-3"
            }

            Self::Machine => {
                "M7 7h10v10h-10zM10 3.5v3.5M14 3.5v3.5M10 17v3.5M14 17v3.5M3.5 10h3.5M3.5 14h3.5\
                 M17 10h3.5M17 14h3.5"
            }

            Self::Settings => {
                "M4 6.5h8M16.5 6.5h3.5M4 12h2.5M11 12h9M4 17.5h8M16.5 17.5h3.5M14.25 4.25v4.5\
                 M8.75 9.75v4.5M14.25 15.25v4.5"
            }

            Self::More => "M4 7h16M4 12h16M4 17h16",
            Self::Stop => "M8.5 3.5h7l5 5v7l-5 5h-7l-5-5v-7zM9.25 9.25l5.5 5.5M14.75 9.25l-5.5 5.5",
            Self::Warning => "M12 4.5l8.5 15h-17zM12 10v4.5M12 17v.1",
            Self::Unplugged => "M9 3.5v4.5M15 3.5v4.5M6.5 8h11v3a5.5 5.5 0 0 1-11 0zM12 16.5v4",

            Self::Waiting => {
                "M6.5 3.5h11M6.5 20.5h11M8 3.5v3.5l4 5 4-5v-3.5M8 20.5v-3.5l4-5 4 5v3.5"
            }

            Self::Restart => "M20 11.5a8 8 0 1 0-1.5 5.2M20 6.5v5h-5",
            Self::Check => "M5 12.5l4.5 4.5 9.5-10",
            Self::Close => "M6 6l12 12M18 6l-12 12",
            Self::Plus => "M5.5 12h13M12 5.5v13",
            Self::Minus => "M5.5 12h13",
            Self::Down => "M7 10l5 5 5-5",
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

#[component]
pub fn Glyph(#[prop(into)] icon: Signal<Icon>) -> impl IntoView {
    view! {
        <svg class="glyph" viewBox="0 0 24 24" aria-hidden="true">
            <path d=move || icon.get().strokes()></path>
        </svg>
    }
}

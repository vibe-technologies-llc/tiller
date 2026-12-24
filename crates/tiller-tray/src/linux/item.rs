#![allow(clippy::used_underscore_binding)]

use std::sync::Arc;

use zbus::{ObjectPath, interface, object_server::SignalEmitter};

use super::{desk::Shared, menu::MENU_PATH};
use crate::{
    Face, OnEvent, Painted, TrayEvent,
    words::{LONGEST_TITLE, LONGEST_WORDS, as_markup, cut},
};

pub const ITEM_PATH: &str = "/StatusNotifierItem";
const SIDES: [u8; 3] = [22, 32, 48];
const ID: &str = "tiller";

type Pixmap = (i32, i32, Vec<u8>);

pub struct Item {
    shown: Shared,
    on_event: Arc<OnEvent>,
}

impl Item {
    pub fn showing(shown: Shared, on_event: Arc<OnEvent>) -> Self {
        Self { shown, on_event }
    }

    fn of_the_face<T: Default>(&self, read: impl FnOnce(&Face) -> T) -> T {
        self.shown.lock().face.as_ref().map_or_default(read)
    }
}

#[allow(clippy::unused_self)]
#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    fn activate(&self, _x: i32, _y: i32) {
        (self.on_event)(TrayEvent::Activated);
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        (self.on_event)(TrayEvent::Activated);
    }

    fn context_menu(&self, _x: i32, _y: i32) {}

    fn scroll(&self, _delta: i32, _orientation: &str) {}

    #[zbus(property)]
    fn category(&self) -> &'static str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &'static str {
        ID
    }

    #[zbus(property)]
    fn title(&self) -> &'static str {
        ID
    }

    #[zbus(property)]
    fn status(&self) -> &'static str {
        "Active"
    }

    #[zbus(property)]
    fn window_id(&self) -> i32 {
        0
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked(MENU_PATH)
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<Pixmap> {
        self.of_the_face(|face| {
            SIDES
                .map(|side| {
                    let argb = face
                        .badge
                        .paint(side, Painted::InColour)
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .flat_map(|pixel| [pixel[3], pixel[0], pixel[1], pixel[2]])
                        .collect();

                    (i32::from(side), i32::from(side), argb)
                })
                .to_vec()
        })
    }

    #[zbus(property)]
    fn overlay_icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn overlay_icon_pixmap(&self) -> Vec<Pixmap> {
        Vec::new()
    }

    #[zbus(property)]
    fn attention_icon_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn attention_icon_pixmap(&self) -> Vec<Pixmap> {
        Vec::new()
    }

    #[zbus(property)]
    fn attention_movie_name(&self) -> &'static str {
        ""
    }

    #[zbus(property)]
    fn tool_tip(&self) -> (String, Vec<Pixmap>, String, String) {
        self.of_the_face(|face| {
            (
                String::new(),
                Vec::new(),
                cut(&face.headline, LONGEST_TITLE),
                as_markup(&cut(&face.words, LONGEST_WORDS)).replace('\n', "<br/>"),
            )
        })
    }

    #[zbus(signal)]
    pub async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    pub async fn new_tool_tip(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

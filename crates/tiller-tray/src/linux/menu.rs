#![allow(clippy::used_underscore_binding)]

use std::{collections::HashMap, sync::Arc};

use zbus::{
    OwnedVariant, Variant, fdo, interface, object_server::SignalEmitter, wire::StructureBuilder,
};

use super::desk::Shared;
use crate::{EntryId, MenuLine, OnEvent, TrayEvent, words::without_mnemonics};

pub const MENU_PATH: &str = "/MenuBar";
const ROOT: i32 = 0;
const FIRST_SEPARATOR: i32 = 1 << 20;
const VERSION: u32 = 3;
const MNEMONIC: char = '_';
const CLICKED: &str = "clicked";

type Properties = HashMap<String, OwnedVariant>;
type Layout = (i32, Properties, Vec<OwnedVariant>);
type Event = (i32, String, OwnedVariant, u32);

pub struct Menu {
    shown: Shared,
    on_event: Arc<OnEvent>,
}

impl Menu {
    pub fn showing(shown: Shared, on_event: Arc<OnEvent>) -> Self {
        Self { shown, on_event }
    }

    fn items(&self) -> Vec<(i32, Properties)> {
        let shown = self.shown.lock();
        let lines = shown.face.as_ref().map_or(&[][..], |face| &face.menu);

        (FIRST_SEPARATOR..)
            .zip(lines)
            .map(|(separator, line)| match line {
                MenuLine::Separator => (
                    separator,
                    Properties::from([("type".to_owned(), owned("separator"))]),
                ),

                MenuLine::Entry {
                    id,
                    label,
                    is_enabled,
                } => (
                    i32::from(id.0),
                    Properties::from([
                        (
                            "label".to_owned(),
                            owned(without_mnemonics(label, MNEMONIC)),
                        ),
                        ("enabled".to_owned(), owned(*is_enabled)),
                    ]),
                ),
            })
            .collect()
    }

    fn was_told(&self, id: i32, event: &str) {
        if event == CLICKED
            && let Ok(id) = u16::try_from(id)
            && id != 0
        {
            (self.on_event)(TrayEvent::Chosen(EntryId(id)));
        }
    }
}

#[allow(
    clippy::needless_pass_by_value,
    clippy::unused_self,
    clippy::used_underscore_binding
)]
#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(
        &self,
        parent_id: i32,
        recursion_depth: i32,
        _property_names: Vec<String>,
    ) -> fdo::Result<(u32, Layout)> {
        let revision = self.shown.lock().revision;
        let items = self.items();

        if parent_id != ROOT {
            let (id, properties) = items
                .into_iter()
                .find(|(id, _)| *id == parent_id)
                .ok_or_else(|| fdo::Error::InvalidArgs("no such entry".to_owned()))?;

            return Ok((revision, (id, properties, Vec::new())));
        }

        let children = if recursion_depth == 0 {
            Vec::new()
        } else {
            items
                .into_iter()
                .map(as_a_child)
                .collect::<Result<_, _>>()?
        };
        let root = Properties::from([("children-display".to_owned(), owned("submenu"))]);

        Ok((revision, (ROOT, root, children)))
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _property_names: Vec<String>,
    ) -> Vec<(i32, Properties)> {
        self.items()
            .into_iter()
            .filter(|(id, _)| ids.is_empty() || ids.contains(id))
            .collect()
    }

    fn get_property(&self, id: i32, name: &str) -> fdo::Result<OwnedVariant> {
        self.items()
            .into_iter()
            .find(|(known, _)| *known == id)
            .and_then(|(_, mut properties)| properties.remove(name))
            .ok_or_else(|| fdo::Error::InvalidArgs("no such property".to_owned()))
    }

    fn event(&self, id: i32, event_id: &str, _data: OwnedVariant, _timestamp: u32) {
        self.was_told(id, event_id);
    }

    fn event_group(&self, events: Vec<Event>) -> Vec<i32> {
        for (id, event, _, _) in events {
            self.was_told(id, &event);
        }

        Vec::new()
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        VERSION
    }

    #[zbus(property)]
    fn text_direction(&self) -> &'static str {
        "ltr"
    }

    #[zbus(property)]
    fn status(&self) -> &'static str {
        "normal"
    }

    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }

    #[zbus(signal)]
    pub async fn layout_updated(
        emitter: &SignalEmitter<'_>,
        revision: u32,
        parent: i32,
    ) -> zbus::Result<()>;
}

fn owned<'a>(value: impl Into<Variant<'a>>) -> OwnedVariant {
    value
        .into()
        .try_into_owned()
        .expect("text and switches hold no file descriptor")
}

fn as_a_child((id, properties): (i32, Properties)) -> fdo::Result<OwnedVariant> {
    let failed = |_| fdo::Error::Failed("the menu could not be written".to_owned());
    let structure = StructureBuilder::new()
        .add_field(id)
        .add_field(properties)
        .add_field(Vec::<OwnedVariant>::new())
        .build()
        .map_err(failed)?;

    Ok(owned(structure))
}

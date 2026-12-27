use std::{collections::HashMap, time::Duration};

use gpui::{AnyElement, Context, Entity, IntoElement as _, Task, prelude::*};

use crate::{
    connection::Connection,
    ui::{parts::picture::Picture, skin::Skin},
};

const AT_ONCE: usize = 4;
const KEPT: usize = 60;
const SCROLLING_RESTS: Duration = Duration::from_millis(120);

pub struct Pictures {
    connection: Entity<Connection>,
    kept: HashMap<String, (String, Entity<Picture>)>,
    fetching: Option<Task<()>>,
}

pub struct Pictured {
    pub id: String,
    pub path: Option<String>,
}

impl Pictures {
    pub fn new(connection: Entity<Connection>) -> Self {
        Self {
            connection,
            kept: HashMap::new(),
            fetching: None,
        }
    }

    pub fn of(&self, id: &str, skin: Skin) -> AnyElement {
        match self.kept.get(id) {
            Some((_, picture)) => picture.clone().into_any_element(),
            None => Picture::nothing_yet(skin),
        }
    }

    pub fn picture_of(&self, id: &str) -> Option<Entity<Picture>> {
        self.kept.get(id).map(|(_, picture)| picture.clone())
    }

    pub fn fetch_what_is_missing<V: 'static>(
        &mut self,
        rows: &[Pictured],
        pictures_of: fn(&mut V) -> &mut Self,
        cx: &mut Context<V>,
    ) {
        let is_fetched =
            |row: &&Pictured| self.kept.get(&row.id).map(|(path, _)| path) == row.path.as_ref();
        let missing: Vec<_> = rows
            .iter()
            .filter(|row| !is_fetched(row))
            .filter_map(|row| Some((row.id.clone(), row.path.clone()?)))
            .take(AT_ONCE)
            .collect();

        self.fetching = (!missing.is_empty()).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(SCROLLING_RESTS).await;

                let _the_list_may_be_gone = this.update(cx, |list, cx| {
                    for (id, path) in missing {
                        let connection = pictures_of(list).connection.clone();
                        let wanted = path.clone();

                        let picture = cx.new(|cx| {
                            Picture::new(connection, move |_| Some(wanted.clone()), cx).small()
                        });

                        pictures_of(list).kept.insert(id, (path, picture));
                    }

                    cx.notify();
                });
            })
        });

        if self.kept.len() > KEPT {
            self.kept
                .retain(|id, _| rows.iter().any(|row| row.id == *id));
        }
    }
}

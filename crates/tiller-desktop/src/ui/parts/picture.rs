use std::{sync::Arc, time::Duration};

use gpui::{
    AnyElement, Context, Div, Entity, ImageDecoder, IntoElement, ObjectFit, Render, RenderImage,
    Task, Window, div, img, prelude::*, px,
};
use tiller_client::{LARGEST_PICTURE, Phase, Session, with_token};
use tiller_link::{Errand, Fetch, Wanted};
use tiller_protocol::calls::access::GetOneShotToken;
use tiller_theme::{Channels, Colour, main_colour};

use crate::{
    connection::{Connection, Feed, Heard},
    raster::decoded,
    ui::{
        parts::icon::{Glyph, Icon},
        skin::Skin,
    },
};

const PATIENCE: Duration = Duration::from_secs(15);
const GLYPH: f32 = 32.0;
const SMALL_GLYPH: f32 = 22.0;

type Look = Box<dyn Fn(&Session) -> Option<String>>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ground {
    Raised,
    Bare,
}

pub struct Picture {
    connection: Entity<Connection>,
    look: Look,
    path: Option<String>,
    is_live: bool,
    is_due: bool,
    keeps_the_last: bool,
    shown: Option<Arc<RenderImage>>,
    tint: Option<Colour>,
    ground: Ground,
    fetching: Option<Task<()>>,
    glyph: f32,
}

impl Picture {
    pub fn new(
        connection: Entity<Connection>,
        look: impl Fn(&Session) -> Option<String> + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(&connection, |picture, _, Heard(changes), cx| {
            if Feed::Printer.is_touched_by(changes) {
                picture.follow(cx);
            }
        })
        .detach();
        cx.on_release(|picture, cx| {
            if let Some(image) = picture.shown.take() {
                cx.drop_image(image, None);
            }
        })
        .detach();

        let mut picture = Self {
            connection,
            look: Box::new(look),
            path: None,
            is_live: false,
            is_due: false,
            keeps_the_last: false,
            shown: None,
            tint: None,
            ground: Ground::Raised,
            fetching: None,
            glyph: GLYPH,
        };

        picture.follow(cx);
        picture
    }

    pub fn small(self) -> Self {
        Self {
            glyph: SMALL_GLYPH,
            ..self
        }
    }

    pub fn bare(self) -> Self {
        Self {
            ground: Ground::Bare,
            ..self
        }
    }

    pub fn tint(&self) -> Option<Colour> {
        self.tint
    }

    pub fn kept_until_the_next(self) -> Self {
        Self {
            keeps_the_last: true,
            ..self
        }
    }

    pub fn nothing_yet(skin: Skin) -> AnyElement {
        room(skin)
            .child(
                Glyph::new(Icon::Viewer)
                    .size(px(SMALL_GLYPH))
                    .colour(skin.muted),
            )
            .into_any_element()
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        let (path, is_live) = self
            .connection
            .read(cx)
            .read(|session| ((self.look)(session), session.phase() == Phase::Live));

        let is_another = path != self.path;
        let is_back = is_live && !self.is_live;

        self.path = path;
        self.is_live = is_live;

        if is_another {
            self.is_due = self.path.is_some();
            self.fetching = None;

            if !(self.keeps_the_last && self.is_due) {
                self.show(None, cx);
            }
        }

        if is_live && self.is_due && (is_another || is_back) {
            self.fetch(cx);
        }
    }

    fn fetch(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.path.clone() else {
            return;
        };

        let token = self.connection.update(cx, |connection, _| {
            connection
                .read(Session::needs_a_token)
                .then(|| connection.ask(&GetOneShotToken {}))
        });

        self.fetching = Some(cx.spawn(async move |this, cx| {
            let path = match token {
                None => Some(path),
                Some(Ok(asked)) => asked
                    .answer()
                    .await
                    .ok()
                    .map(|token| with_token(&path, &token)),
                Some(Err(_)) => None,
            };
            let image = match path {
                Some(path) => match this.update(cx, |picture, cx| picture.download(path, cx)) {
                    Ok(download) => download.await,
                    Err(_) => return,
                },

                None => None,
            };

            let _the_picture_may_be_gone = this.update(cx, |picture, cx| {
                picture.is_due = image.is_none();
                picture.show(image.map(Arc::new), cx);
            });
        }));
    }

    fn download(&self, path: String, cx: &mut Context<Self>) -> Task<Option<RenderImage>> {
        let connection = self.connection.read(cx);
        let (address, pass) = connection.is_answering_at();

        let wanted = Wanted {
            address: address.clone(),
            vouching: connection.vouching(),
            path,
            pass,
            largest: LARGEST_PICTURE,
            limit: PATIENCE,
            errand: Errand::Whole,
        };
        let decoder = Arc::clone(cx.image_decoder());

        cx.background_executor()
            .spawn(async move { fetch(wanted, &*decoder).await })
    }

    fn show(&mut self, image: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        self.tint = image
            .as_ref()
            .and_then(|image| main_colour(image.as_bytes(0)?, Channels::Bgra));

        if let Some(image) = std::mem::replace(&mut self.shown, image) {
            cx.drop_image(image, None);
        }

        cx.notify();
    }

    #[cfg(test)]
    pub fn is_shown(&self) -> bool {
        self.shown.is_some()
    }
}

async fn fetch(wanted: Wanted, decoder: &dyn ImageDecoder) -> Option<RenderImage> {
    let bytes = Fetch::start(wanted).ok()?.finish().await.ok()?;

    decoded(&bytes, decoder)
}

fn room(skin: Skin) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(10.0))
        .bg(skin.raised)
}

impl Render for Picture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        let room = if self.ground == Ground::Bare && self.shown.is_some() {
            room(skin).bg(skin.clear())
        } else {
            room(skin)
        };

        room.map(|room| match &self.shown {
            Some(image) => room.child(
                img(Arc::clone(image))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),

            None => room.child(
                Glyph::new(Icon::Viewer)
                    .size(px(self.glyph))
                    .colour(skin.muted),
            ),
        })
    }
}

use std::{sync::Arc, time::Duration};

use gpui::{
    AnyElement, Context, Div, Entity, ImageDecodeLimits, ImageDecoder, ImageFormat, IntoElement,
    ObjectFit, Render, RenderImage, Task, Window, div, img, prelude::*, px,
};
use tiller_client::{LARGEST_PICTURE, LONGEST_SIDE, Phase, Session, with_token};
use tiller_link::{Errand, Fetch, Wanted};
use tiller_protocol::calls::access::GetOneShotToken;

use crate::{
    connection::{Connection, Feed, Heard},
    ui::{
        parts::icon::{Glyph, Icon},
        skin::Skin,
    },
};

const PATIENCE: Duration = Duration::from_secs(15);
const BYTES_A_PIXEL: u64 = 4;
const LARGEST_WHEN_DRAWN: u64 = LONGEST_SIDE as u64 * LONGEST_SIDE as u64 * BYTES_A_PIXEL;
const GLYPH: f32 = 32.0;
const SMALL_GLYPH: f32 = 22.0;
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG: &[u8] = b"\xff\xd8\xff";

type Look = Box<dyn Fn(&Session) -> Option<String>>;

pub struct Picture {
    connection: Entity<Connection>,
    look: Look,
    path: Option<String>,
    is_live: bool,
    stage: Stage,
    glyph: f32,
}

enum Stage {
    Missing,
    Fetching(#[allow(dead_code)] Task<()>),
    Shown(Arc<RenderImage>),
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
            if let Stage::Shown(image) = std::mem::replace(&mut picture.stage, Stage::Missing) {
                cx.drop_image(image, None);
            }
        })
        .detach();

        let mut picture = Self {
            connection,
            look: Box::new(look),
            path: None,
            is_live: false,
            stage: Stage::Missing,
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
            self.turn(Stage::Missing, cx);
        }

        if is_live && (is_another || is_back) && !matches!(self.stage, Stage::Shown(_)) {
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

        self.stage = Stage::Fetching(cx.spawn(async move |this, cx| {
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
                picture.turn(
                    image.map_or(Stage::Missing, |image| Stage::Shown(Arc::new(image))),
                    cx,
                );
            });
        }));
    }

    fn download(&self, path: String, cx: &mut Context<Self>) -> Task<Option<RenderImage>> {
        let (address, pass) = self.connection.read(cx).is_answering_at();

        let wanted = Wanted {
            address: address.clone(),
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

    fn turn(&mut self, stage: Stage, cx: &mut Context<Self>) {
        if let Stage::Shown(image) = std::mem::replace(&mut self.stage, stage) {
            cx.drop_image(image, None);
        }

        cx.notify();
    }

    #[cfg(test)]
    pub fn is_shown(&self) -> bool {
        matches!(self.stage, Stage::Shown(_))
    }
}

async fn fetch(wanted: Wanted, decoder: &dyn ImageDecoder) -> Option<RenderImage> {
    let bytes = Fetch::start(wanted).ok()?.finish().await.ok()?;

    decoder
        .decode(
            &bytes,
            Some(&format_of(&bytes)?),
            ImageDecodeLimits {
                max_image_bytes: LARGEST_WHEN_DRAWN,
                max_frame_bytes: LARGEST_WHEN_DRAWN,
            },
        )
        .ok()
        .flatten()
}

fn format_of(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(PNG) {
        Some(ImageFormat::PNG)
    } else if bytes.starts_with(JPEG) {
        Some(ImageFormat::JPEG)
    } else {
        None
    }
}

fn room(skin: Skin) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded(px(6.0))
        .bg(skin.ground)
}

impl Render for Picture {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = Skin::of(cx);

        room(skin).map(|room| match &self.stage {
            Stage::Shown(image) => room.child(
                img(Arc::clone(image))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),

            Stage::Missing | Stage::Fetching(_) => room.child(
                Glyph::new(Icon::Viewer)
                    .size(px(self.glyph))
                    .colour(skin.muted),
            ),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_png_and_a_jpeg_are_taken_for_a_picture() {
        assert_eq!(format_of(b"\x89PNG\r\n\x1a\n..."), Some(ImageFormat::PNG));
        assert_eq!(format_of(b"\xff\xd8\xff\xe0..."), Some(ImageFormat::JPEG));
        assert_eq!(format_of(b"<svg onload=\"...\">"), None);
        assert_eq!(format_of(b""), None);
    }
}

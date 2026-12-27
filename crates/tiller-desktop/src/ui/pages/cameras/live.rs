use std::{
    hash::{BuildHasher as _, RandomState},
    mem,
    sync::Arc,
    time::{Duration, Instant},
};

use async_channel::Receiver;
use gpui::{
    AnyElement, AsyncApp, Bounds, Context, Entity, EventEmitter, FutureExt as _, IntoElement,
    ObjectFit, Pixels, Render, RenderImage, Role, Task, WeakEntity, Window, canvas, div, img,
    prelude::*, px,
};
use parking_lot::Mutex;
use tiller_client::{
    Backoff, CameraFeed, CameraPlace, CameraStand, CameraTurn, Onlooker, ShownCamera, VideoHope,
    WebRtcHope, WebRtcNext, WebRtcTrouble,
};
use tiller_link::{Address, BroadcastKind};
use tiller_protocol::calls::webcams::Signalling;

use super::eyes::Eyes;
use crate::{
    browser::open_in_the_browser,
    cameras::{PictureTrouble, Shot, Wish, call, follow, stage, take_a_still},
    clock::since_the_epoch,
    connection::Connection,
    ui::{
        parts::button::{Button, Look},
        skin::Skin,
    },
};

const USUAL_SHAPE: (u32, u32) = (16, 9);
const SAME_SHAPE_WITHIN: f64 = 0.02;
const UNDRAWN_FOR_AT_MOST: Duration = Duration::from_secs(2);
const WIDEST_WORDS: f32 = 340.0;

pub type Tallest = fn(&Window) -> Pixels;

pub struct Reshaped;

#[allow(clippy::struct_excessive_bools)]
pub struct LivePicture {
    eyes: Entity<Eyes>,
    uid: String,
    is_in_full: bool,
    tallest: Tallest,
    camera: Option<ShownCamera>,
    looks_at: Address,
    is_live: bool,
    is_in_sight: bool,
    is_looked_at: bool,
    stand: CameraStand,
    size: Option<(u32, u32)>,
    wish: Arc<Mutex<Wish>>,
    hung: Option<Hung>,
    taken_down: Option<Arc<RenderImage>>,
    undrawn_since: Option<Instant>,
    hope: VideoHope,
    backoff: Backoff,
    watching: Option<Task<()>>,
    #[cfg(test)]
    pub times_drawn: usize,
    #[cfg(test)]
    pub ever_hung: Vec<std::sync::Weak<RenderImage>>,
}

struct Hung {
    image: Arc<RenderImage>,
    was_drawn: bool,
}

impl EventEmitter<Reshaped> for LivePicture {}

impl LivePicture {
    pub fn new(eyes: &Entity<Eyes>, uid: &str, tallest: Tallest, cx: &mut Context<Self>) -> Self {
        cx.observe(eyes, |picture, _, cx| picture.look_again(cx))
            .detach();
        cx.on_release(|picture, cx| {
            let drawn = picture.hung.take().filter(|hung| hung.was_drawn);
            let left = picture.taken_down.take();

            for image in drawn.map(|hung| hung.image).into_iter().chain(left) {
                cx.drop_image(image, None);
            }
        })
        .detach();

        let seen = eyes.read(cx);
        let camera = seen.camera(uid).cloned();
        let wish = Wish {
            turn: turn_of(camera.as_ref()),
            ..Wish::default()
        };

        Self {
            looks_at: seen.looks_at().clone(),
            is_live: seen.is_live(),
            eyes: eyes.clone(),
            uid: uid.to_owned(),
            is_in_full: false,
            tallest,
            camera,
            is_in_sight: false,
            is_looked_at: false,
            stand: CameraStand::default(),
            size: None,
            wish: Arc::new(Mutex::new(wish)),
            hung: None,
            taken_down: None,
            undrawn_since: None,
            hope: VideoHope::default(),
            backoff: Backoff::for_a_picture(),
            watching: None,
            #[cfg(test)]
            times_drawn: 0,
            #[cfg(test)]
            ever_hung: Vec::new(),
        }
    }

    pub fn in_full(self) -> Self {
        Self {
            is_in_full: true,
            ..self
        }
    }

    #[cfg(test)]
    pub fn stand(&self) -> CameraStand {
        self.stand
    }

    #[cfg(test)]
    pub fn image(&self) -> Option<&Arc<RenderImage>> {
        self.hung.as_ref().map(|hung| &hung.image)
    }

    #[cfg(test)]
    pub fn says(&self) -> String {
        self.camera
            .as_ref()
            .map_or_default(|camera| camera.says(self.stand, self.is_looked_at).to_owned())
    }

    fn look_again(&mut self, cx: &mut Context<Self>) {
        let ratio = self.ratio();
        let eyes = self.eyes.read(cx);

        let camera = eyes.camera(&self.uid).cloned();
        let looks_at = eyes.looks_at().clone();
        let is_reached = eyes.is_live() || !camera.as_ref().is_some_and(ShownCamera::is_called);
        let is_looked_at = self.is_in_sight && eyes.may_look(self.is_in_full) && is_reached;
        let is_back = eyes.is_live() && !self.is_live && self.stand != CameraStand::Seen;

        let feed_of = |camera: &Option<ShownCamera>| camera.as_ref().map(|now| now.feed.clone());
        let shape_of = |camera: &Option<ShownCamera>| camera.as_ref().map(|now| now.shape);

        let is_to_begin = is_looked_at != self.is_looked_at
            || feed_of(&camera) != feed_of(&self.camera)
            || looks_at != self.looks_at
            || is_back;

        if shape_of(&camera) != shape_of(&self.camera) {
            self.size = None;
        }

        self.is_live = eyes.is_live();
        self.wish.lock().turn = turn_of(camera.as_ref());
        self.camera = camera;
        self.looks_at = looks_at;
        self.is_looked_at = is_looked_at;

        if is_to_begin {
            self.begin(cx);
        }

        self.judge_the_video(cx);
        self.tell_of_another_shape(ratio, cx);
        cx.notify();
    }

    fn begin(&mut self, cx: &mut Context<Self>) {
        self.take_down();
        self.stand = CameraStand::Coming;
        self.hope = VideoHope::default();
        self.backoff = Backoff::for_a_picture();
        self.undrawn_since = None;

        let feed = self
            .camera
            .as_ref()
            .filter(|_| self.is_looked_at)
            .map(|camera| camera.feed.clone());

        self.watching = match feed {
            Some(CameraFeed::Video { path }) => {
                Some(self.watch(CameraPlace::AtTheServer(path), BroadcastKind::Video, cx))
            }

            Some(CameraFeed::Pictures { stream, .. }) => {
                Some(self.watch(stream, BroadcastKind::Pictures, cx))
            }

            Some(CameraFeed::Stills { still, every }) => Some(self.take_stills(still, every, cx)),

            Some(CameraFeed::WebRtc {
                signalling,
                address,
            }) => Some(self.call(address, signalling, cx)),

            Some(CameraFeed::Played { .. }) => {
                self.stand = CameraStand::Unplayable;
                None
            }

            Some(CameraFeed::Unseen { .. }) | None => None,
        };
    }

    fn watch(&self, place: CameraPlace, kind: BroadcastKind, cx: &mut Context<Self>) -> Task<()> {
        let wish = Arc::clone(&self.wish);
        let connection = self.eyes.read(cx).connection().clone();

        cx.spawn(async move |this, cx| {
            let _settling = (kind == BroadcastKind::Video).then(|| settle(&this, cx));

            loop {
                let (stage, shots) = stage(&wish);

                let why = match follow(&connection, &place, kind, stage, cx).await {
                    Ok(_until_it_is_over) => hang_all(&this, &shots, cx).await,
                    Err(why) => Some(why),
                };
                let Some(why) = why else {
                    return;
                };

                let nap = this.update(cx, |picture, cx| picture.is_over(&why, kind, cx));
                let Ok(Some(nap)) = nap else {
                    return;
                };

                cx.background_executor().timer(nap).await;
            }
        })
    }

    fn call(&self, place: CameraPlace, signalling: Signalling, cx: &mut Context<Self>) -> Task<()> {
        let wish = Arc::clone(&self.wish);
        let connection = self.eyes.read(cx).connection().clone();

        cx.spawn(async move |this, cx| {
            let mut hope = WebRtcHope::default();

            loop {
                let (stage, shots) = stage(&wish);

                let why = match call(&connection, &place, signalling, stage, cx) {
                    Ok(_until_it_is_over) => hang_all(&this, &shots, cx).await,
                    Err(why) => Some(why),
                };
                let Some(why) = why else {
                    return;
                };

                let nap = this.update(cx, |picture, cx| {
                    picture.a_call_is_over((&why).into(), &mut hope, cx)
                });
                let Ok(Some(nap)) = nap else {
                    return;
                };

                cx.background_executor().timer(nap).await;
            }
        })
    }

    fn take_stills(&self, still: CameraPlace, every: Duration, cx: &mut Context<Self>) -> Task<()> {
        let wish = Arc::clone(&self.wish);
        let connection: Entity<Connection> = self.eyes.read(cx).connection().clone();

        cx.spawn(async move |this, cx| {
            loop {
                let (stage, shots) = stage(&wish);

                #[allow(clippy::cast_possible_truncation)]
                let count = since_the_epoch().as_millis() as u64;
                let taken = take_a_still(&connection, &still, count, stage, cx).await;

                let nap = this.update(cx, |picture, cx| match (taken, shots.try_recv()) {
                    (Ok(()), Ok(Shot::Picture { image, turn })) => {
                        picture.hang(image, turn, cx);
                        every
                    }

                    _ => picture.is_not_coming(cx),
                });
                let Ok(nap) = nap else {
                    return;
                };

                cx.background_executor().timer(nap).await;
            }
        })
    }

    fn is_over(
        &mut self,
        why: &PictureTrouble,
        kind: BroadcastKind,
        cx: &mut Context<Self>,
    ) -> Option<Duration> {
        match (kind, why) {
            (BroadcastKind::Video, PictureTrouble::UnknownVideo(_)) => {
                self.give_up_the_video(Some(Onlooker::UNKNOWN_VIDEO.to_owned()), cx);
                None
            }

            (BroadcastKind::Video, PictureTrouble::NeverCame) if self.is_live => {
                self.give_up_the_video(None, cx);
                None
            }

            _ => Some(self.is_not_coming(cx)),
        }
    }

    fn a_call_is_over(
        &mut self,
        trouble: WebRtcTrouble,
        hope: &mut WebRtcHope,
        cx: &mut Context<Self>,
    ) -> Option<Duration> {
        if self.stand == CameraStand::Seen {
            hope.is_seen();
        }

        let has_next_best = self
            .camera
            .as_ref()
            .is_some_and(|camera| camera.snapshot.is_some());

        match hope.after(trouble, has_next_best) {
            WebRtcNext::TryAgainIn(nap) => {
                self.is_not_coming(cx);
                Some(nap)
            }

            WebRtcNext::GiveUp => {
                self.give_up_the_video(Some(trouble.to_string()), cx);
                None
            }
        }
    }

    fn is_not_coming(&mut self, cx: &mut Context<Self>) -> Duration {
        self.take_down();
        self.stand = CameraStand::NotComing;
        cx.notify();

        self.backoff.wait(roll())
    }

    fn give_up_the_video(&self, trouble: Option<String>, cx: &mut Context<Self>) {
        self.eyes.update(cx, |eyes, cx| {
            eyes.give_up_the_video_of(&self.uid, trouble, cx);
        });
    }

    fn judge_the_video(&mut self, cx: &mut Context<Self>) {
        let Some(camera) = self
            .camera
            .as_ref()
            .filter(|camera| self.is_looked_at && matches!(camera.feed, CameraFeed::Video { .. }))
        else {
            return;
        };

        let trouble = camera.trouble_of_its_video().map(str::to_owned);
        let is_seen = self.stand == CameraStand::Seen;

        if self.hope.is_lost(trouble.is_some(), is_seen) {
            self.give_up_the_video(trouble, cx);
        }
    }

    fn hang(&mut self, image: Arc<RenderImage>, turn: CameraTurn, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let undrawn_since = *self.undrawn_since.get_or_insert(now);

        if now.duration_since(undrawn_since) > UNDRAWN_FOR_AT_MOST {
            self.is_in_sight = false;
            self.look_again(cx);
            return;
        }

        let ratio = self.ratio();

        self.take_down();
        self.measure(&image, turn);

        #[cfg(test)]
        self.ever_hung.push(Arc::downgrade(&image));

        self.hung = Some(Hung {
            image,
            was_drawn: false,
        });
        self.stand = CameraStand::Seen;
        self.backoff.reset();

        self.tell_of_another_shape(ratio, cx);
        cx.notify();
    }

    fn take_down(&mut self) {
        if let Some(hung) = self.hung.take()
            && hung.was_drawn
        {
            self.taken_down = Some(hung.image);
        }
    }

    fn measure(&mut self, image: &RenderImage, turn: CameraTurn) {
        let size = image.size(0);
        let [width, height] =
            [size.width, size.height].map(|side| u32::try_from(side.0).unwrap_or_default());

        let size = if turn.is_sideways() {
            (height, width)
        } else {
            (width, height)
        };

        if size.0 > 0 && size.1 > 0 && !is_the_same_shape(ratio_of(size), ratio_of(self.shape())) {
            self.size = Some(size);
        }
    }

    fn shape(&self) -> (u32, u32) {
        self.size
            .or_else(|| self.camera.as_ref().map(|camera| camera.shape))
            .filter(|(width, height)| *width > 0 && *height > 0)
            .unwrap_or(USUAL_SHAPE)
    }

    fn ratio(&self) -> f64 {
        let room = turn_of(self.camera.as_ref()).room_for(self.shape());

        ratio_of((room.width, room.height))
    }

    fn tell_of_another_shape(&self, before: f64, cx: &mut Context<Self>) {
        if !is_the_same_shape(self.ratio(), before) {
            cx.emit(Reshaped);
        }
    }

    fn is_placed(&self, is_in_sight: bool, room: (usize, usize)) -> bool {
        self.is_in_sight == is_in_sight && self.wish.lock().room == room
    }

    fn place(&mut self, is_in_sight: bool, room: (usize, usize), cx: &mut Context<Self>) {
        self.wish.lock().room = room;

        if self.is_in_sight != is_in_sight {
            self.is_in_sight = is_in_sight;
            self.look_again(cx);
        }
    }

    fn follow_its_place(cx: &Context<Self>) -> impl IntoElement + use<> {
        let picture = cx.weak_entity();

        canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                let seen = bounds.intersect(&window.content_mask().bounds);
                let is_in_sight = seen.size.width > px(0.0) && seen.size.height > px(0.0);
                let room = in_device_pixels(bounds, window.scale_factor());

                let is_placed = picture
                    .read_with(cx, |picture, _| picture.is_placed(is_in_sight, room))
                    .unwrap_or(true);

                if !is_placed {
                    window.defer(cx, move |_, cx| {
                        let _the_picture_may_be_gone = picture.update(cx, |picture, cx| {
                            picture.place(is_in_sight, room, cx);
                        });
                    });
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full()
    }
}

fn settle(picture: &WeakEntity<LivePicture>, cx: &AsyncApp) -> Task<()> {
    let picture = picture.clone();

    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(VideoHope::TROUBLE_MAY_BE_OLD_FOR)
            .await;

        let _the_picture_may_be_gone = picture.update(cx, |picture, cx| {
            picture.hope.settle();
            picture.judge_the_video(cx);
        });
    })
}

async fn hang_all(
    picture: &WeakEntity<LivePicture>,
    shots: &Receiver<Shot>,
    cx: &mut AsyncApp,
) -> Option<PictureTrouble> {
    let executor = cx.background_executor().clone();
    let mut shot = shots
        .recv()
        .with_timeout(VideoHope::MOVES_WITHIN, &executor)
        .await
        .map_or(Err(PictureTrouble::NeverCame), |shot| {
            shot.map_err(|_| PictureTrouble::Vanished)
        });

    loop {
        match shot {
            Ok(Shot::Picture { image, turn }) => picture
                .update(cx, |picture, cx| picture.hang(image, turn, cx))
                .ok()?,

            Ok(Shot::Over(why)) | Err(why) => return Some(why),
        }

        shot = shots.recv().await.map_err(|_| PictureTrouble::Vanished);
    }
}

fn turn_of(camera: Option<&ShownCamera>) -> CameraTurn {
    camera.map_or_default(|camera| camera.turn)
}

fn ratio_of((width, height): (u32, u32)) -> f64 {
    f64::from(width) / f64::from(height.max(1))
}

fn is_the_same_shape(one: f64, other: f64) -> bool {
    (one / other - 1.0).abs() < SAME_SHAPE_WITHIN
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn in_device_pixels(bounds: Bounds<Pixels>, scale: f32) -> (usize, usize) {
    let [width, height] =
        [bounds.size.width, bounds.size.height].map(|side| (f32::from(side) * scale) as usize);

    (width, height)
}

fn roll() -> u32 {
    let [.., a, b, c, d] = RandomState::new().hash_one(()).to_ne_bytes();

    u32::from_ne_bytes([a, b, c, d])
}

pub fn words_over(camera: &ShownCamera, words: &str, skin: Skin) -> AnyElement {
    let link = camera.link().map(|link| {
        let link = link.to_owned();

        Button::new("its own address", ShownCamera::LINK)
            .look(Look::Bare)
            .on_press(move |_, cx| open_in_the_browser(&link, cx))
    });

    div()
        .id("camera says")
        .role(Role::Status)
        .aria_label(words.to_owned())
        .absolute()
        .inset_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .p(px(16.0))
        .text_size(px(13.0))
        .text_color(skin.muted)
        .child(
            div()
                .max_w(px(WIDEST_WORDS))
                .text_center()
                .child(words.to_owned()),
        )
        .children(link)
        .into_any_element()
}

#[allow(clippy::cast_possible_truncation)]
pub fn picture_frame(
    label: String,
    ratio: f64,
    tallest: Pixels,
    inside: impl IntoIterator<Item = AnyElement>,
    skin: Skin,
) -> impl IntoElement {
    let ratio = ratio as f32;
    let selector = label.clone();

    div().w_full().flex().justify_center().child(
        div()
            .id("camera picture")
            .debug_selector(|| selector)
            .role(Role::Image)
            .aria_label(label)
            .relative()
            .w_full()
            .max_w(tallest * ratio)
            .aspect_ratio(ratio)
            .overflow_hidden()
            .rounded(px(10.0))
            .bg(skin.ground)
            .children(inside),
    )
}

impl Render for LivePicture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        self.undrawn_since = None;

        if let Some(image) = mem::take(&mut self.taken_down) {
            cx.defer(move |cx| cx.drop_image(image, None));
        }

        let skin = Skin::of(cx);
        let Some(camera) = &self.camera else {
            return gpui::Empty.into_any_element();
        };

        let shown = if let Some(hung) = &mut self.hung {
            hung.was_drawn = true;

            img(Arc::clone(&hung.image))
                .absolute()
                .inset_0()
                .size_full()
                .object_fit(ObjectFit::Contain)
                .into_any_element()
        } else {
            words_over(camera, camera.says(self.stand, self.is_looked_at), skin)
        };

        picture_frame(
            camera.in_words(),
            self.ratio(),
            (self.tallest)(window),
            [shown, Self::follow_its_place(cx).into_any_element()],
            skin,
        )
        .into_any_element()
    }
}

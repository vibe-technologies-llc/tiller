use std::{
    cell::RefCell,
    rc::{Rc, Weak},
    time::Duration,
};

use leptos::{
    prelude::{IntervalHandle, set_interval_with_handle},
    task::spawn_local,
};
use tiller_client::{Buffered, VideoPlayer, VideoStep};
use wasm_bindgen::{JsCast as _, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    BinaryType, DomException, HtmlVideoElement, MediaSource, MessageEvent, SourceBuffer,
    SourceBufferAppendMode, Url, WebSocket,
    js_sys::{ArrayBuffer, Reflect, Uint8Array},
};

use super::{
    uptime,
    what_it_plays::{can_append, new_source},
};

const LOOK_AGAIN: Duration = Duration::from_secs(1);
const NOT_ALLOWED: &str = "NotAllowedError";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenNews {
    CannotPlay,
    NeverMoved,
    Ended,
}

type Tell = Rc<dyn Fn(ScreenNews)>;
type Shared = Rc<RefCell<Inside>>;

pub struct Screen {
    inside: Shared,
    ticking: Option<IntervalHandle>,
    _on_message: Closure<dyn Fn(MessageEvent)>,
    _on_close: Closure<dyn Fn()>,
}

struct Inside {
    video: HtmlVideoElement,
    wire: WebSocket,
    player: VideoPlayer,
    source: Option<Source>,
}

struct Source {
    media: MediaSource,
    buffer: Rc<RefCell<Option<SourceBuffer>>>,
    address: String,
    _on_open: Closure<dyn Fn()>,
    _on_updated: Closure<dyn Fn()>,
}

impl Screen {
    pub fn open(
        video: HtmlVideoElement,
        url: &str,
        tell: impl Fn(ScreenNews) + 'static,
    ) -> Option<Self> {
        let wire = WebSocket::new(url).ok()?;
        let tell: Tell = Rc::new(tell);

        wire.set_binary_type(BinaryType::Arraybuffer);
        video.set_muted(true);

        let _only_apples_managed_source_asks_for_it =
            Reflect::set(&video, &"disableRemotePlayback".into(), &JsValue::TRUE);

        let inside = Rc::new(RefCell::new(Inside {
            video,
            wire: wire.clone(),
            player: VideoPlayer::new(uptime()),
            source: None,
        }));

        let on_message = Closure::new({
            let (inside, tell) = (Rc::downgrade(&inside), tell.clone());

            move |event: MessageEvent| {
                if let Some(inside) = inside.upgrade() {
                    inside.borrow_mut().took(&event.data());
                }

                go_on(&inside, &tell);
            }
        });
        let on_close = Closure::new({
            let tell = tell.clone();

            move || tell(ScreenNews::Ended)
        });

        wire.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        wire.set_onclose(Some(on_close.as_ref().unchecked_ref()));

        let ticking = set_interval_with_handle(
            {
                let inside = Rc::downgrade(&inside);

                move || look_after(&inside, &tell)
            },
            LOOK_AGAIN,
        )
        .ok();

        Some(Self {
            inside,
            ticking,
            _on_message: on_message,
            _on_close: on_close,
        })
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        if let Some(ticking) = self.ticking.take() {
            ticking.clear();
        }

        let mut inside = self.inside.borrow_mut();

        inside.wire.set_onmessage(None);
        inside.wire.set_onclose(None);
        inside.source = None;

        let _closing_twice_is_harmless = inside.wire.close();
        let _nothing_is_left_to_play = inside.video.remove_attribute("src");

        inside.video.load();
    }
}

impl Inside {
    fn took(&mut self, data: &JsValue) {
        if let Some(text) = data.as_string() {
            self.player.heard(&text);
        } else if let Some(piece) = data.dyn_ref::<ArrayBuffer>() {
            self.player.took(Uint8Array::new(piece).to_vec());
        }
    }

    fn go_on(&mut self, this: &Weak<RefCell<Self>>, tell: &Tell) -> Option<ScreenNews> {
        loop {
            let buffer = self
                .source
                .as_ref()
                .and_then(|source| source.buffer.borrow().clone());
            let is_busy =
                self.source.is_some() && buffer.as_ref().is_none_or(SourceBuffer::updating);

            let step = self.player.next(
                buffer.as_ref().and_then(what_is_in),
                self.video.current_time(),
                is_busy,
            )?;

            let is_done = match step {
                VideoStep::Begin { mime } => {
                    if !can_append(&mime) {
                        return Some(ScreenNews::CannotPlay);
                    }

                    self.begin(&mime, this, tell)
                }

                VideoStep::Append(mut piece) => match &buffer {
                    Some(buffer) => buffer.append_buffer_with_u8_array(&mut piece),
                    None => Ok(()),
                },

                VideoStep::Forget { from, to } => match &buffer {
                    Some(buffer) => buffer.remove(from, to),
                    None => Ok(()),
                },

                VideoStep::Jump(place) => {
                    self.video.set_current_time(place);
                    Ok(())
                }

                VideoStep::Play { speed } => {
                    self.video.set_playback_rate(speed);
                    Ok(())
                }

                VideoStep::ConnectAnew => return Some(ScreenNews::Ended),
            };

            if is_done.is_err() {
                return Some(ScreenNews::Ended);
            }
        }
    }

    fn begin(
        &mut self,
        mime: &str,
        this: &Weak<RefCell<Self>>,
        tell: &Tell,
    ) -> Result<(), JsValue> {
        let media = new_source()?;
        let address = Url::create_object_url_with_source(&media)?;
        let buffer = Rc::new(RefCell::new(None));

        let on_updated = Closure::<dyn Fn()>::new({
            let (this, tell) = (this.clone(), tell.clone());

            move || go_on(&this, &tell)
        });
        let on_open = Closure::<dyn Fn()>::new({
            let (this, tell, mime) = (this.clone(), tell.clone(), mime.to_owned());
            let (media, buffer) = (media.clone(), buffer.clone());
            let updated = on_updated.as_ref().clone();

            move || {
                if buffer.borrow().is_some() {
                    return;
                }

                let Ok(opened) = media.add_source_buffer(&mime) else {
                    tell(ScreenNews::CannotPlay);
                    return;
                };

                opened.set_mode(SourceBufferAppendMode::Sequence);
                opened.set_onupdateend(Some(updated.unchecked_ref()));
                *buffer.borrow_mut() = Some(opened);
                go_on(&this, &tell);
            }
        });

        media.set_onsourceopen(Some(on_open.as_ref().unchecked_ref()));
        self.source = Some(Source {
            media,
            buffer,
            address: address.clone(),
            _on_open: on_open,
            _on_updated: on_updated,
        });
        self.video.set_src(&address);
        play(&self.video, tell);

        Ok(())
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.media.set_onsourceopen(None);

        if let Some(buffer) = self.buffer.borrow().as_ref() {
            buffer.set_onupdateend(None);
        }

        let _it_is_gone_with_the_page_at_the_latest = Url::revoke_object_url(&self.address);
    }
}

fn go_on(inside: &Weak<RefCell<Inside>>, tell: &Tell) {
    let news = inside.upgrade().and_then(|shared| {
        let mut held = shared.try_borrow_mut().ok()?;

        held.go_on(inside, tell)
    });

    if let Some(news) = news {
        tell(news);
    }
}

fn look_after(inside: &Weak<RefCell<Inside>>, tell: &Tell) {
    go_on(inside, tell);

    let Some(shared) = inside.upgrade() else {
        return;
    };
    let has_never_moved = shared.borrow().player.has_waited_too_long(uptime());

    if has_never_moved {
        tell(ScreenNews::NeverMoved);
    } else if let Ok(held) = shared.try_borrow()
        && held.source.is_some()
        && held.video.paused()
    {
        play(&held.video, tell);
    }
}

fn play(video: &HtmlVideoElement, tell: &Tell) {
    let Ok(playing) = video.play() else {
        return;
    };
    let tell = Rc::downgrade(tell);

    spawn_local(async move {
        let is_forbidden = JsFuture::from(playing).await.is_err_and(|problem| {
            problem
                .dyn_ref::<DomException>()
                .is_some_and(|problem| problem.name() == NOT_ALLOWED)
        });

        if is_forbidden && let Some(tell) = tell.upgrade() {
            tell(ScreenNews::CannotPlay);
        }
    });
}

fn what_is_in(buffer: &SourceBuffer) -> Option<Buffered> {
    let ranges = buffer.buffered().ok()?;
    let last = ranges.length().checked_sub(1)?;

    Some(Buffered {
        from: ranges.start(last).ok()?,
        to: ranges.end(last).ok()?,
    })
}

use leptos::{html, prelude::*};
use tiller_client::{CameraFeed, CameraTurn, ShownCamera};

use super::{
    eyes::Eyes,
    feeds::{Played, Streamed, Taken, Video},
};
use crate::browser::on_sight;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    #[default]
    Coming,
    Seen,
    NotComing,
    Waits,
    Unplayable,
}

#[derive(Clone, Copy)]
pub struct Sight {
    stand: RwSignal<Stand>,
    size: RwSignal<Option<(u32, u32)>>,
}

impl Stand {
    fn words(self) -> &'static str {
        match self {
            Self::Coming => ShownCamera::COMING,
            Self::Seen => "",
            Self::NotComing => ShownCamera::NOT_COMING,
            Self::Waits => ShownCamera::WAITS,
            Self::Unplayable => ShownCamera::UNPLAYABLE,
        }
    }
}

impl Sight {
    pub fn new() -> Self {
        Self {
            stand: RwSignal::new(Stand::Coming),
            size: RwSignal::new(None),
        }
    }

    pub fn is(self, stand: Stand) {
        let _the_picture_may_be_gone = self.stand.try_maybe_update(|now| {
            let is_another = *now != stand;

            *now = stand;
            (is_another, ())
        });
    }

    pub fn shows(self, (width, height): (u32, u32)) {
        if width == 0 || height == 0 {
            return;
        }

        let _the_picture_may_be_gone = self.size.try_maybe_update(|size| {
            let is_another = *size != Some((width, height));

            *size = Some((width, height));
            (is_another, ())
        });

        self.is(Stand::Seen);
    }

    pub fn is_seen(self) -> bool {
        self.stand.get() == Stand::Seen
    }
}

#[component]
pub fn LivePicture(
    #[prop(into)] camera: Signal<Option<ShownCamera>>,
    #[prop(optional)] is_in_full: bool,
) -> impl IntoView {
    let eyes = expect_context::<Eyes>();
    let frame = NodeRef::<html::Div>::new();
    let is_in_sight = RwSignal::new(false);
    let sight = Sight::new();

    let feed = Memo::new(move |_| camera.with(|camera| Some(camera.as_ref()?.feed.clone())));
    let shape = Memo::new(move |_| camera.with(|camera| Some(camera.as_ref()?.shape)));
    let turn =
        Memo::new(move |_| camera.with(|camera| camera.as_ref().map_or_default(|now| now.turn)));
    let is_looked_at = Memo::new(move |_| is_in_sight.get() && eyes.may_look(is_in_full));

    Effect::new(move |_| {
        if let Some(frame) = frame.get() {
            on_sight(&frame, move |is_there| {
                let _the_picture_may_be_gone = is_in_sight.try_set(is_there);
            });
        }
    });

    Effect::new(move |_| {
        shape.track();
        sight.size.set(None);
    });

    let picture = move || {
        sight.is(Stand::Coming);

        let feed = feed.get().filter(|_| is_looked_at.get())?;

        Some(match feed {
            CameraFeed::Video { path } => view! { <Video camera path sight /> }.into_any(),

            CameraFeed::Pictures { stream, still } => {
                view! { <Streamed camera stream still sight /> }.into_any()
            }

            CameraFeed::Stills { still, every } => {
                view! { <Taken camera still every sight /> }.into_any()
            }

            CameraFeed::Played { address } => view! { <Played camera address sight /> }.into_any(),

            CameraFeed::Unseen { .. } => ().into_any(),
        })
    };

    let words = move || match feed.get() {
        Some(CameraFeed::Unseen { words, .. }) => words,
        _ if !is_looked_at.get() => ShownCamera::RESTS.to_owned(),
        _ => sight.stand.get().words().to_owned(),
    };
    let link = move || match feed.get() {
        Some(CameraFeed::Unseen { link, .. }) => link,
        _ => None,
    };

    let room = move || {
        let shape = sight.size.get().or(shape.get()).unwrap_or((16, 9));

        placed(turn.get(), shape)
    };

    view! {
        <div
            class="camera-picture"
            node_ref=frame
            style=room
            data-seen=move || sight.is_seen() && is_looked_at.get()
        >
            <div class="camera-lens">{picture}</div>
            <div class="camera-says">
                <p role="status">{words}</p>
                {move || link().map(|link| view! {
                    <a class="link" href=link target="_blank" rel="noopener noreferrer">
                        {ShownCamera::LINK}
                    </a>
                })}
            </div>
        </div>
    }
}

fn placed(turn: CameraTurn, shape: (u32, u32)) -> String {
    let room = turn.room_for(shape);
    let ratio = f64::from(room.width) / f64::from(room.height.max(1));

    format!(
        "--ratio:{ratio:.4};--lens-width:{:.2}%;--lens-height:{:.2}%;--lens:scale({},{}) \
         rotate({}deg)",
        room.picture_width_percent,
        room.picture_height_percent,
        turn.across(),
        turn.down(),
        turn.degrees()
    )
}

#[cfg(test)]
mod tests {
    use tiller_protocol::calls::webcams::Rotation;

    use super::*;

    #[test]
    fn a_picture_on_its_side_stands_in_a_tall_frame_and_is_flipped_after_it_was_turned() {
        let turn = CameraTurn {
            rotation: Rotation::Clockwise,
            is_mirrored_across: true,
            is_mirrored_down: false,
        };

        assert_eq!(
            placed(turn, (1600, 800)),
            "--ratio:0.5000;--lens-width:200.00%;--lens-height:50.00%;--lens:scale(-1,1) \
             rotate(90deg)"
        );
    }
}

use gpui::{AsyncApp, Context, Entity, IntoElement, Render, SharedString, Task, Window};
use tiller_client::{CameraPlace, Notice, ShownCamera};
use tiller_link::Load;

use super::eyes::Eyes;
use crate::{
    browser::open_in_the_browser,
    clock::{seconds_east, since_the_epoch},
    connection::Connection,
    errand::{ErrandError, set_off},
    folders,
    ui::parts::{button::Button, icon::Icon},
};

pub struct Snapshot {
    eyes: Entity<Eyes>,
    uid: String,
    offer: Option<Offer>,
    taking: Option<Task<()>>,
}

#[derive(Clone, PartialEq)]
struct Offer {
    place: CameraPlace,
    spoken: SharedString,
}

impl Snapshot {
    pub fn new(eyes: &Entity<Eyes>, uid: &str, cx: &mut Context<Self>) -> Self {
        cx.observe(eyes, |snapshot, eyes, cx| {
            let offer = Offer::of(eyes.read(cx), &snapshot.uid);

            if snapshot.offer != offer {
                snapshot.offer = offer;
                cx.notify();
            }
        })
        .detach();

        Self {
            offer: Offer::of(eyes.read(cx), uid),
            eyes: eyes.clone(),
            uid: uid.to_owned(),
            taking: None,
        }
    }

    fn take(&mut self, cx: &mut Context<Self>) {
        let eyes = self.eyes.read(cx);

        let (Some(camera), None) = (eyes.camera(&self.uid), &self.taking) else {
            return;
        };
        let Some(CameraPlace::AtTheServer(path)) = camera.snapshot.clone() else {
            return;
        };

        let connection = eyes.connection().clone();
        let name = camera.name_of_a_snapshot(since_the_epoch(), seconds_east);
        let into = cx.prompt_for_new_path(&folders::downloads(), Some(&name));

        self.taking = Some(cx.spawn(async move |this, cx| {
            let failed = match into.await {
                Ok(Ok(Some(into))) => save(&connection, path, Load::Download { into }, cx)
                    .await
                    .err()
                    .map(|problem| problem.in_words()),

                Ok(Err(problem)) => Some(problem.to_string()),
                Ok(Ok(None)) | Err(_) => None,
            };

            if let Some(words) = failed {
                let title = ShownCamera::SNAPSHOT_NOT_SAVED.to_owned();

                connection.update(cx, |_, cx| cx.emit(Notice { title, words }));
            }

            let _the_button_may_be_gone = this.update(cx, |snapshot, cx| {
                snapshot.taking = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

async fn save(
    connection: &Entity<Connection>,
    path: String,
    load: Load,
    cx: &mut AsyncApp,
) -> Result<(), ErrandError> {
    let carry = set_off(connection, path, load, cx).await?;

    Ok(carry.finish().await?)
}

impl Offer {
    fn of(eyes: &Eyes, uid: &str) -> Option<Self> {
        let camera = eyes.camera(uid)?;
        let place = camera.snapshot.clone()?;

        Some(Self {
            spoken: camera.spoken(label_at(&place)).into(),
            place,
        })
    }
}

fn label_at(place: &CameraPlace) -> &'static str {
    if place.is_at_the_server() {
        ShownCamera::SNAPSHOT
    } else {
        ShownCamera::OPEN_THE_PICTURE
    }
}

impl Render for Snapshot {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(Offer { place, spoken }) = self.offer.clone() else {
            return gpui::Empty.into_any_element();
        };

        let button = Button::new("snapshot", label_at(&place)).spoken(Some(spoken));

        match place {
            CameraPlace::AtTheServer(_) => {
                let snapshot = cx.entity();

                button
                    .icon(Icon::Download)
                    .busy(self.taking.is_some())
                    .on_press(move |_, cx| snapshot.update(cx, Self::take))
            }

            CameraPlace::Elsewhere(address) => {
                button.on_press(move |_, cx| open_in_the_browser(&address, cx))
            }
        }
        .into_any_element()
    }
}

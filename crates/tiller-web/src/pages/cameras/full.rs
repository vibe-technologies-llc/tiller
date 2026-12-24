use leptos::prelude::*;

use super::{
    eyes::Eyes,
    tile::{CameraFace, TileButtons},
};
use crate::{
    link::expect_link,
    parts::{
        button::{Button, Look},
        dialog::Dialog,
    },
};

#[component]
pub fn InFull() -> impl IntoView {
    let link = expect_link();
    let eyes = expect_context::<Eyes>();
    let shown = eyes.in_full();
    let close = move |()| eyes.show_none_in_full();

    on_cleanup(move || eyes.show_none_in_full());

    move || {
        shown.get().map(|uid| {
            let camera = eyes.follow(uid, link);
            let name = move || {
                camera.with(|camera| camera.as_ref().map_or_default(|now| now.name.clone()))
            };

            view! {
                <Dialog title=Signal::derive(name) on_close=close>
                    <div class="camera-full">
                        <CameraFace camera is_in_full=true />
                    </div>
                    <div class="dialog-buttons">
                        <TileButtons camera is_in_full=true />
                        <Button label="Close" look=Look::Primary is_first=true on_press=close />
                    </div>
                </Dialog>
            }
        })
    }
}

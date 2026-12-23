use std::convert::Infallible;

use tokio::time::sleep;

use super::{packages, pictures};
use crate::App;

pub async fn make_use_of_it(app: &App) -> Infallible {
    let mut given_up = Vec::new();

    loop {
        app.gcodes().until_room_is_wanted().await;

        loop {
            sleep(app.limits().save_again_after).await;

            let owes_pictures = pictures::write_what_fits(app, &mut given_up)
                .await
                .inspect_err(
                    |error| tracing::warn!(%error, "the images still owed were not looked for"),
                )
                .map_or(true, |still_owed| still_owed > 0);

            packages::let_go_of_what_fits(app).await;

            if !owes_pictures && !app.gcodes().short_of_room().holds_any_back() {
                break;
            }
        }
    }
}

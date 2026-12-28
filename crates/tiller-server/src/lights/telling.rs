use std::convert::Infallible;

use tiller_protocol::Notification;
use tokio::time::sleep;

use crate::App;

pub async fn tell_the_apps(app: &App) -> Infallible {
    let lights = app.lights();
    let mut woken = lights.woken();

    loop {
        let _ = woken.changed().await;

        if let Some(now) = lights.next_to_tell() {
            app.notify(&Notification::LightsChanged { now: Box::new(now) });
            sleep(app.limits().lights.told_every).await;
        }
    }
}

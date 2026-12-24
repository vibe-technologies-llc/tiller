use std::convert::Infallible;

use tiller_protocol::Notification;
use tokio::time::sleep;

use crate::App;

pub async fn tell_the_apps(app: &App) -> Infallible {
    let lights = app.lights();
    let mut woken = lights.woken();
    let mut told_last = lights.told();

    loop {
        let _ = woken.changed().await;
        let now = lights.told();

        if now != told_last {
            app.notify(&Notification::LightsChanged {
                now: Box::new(now.clone()),
            });
            told_last = now;
            sleep(app.limits().lights.told_every).await;
        }
    }
}

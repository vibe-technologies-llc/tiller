use std::convert::Infallible;

use tiller_machine::PowerAction;
use tokio::time::Instant;

use super::{
    after_print::{AfterPrint, Patience, Step},
    switch_power,
};
use crate::{ApiError, App, offered::OfferedToMacros, print::Sight, until::until};

const SHUT_DOWN: &str = "shutdown_machine";
const REBOOT: &str = "reboot_machine";

pub async fn run(app: &App) -> Infallible {
    let mut shut_down = OfferedToMacros::named(app, SHUT_DOWN);
    let mut reboot = OfferedToMacros::named(app, REBOOT);
    let mut snapshots = app.klippy().watch();

    loop {
        let look_at = look_again(app).await;

        let action = tokio::select! {
            () = shut_down.is_called() => PowerAction::ShutDown,
            () = reboot.is_called() => PowerAction::Reboot,
            _ = snapshots.changed(), if app.put_off().is_any() => continue,
            () = until(look_at), if app.put_off().is_any() => continue,
        };

        tracing::info!(%action, "a macro asked for it");
        take_up(app, action).await;
    }
}

async fn take_up(app: &App, action: PowerAction) {
    if let Err(error) = app.print().catch_up().await {
        return tell_why_not(app, action, &error);
    }

    let sight = app.print().sight();

    match (sight, app.print().current()) {
        (_, None) => {
            app.put_off().call_off(app);
            carry_out(app, action).await;
        }

        (Sight::Printing(print), Some(_)) => {
            if app.put_off().is(action) {
                return;
            }

            app.tell_console(format!(
                "// A macro asked to {action}. That is done once the print of {} has ended.",
                print.file
            ));

            let patience = Patience {
                for_the_print: app.limits().power_waits_for_a_print,
                rest: app.limits().rest_before_power,
            };
            let wish = AfterPrint::new(action, print, Instant::now(), patience);

            app.put_off().until_the_print_is_over(app, wish);
        }

        (_, Some(print)) => tell_why_not(app, action, &ApiError::PrintIsOn(print)),
    }
}

async fn look_again(app: &App) -> Option<Instant> {
    let sight = app.print().sight();
    let is_a_print_on = app.print().current().is_some();

    let (action, step) = app
        .put_off()
        .look(app, &sight, is_a_print_on, Instant::now())?;

    match step {
        Step::WaitUntil(moment) => return Some(moment),
        Step::GoAhead => carry_out(app, action).await,
        Step::CallOff(why) => tell_why_not(app, action, &why),
    }

    None
}

async fn carry_out(app: &App, action: PowerAction) {
    if let Err(error) = switch_power(app, action).await {
        tell_why_not(app, action, &error);
    }
}

fn tell_why_not(app: &App, action: PowerAction, why: &dyn std::error::Error) {
    tracing::warn!(%action, %why, "what a macro asked for is not done");
    app.tell_console(format!(
        "!! A macro asked to {action}. That is not done: {why}"
    ));
}

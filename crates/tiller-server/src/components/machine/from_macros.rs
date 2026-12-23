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
    let mut put_off = None;

    loop {
        let look_at = look_again(app, &mut put_off).await;

        let action = tokio::select! {
            () = shut_down.is_called() => PowerAction::ShutDown,
            () = reboot.is_called() => PowerAction::Reboot,
            _ = snapshots.changed(), if put_off.is_some() => continue,
            () = until(look_at), if put_off.is_some() => continue,
        };

        tracing::info!(%action, "a macro asked for it");
        take_up(app, action, &mut put_off).await;
    }
}

async fn take_up(app: &App, action: PowerAction, put_off: &mut Option<AfterPrint>) {
    if let Err(error) = app.print().catch_up().await {
        return tell_why_not(app, action, &error);
    }

    let sight = app.print().sight();

    match (sight, app.print().current()) {
        (_, None) => {
            *put_off = None;
            carry_out(app, action).await;
        }

        (Sight::Printing(print), Some(_)) => {
            if put_off.as_ref().is_some_and(|wish| wish.action == action) {
                return;
            }

            app.tell_console(format!(
                "// A macro asked to {action}. That is done once the print of {} has ended.",
                print.file
            ));

            *put_off = Some(AfterPrint::new(
                action,
                print,
                Instant::now(),
                Patience {
                    for_the_print: app.limits().power_waits_for_a_print,
                    rest: app.limits().rest_before_power,
                },
            ));
        }

        (_, Some(print)) => tell_why_not(app, action, &ApiError::PrintIsOn(print)),
    }
}

async fn look_again(app: &App, put_off: &mut Option<AfterPrint>) -> Option<Instant> {
    let wish = put_off.as_mut()?;
    let action = wish.action;
    let sight = app.print().sight();
    let is_a_print_on = app.print().current().is_some();

    match wish.look(&sight, is_a_print_on, Instant::now()) {
        Step::WaitUntil(moment) => return Some(moment),
        Step::GoAhead => match app.print().catch_up().await {
            Ok(()) => carry_out(app, action).await,
            Err(error) => tell_why_not(app, action, &error),
        },
        Step::CallOff(why) => tell_why_not(app, action, &why),
    }

    *put_off = None;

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

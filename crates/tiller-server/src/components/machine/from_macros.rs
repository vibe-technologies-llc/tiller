use std::convert::Infallible;

use serde_json::{Map, Value};
use tiller_machine::PowerAction;
use tiller_protocol::calls::power::SwitchAction;
use tokio::time::Instant;

use super::{
    after_print::{AfterPrint, Deed, Patience, Step},
    switch_power,
};
use crate::{
    ApiError, App, PowerError,
    offered::OfferedToMacros,
    power::{self, Asker, Switch},
    print::Sight,
    until::until,
};

const SHUT_DOWN: &str = "shutdown_machine";
const REBOOT: &str = "reboot_machine";
const SET_DEVICE_POWER: &str = "set_device_power";

pub async fn run(app: &App) -> Infallible {
    let mut shut_down = OfferedToMacros::named(app, SHUT_DOWN);
    let mut reboot = OfferedToMacros::named(app, REBOOT);
    let mut set_device_power = OfferedToMacros::named(app, SET_DEVICE_POWER);
    let mut snapshots = app.firmware().watch();

    loop {
        let look_at = look_again(app).await;

        let deed = tokio::select! {
            () = shut_down.is_called() => Deed::Computer(PowerAction::ShutDown),
            () = reboot.is_called() => Deed::Computer(PowerAction::Reboot),

            asked = set_device_power.is_called_with() => match read(app, &asked) {
                Some(deed) => deed,
                None => continue,
            },

            _ = snapshots.changed(), if app.put_off().is_any() => continue,
            () = until(look_at), if app.put_off().is_any() => continue,
        };

        tracing::info!(%deed, "a macro asked for it");
        take_up(app, deed).await;
    }
}

fn read(app: &App, asked: &Map<String, Value>) -> Option<Deed> {
    let named = asked.get("device").map_or_else(String::new, in_words);
    let state = asked.get("state").map_or_else(String::new, in_words);

    let device = app
        .power()
        .find(&named)
        .inspect_err(|error| refuse_the_macro(app, error))
        .ok()?;

    let action = match Switch::read(&state) {
        Some(Switch::On) => SwitchAction::On,
        Some(Switch::Off) => SwitchAction::Off,
        None if state.eq_ignore_ascii_case("toggle") => SwitchAction::Toggle,

        None => {
            refuse_the_macro(app, &PowerError::UnknownAction(state));
            return None;
        }
    };

    let deed = Deed::SwitchOff(device.name().to_owned());

    if action == SwitchAction::Off && device.section().locked_while_printing {
        return Some(deed);
    }

    app.put_off().is_settled_by(app, &deed);
    device.wishes().add(action, Asker::Macro);

    None
}

fn in_words(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn refuse_the_macro(app: &App, why: &PowerError) {
    tracing::warn!(%why, "a macro asked for a power device in vain");
    app.tell_console(format!("!! {SET_DEVICE_POWER}: {why}"));
}

async fn take_up(app: &App, deed: Deed) {
    if let Err(error) = app.print().catch_up().await {
        return tell_why_not(app, &deed, &error);
    }

    let sight = app.print().sight();

    match (sight, app.print().current()) {
        (_, None) => {
            app.put_off().is_settled_by(app, &deed);
            carry_out(app, &deed).await;
        }

        (Sight::Printing(print), Some(_)) => {
            if app.put_off().is(&deed) {
                return;
            }

            app.tell_console(format!(
                "// A macro asked to {deed}. That is done once the print of {} has ended.",
                print.file
            ));

            let patience = Patience {
                for_the_print: app.limits().power_waits_for_a_print,
                rest: app.limits().rest_before_power,
            };
            let wish = AfterPrint::new(deed, print, Instant::now(), patience);

            app.put_off().until_the_print_is_over(app, wish);
        }

        (_, Some(print)) => tell_why_not(app, &deed, &ApiError::PrintIsOn(print)),
    }
}

async fn look_again(app: &App) -> Option<Instant> {
    let sight = app.print().sight();
    let is_a_print_on = app.print().current().is_some();

    let found = app
        .put_off()
        .look(app, &sight, is_a_print_on, Instant::now());

    for (deed, step) in found.decided {
        match step {
            Step::WaitUntil(_) => {}
            Step::GoAhead => carry_out(app, &deed).await,
            Step::CallOff(why) => tell_why_not(app, &deed, &why),
        }
    }

    found.look_at
}

async fn carry_out(app: &App, deed: &Deed) {
    let done = match deed {
        Deed::Computer(action) => switch_power(app, *action).await,
        Deed::SwitchOff(device) => switch_off(app, device).await,
    };

    if let Err(error) = done {
        tell_why_not(app, deed, &error);
    }
}

async fn switch_off(app: &App, device: &str) -> Result<(), ApiError> {
    let device = app.power().find(device)?;

    power::switch(app, device, SwitchAction::Off)
        .await
        .map(|_| ())
}

fn tell_why_not(app: &App, deed: &Deed, why: &dyn std::error::Error) {
    tracing::warn!(%deed, %why, "what a macro asked for is not done");
    app.tell_console(format!(
        "!! A macro asked to {deed}. That is not done: {why}"
    ));
}

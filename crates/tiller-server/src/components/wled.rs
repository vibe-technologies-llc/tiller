use std::{convert::Infallible, future::pending};

use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_protocol::{
    Call,
    calls::{
        lights::StripFollows,
        wled::{
            ControlWledStrip, GetWledStatus, GetWledStrip, ListWledStrips, NamedStrips,
            SwitchWledOff, SwitchWledOn, ToggleWled, WledStrips,
        },
    },
    lights::Rgbw,
};

use crate::{
    ApiError, App, Context, Registry, RegistryError, Route, StripError,
    lights::{Asked, Controller},
    offered::OfferedToMacros,
    params::{self, NoParams},
};

const STRIP: &str = "/machine/wled/strip";
const SET_STATE: &str = "set_wled_state";
const SET_COLOUR: &str = "set_wled";
const UNCHANGED: i64 = -1;

type Named = Map<String, Value>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Batch {
    Status,
    On,
    Off,
    Toggle,
}

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListWledStrips::METHOD,
        Some(Route::get("/machine/wled/strips")),
        list,
    )?;
    registry.add(GetWledStrip::METHOD, Some(Route::get(STRIP)), one)?;
    registry.add(ControlWledStrip::METHOD, Some(Route::post(STRIP)), control)?;
    registry.add(
        GetWledStatus::METHOD,
        Some(Route::get("/machine/wled/status")),
        |context, named: Named| each(context, Batch::Status, named),
    )?;

    for (method, path, batch) in [
        (SwitchWledOn::METHOD, "/machine/wled/on", Batch::On),
        (SwitchWledOff::METHOD, "/machine/wled/off", Batch::Off),
        (ToggleWled::METHOD, "/machine/wled/toggle", Batch::Toggle),
    ] {
        registry.add(
            method,
            Some(Route::post(path)),
            move |context, named: Named| each(context, batch, named),
        )?;
    }

    Ok(())
}

async fn list(context: Context, _params: NoParams) -> Result<WledStrips, ApiError> {
    let controllers = context.app.lights().controllers();

    refuse_where_there_is_none(&context.app)?;

    Ok(WledStrips {
        strips: controllers
            .iter()
            .map(|(name, controller)| (name.clone(), controller.told()))
            .collect(),
    })
}

async fn one(context: Context, asked: GetWledStrip) -> Result<NamedStrips, ApiError> {
    refuse_where_there_is_none(&context.app)?;

    let controller = named(&context.app, &asked.strip)?;

    Ok(told(controller))
}

async fn control(context: Context, asked: ControlWledStrip) -> Result<NamedStrips, ApiError> {
    let app = &context.app;

    refuse_where_there_is_none(app)?;

    let controller = named(app, &asked.strip)?;
    let action = asked.action.to_lowercase();
    let by = StripFollows::Person;

    let switched = match action.as_str() {
        "on" => Some(true),
        "off" => Some(false),
        "toggle" => Some(!controller.is_on()),
        "control" => None,
        _ => return Err(StripError::UnknownAction(action).into()),
    };

    match switched {
        Some(false) => controller.switch(app, Asked::Off, by).await?,

        on_or_unchanged => {
            if on_or_unchanged.is_some() {
                let asked = Asked::On {
                    preset: asked.preset,
                };

                controller.switch(app, asked, by).await?;
            }

            let levels = [asked.brightness, asked.intensity, asked.speed];

            if levels != [UNCHANGED; 3] {
                controller.control(app, levels, by).await?;
            }
        }
    }

    Ok(told(controller))
}

async fn each(context: Context, batch: Batch, asked: Named) -> Result<NamedStrips, ApiError> {
    let app = &context.app;

    refuse_where_there_is_none(app)?;

    if asked.is_empty() {
        return Err(StripError::NothingNamed.into());
    }

    let mut answers = NamedStrips::new();

    for name in asked.into_iter().map(|(name, _)| name) {
        let Some(controller) = app.lights().controllers().get(&name) else {
            answers.insert(name, json!({"error": "strip_not_found"}));
            continue;
        };

        let is_on = match batch {
            Batch::Status => None,
            Batch::On => Some(true),
            Batch::Off => Some(false),
            Batch::Toggle => Some(!controller.is_on()),
        };

        if let Some(is_on) = is_on {
            let asked = if is_on {
                Asked::On { preset: UNCHANGED }
            } else {
                Asked::Off
            };

            if let Err(error) = controller.switch(app, asked, StripFollows::Person).await {
                answers.insert(name, json!({"error": ApiError::from(error).to_string()}));
                continue;
            }
        }

        answers.extend(told(controller));
    }

    Ok(answers)
}

fn told(controller: &Controller) -> NamedStrips {
    NamedStrips::from([(controller.name.clone(), json!(controller.told()))])
}

fn named<'a>(app: &'a App, name: &str) -> Result<&'a Controller, StripError> {
    app.lights()
        .controllers()
        .get(name)
        .ok_or_else(|| StripError::WledUnknown(name.to_owned()))
}

fn refuse_where_there_is_none(app: &App) -> Result<(), ApiError> {
    if app.lights().controllers().is_empty() {
        Err(ApiError::MethodNotFound)
    } else {
        Ok(())
    }
}

#[derive(Deserialize)]
struct StateByAMacro {
    strip: String,
    #[serde(default)]
    state: Value,
    #[serde(default = "unchanged")]
    preset: i64,
    #[serde(default = "unchanged")]
    brightness: i64,
    #[serde(default = "unchanged")]
    intensity: i64,
    #[serde(default = "unchanged")]
    speed: i64,
}

#[derive(Deserialize)]
struct ColourByAMacro {
    strip: String,
    #[serde(default)]
    red: f64,
    #[serde(default)]
    green: f64,
    #[serde(default)]
    blue: f64,
    #[serde(default)]
    white: f64,
    #[serde(default)]
    index: Option<i64>,
    #[serde(default = "at_once")]
    transmit: i64,
}

const fn unchanged() -> i64 {
    UNCHANGED
}

const fn at_once() -> i64 {
    1
}

pub async fn run(app: &App) -> Infallible {
    if app.lights().controllers().is_empty() {
        pending::<()>().await;
    }

    let mut set_state = OfferedToMacros::named(app, SET_STATE);
    let mut set_colour = OfferedToMacros::named(app, SET_COLOUR);

    loop {
        let done = tokio::select! {
            asked = set_state.is_called_with() => state_by_a_macro(app, asked).await,
            asked = set_colour.is_called_with() => colour_by_a_macro(app, asked).await,
        };

        if let Err(error) = done {
            app.tell_console(format!("!! the lights were not set: {error}"));
        }
    }
}

async fn state_by_a_macro(app: &App, asked: Named) -> Result<(), ApiError> {
    let asked = params::read::<StateByAMacro>(asked)?;
    let controller = named(app, &asked.strip)?;
    let by = StripFollows::Outside;
    let levels = [asked.brightness, asked.intensity, asked.speed];

    let is_on = match &asked.state {
        Value::Bool(is_on) => Some(*is_on),

        Value::String(word) => match word.to_lowercase().as_str() {
            "on" | "true" => Some(true),
            "off" | "false" => Some(false),
            _ => return Err(StripError::UnknownAction(word.clone()).into()),
        },

        _ => None,
    };

    if is_on == Some(false) {
        return Ok(controller.switch(app, Asked::Off, by).await?);
    }

    if is_on == Some(true) || asked.preset != UNCHANGED {
        let asked = Asked::On {
            preset: asked.preset,
        };

        controller.switch(app, asked, by).await?;
    }

    if levels != [UNCHANGED; 3] {
        controller.control(app, levels, by).await?;
    }

    Ok(())
}

async fn colour_by_a_macro(app: &App, asked: Named) -> Result<(), ApiError> {
    let asked = params::read::<ColourByAMacro>(asked)?;
    let controller = named(app, &asked.strip)?;
    let colour = Rgbw::of_levels([asked.red, asked.green, asked.blue, asked.white]);
    let index = asked.index.filter(|index| *index >= 0);

    controller
        .colour(app, colour, index, asked.transmit == 1)
        .await?;

    Ok(())
}

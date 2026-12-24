use std::sync::Arc;

use serde_json::{Map, Value};

use crate::{ApiError, App, Context, Handler, klipper::or_done};

const FOR_THE_LINK_ALONE: [&str; 3] = [
    "gcode/subscribe_output",
    "list_endpoints",
    "register_remote_method",
];
const SHAPE_OF_A_STREAM: &str = "response_template";

pub fn resolve(app: &App, method: &str) -> Option<Handler> {
    let wanted = method.strip_prefix("printer.")?;

    let endpoint = app.klipper()?.read(|snapshot| {
        snapshot
            .endpoints
            .iter()
            .find(|endpoint| endpoint.replace('/', ".") == wanted)
            .cloned()
    })?;

    if FOR_THE_LINK_ALONE.contains(&endpoint.as_str()) {
        return None;
    }

    let endpoint: Arc<str> = endpoint.into();

    Some(Arc::new(move |context, params| {
        Box::pin(pass_on(context, Arc::clone(&endpoint), params))
    }))
}

async fn pass_on(
    context: Context,
    endpoint: Arc<str>,
    params: Map<String, Value>,
) -> Result<Value, ApiError> {
    if params.contains_key(SHAPE_OF_A_STREAM) {
        return Err(ApiError::StreamOutsideTheBridge);
    }

    let klipper = context.app.klipper().ok_or(ApiError::MethodNotFound)?;

    Ok(or_done(klipper.call(&endpoint, &params).await?))
}

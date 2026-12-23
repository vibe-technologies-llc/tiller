use std::sync::Arc;

use serde_json::Value;
use tiller_protocol::{
    Call,
    calls::extensions::{
        CallAgent, Extensions, ListExtensions, RegisterRemoteMethod, SendAgentEvent,
    },
};
use tokio::task::yield_now;

use crate::{ApiError, Connection, Context, Registry, RegistryError, Route, params::NoParams};

const DONE: &str = "ok";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListExtensions::METHOD,
        Some(Route::get("/server/extensions/list")),
        list,
    )?;
    registry.add(
        CallAgent::METHOD,
        Some(Route::post("/server/extensions/request")),
        call_agent,
    )?;
    registry.add_for_connections(SendAgentEvent::METHOD, send_event)?;
    registry.add_for_connections(RegisterRemoteMethod::METHOD, register_method)
}

async fn list(context: Context, _params: NoParams) -> Result<Extensions, ApiError> {
    Ok(Extensions {
        agents: context.app.agents().list(&context.app),
    })
}

async fn call_agent(context: Context, call: CallAgent) -> Result<Value, ApiError> {
    if call
        .arguments
        .as_ref()
        .is_some_and(|arguments| !arguments.is_object() && !arguments.is_array())
    {
        return Err(ApiError::UnfitAgentArguments);
    }

    context
        .app
        .agents()
        .ask(&context.app, &call.agent, &call.method, call.arguments)
        .await
}

async fn send_event(
    context: Context,
    connection: Arc<Connection>,
    sent: SendAgentEvent,
) -> Result<&'static str, ApiError> {
    context
        .app
        .agents()
        .send_event(&context.app, &connection, &sent.event, sent.data)?;
    yield_now().await;

    Ok(DONE)
}

async fn register_method(
    context: Context,
    connection: Arc<Connection>,
    offered: RegisterRemoteMethod,
) -> Result<&'static str, ApiError> {
    context
        .app
        .agents()
        .register_method(&context.app, &connection, offered.method_name)?;

    Ok(DONE)
}

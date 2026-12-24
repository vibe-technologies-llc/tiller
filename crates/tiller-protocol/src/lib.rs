mod call;
pub mod calls;
mod klippy;
pub mod lights;
mod notification;
pub mod objects;
mod rpc;
mod secret;
mod status;

pub use self::{
    call::Call,
    klippy::KlippyState,
    notification::{Notification, NotificationError},
    rpc::{ErrorCode, Id, Incoming, IncomingError, JsonRpc, Outcome, Request, Response, RpcError},
    secret::Secret,
    status::StatusTree,
};

pub const DEFAULT_PORT: u16 = 7125;
pub const WEBSOCKET_PATH: &str = "/websocket";

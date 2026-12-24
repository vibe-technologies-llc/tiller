use std::time::Duration;

use hyper::StatusCode;
use thiserror::Error;
use tiller_machine::MachineError;

use crate::{MqttError, WayOutError};

#[derive(Debug, Error)]
pub enum SensorTrouble {
    #[error(transparent)]
    Unreached(#[from] WayOutError),
    #[error(transparent)]
    Broker(#[from] MqttError),
    #[error("it refused the login")]
    LoginRefused,
    #[error("it answered {0}")]
    Answered(StatusCode),
    #[error("its answer is not JSON")]
    NotJson,
    #[error("its answer has nothing at `{0}`")]
    NothingAt(String),
    #[error("what it gives is not a number")]
    NotANumber,
    #[error(transparent)]
    Machine(#[from] MachineError),
    #[error("it gave nothing within {} s", .0.as_secs())]
    TookTooLong(Duration),
}

use std::time::Duration;

use async_channel::bounded;
use gpui::{AsyncApp, Entity};
use thiserror::Error;
use tiller_client::{ArchiveWords, Reason, Session, ViewerError, format, with_token};
use tiller_link::{Address, Carry, Haul, LinkError, Load, TokensOnDemand, Vouching};
use tiller_protocol::{Secret, calls::access::GetOneShotToken};

use crate::connection::{Asked, Connection};

const SILENCE: Duration = Duration::from_secs(30);
const ANSWERS_WITHIN: Duration = Duration::from_mins(5);

#[derive(Debug, Error)]
pub enum ErrandError {
    #[error("{}", Reason::NotConnected)]
    NotConnected,
    #[error("{}", Reason::RefusedByServer)]
    NotLetIn,
    #[error(transparent)]
    Link(#[from] LinkError),
}

impl ErrandError {
    pub fn in_words(&self) -> String {
        match self {
            Self::NotConnected | Self::NotLetIn => self.to_string(),
            Self::Link(LinkError::RefusedInWords { words, .. }) => words.clone(),
            Self::Link(problem) => format::sentence(&problem.to_string()),
        }
    }

    pub fn in_archive_words(&self) -> String {
        match self {
            Self::Link(LinkError::TurnedDown { status: 503, .. }) => {
                ArchiveWords::TOO_MANY.to_owned()
            }

            Self::Link(LinkError::ServerLeft) => ArchiveWords::BROKE_OFF.to_owned(),
            Self::Link(LinkError::NothingThere { .. }) => ArchiveWords::EXPIRED.to_owned(),
            Self::Link(LinkError::RefusedInWords { words, .. }) => format::sentence(words),
            other => other.in_words(),
        }
    }
}

impl From<&ErrandError> for ViewerError {
    fn from(problem: &ErrandError) -> Self {
        match problem {
            ErrandError::NotLetIn | ErrandError::Link(LinkError::Unauthorised(_)) => Self::NotLetIn,
            ErrandError::Link(LinkError::NothingThere { .. }) => Self::Gone,
            ErrandError::Link(LinkError::TurnedDown { status, .. }) => Self::Answered(*status),

            ErrandError::Link(LinkError::RefusedInWords { words, .. }) => Self::RefusedInWords {
                words: words.clone(),
            },

            ErrandError::NotConnected | ErrandError::Link(_) => Self::Lost,
        }
    }
}

pub struct WayIn {
    pub address: Address,
    pub vouching: Vouching,
    pub path: String,
    pub pass: Option<Secret>,
}

impl WayIn {
    fn to(connection: &Connection, path: String) -> Self {
        let (address, pass) = connection.is_answering_at();

        Self {
            address: address.clone(),
            vouching: connection.vouching(),
            path,
            pass,
        }
    }
}

pub async fn way_in(
    connection: &Entity<Connection>,
    path: String,
    cx: &mut AsyncApp,
) -> Result<WayIn, ErrandError> {
    let asked = connection.update(cx, |connection, _| ask_for_a_token(connection))?;

    let path = match asked {
        None => path,

        Some(asked) => {
            let token = asked.answer().await.map_err(|_| ErrandError::NotLetIn)?;

            with_token(&path, &token)
        }
    };

    Ok(connection.read_with(cx, |connection, _| WayIn::to(connection, path)))
}

pub fn way_in_for_a_call(
    connection: &Entity<Connection>,
    path: String,
    cx: &mut AsyncApp,
) -> (WayIn, Option<TokensOnDemand>) {
    let needs_tokens =
        connection.read_with(cx, |connection, _| connection.read(Session::needs_a_token));
    let way = connection.read_with(cx, |connection, _| WayIn::to(connection, path));

    (way, needs_tokens.then(|| tokens_from(connection, cx)))
}

fn tokens_from(connection: &Entity<Connection>, cx: &mut AsyncApp) -> TokensOnDemand {
    let (tokens, wanted) = bounded::<async_channel::Sender<Secret>>(1);
    let connection = connection.downgrade();

    cx.spawn(async move |cx| {
        while let Ok(waits) = wanted.recv().await {
            let Ok(asked) = connection.update(cx, |connection, _| ask_for_a_token(connection))
            else {
                return;
            };

            if let Ok(Some(asked)) = asked
                && let Ok(token) = asked.answer().await
            {
                let _the_call_may_be_over = waits.try_send(token);
            }
        }
    })
    .detach();

    tokens
}

pub async fn set_off(
    connection: &Entity<Connection>,
    path: String,
    load: Load,
    cx: &mut AsyncApp,
) -> Result<Carry, ErrandError> {
    let WayIn {
        address,
        vouching,
        path,
        pass,
    } = way_in(connection, path, cx).await?;

    Ok(Carry::start(Haul {
        address,
        vouching,
        path,
        pass,
        load,
        silence: SILENCE,
        answers_within: ANSWERS_WITHIN,
    })?)
}

pub fn set_off_without_token(
    connection: &Entity<Connection>,
    path: String,
    load: Load,
    cx: &mut AsyncApp,
) -> Result<Carry, ErrandError> {
    let WayIn {
        address,
        vouching,
        path,
        pass,
    } = connection.read_with(cx, |connection, _| WayIn::to(connection, path));

    Ok(Carry::start(Haul {
        address,
        vouching,
        path,
        pass,
        load,
        silence: SILENCE,
        answers_within: ANSWERS_WITHIN,
    })?)
}

fn ask_for_a_token(connection: &mut Connection) -> Result<Option<Asked<Secret>>, ErrandError> {
    if !connection.read(Session::needs_a_token) {
        return Ok(None);
    }

    connection
        .ask(&GetOneShotToken {})
        .map(Some)
        .map_err(|_| ErrandError::NotConnected)
}

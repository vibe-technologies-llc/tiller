use std::collections::HashMap;

use gpui::{AsyncApp, Context, Entity, FutureExt as _, Task};
use tiller_client::{Phase, Session};
use tiller_link::{Address, LinkError, Standing};

use crate::{
    assistant::{
        host::Assistant,
        limits::{LAPSES_AFTER, READ_NO_MORE_AFTER, SETTLED_WITHIN},
    },
    connection::{Connection, Heard},
    desk::Desk,
    preferences::SavedPrinter,
};

const WANTS_SIGNING_IN: &str = "Wants signing in: the person has to open it in tiller once";

const _: () = assert!(READ_NO_MORE_AFTER.as_secs() > 2 * LAPSES_AFTER.as_secs());

#[derive(Default)]
pub struct InTouch {
    kept: HashMap<Address, Kept>,
}

struct Kept {
    connection: Entity<Connection>,
    letting_go: Option<Task<()>>,
}

impl Kept {
    fn read_no_more(&mut self, cx: &Context<Assistant>) {
        if self.letting_go.take().is_some() {
            self.connection.read(cx).read_the_overview_only();
        }
    }
}

impl InTouch {
    pub fn keep_up(
        &mut self,
        desk: &Entity<Desk>,
        wanted: &[SavedPrinter],
        cx: &mut Context<Assistant>,
    ) {
        let shown = desk
            .read(cx)
            .connection()
            .map(|connection| connection.read(cx).address().clone());

        let gone = self
            .kept
            .extract_if(|address, _| {
                wanted.iter().all(|printer| printer.address.0 != *address)
                    || shown.as_ref() == Some(address)
            })
            .collect::<Vec<_>>();

        for (address, mut kept) in gone {
            if shown.as_ref() != Some(&address) {
                kept.read_no_more(cx);
            }
        }

        for printer in wanted {
            let _whoever_asks_is_told = self.reach(desk, printer, cx);
        }
    }

    pub fn reach(
        &mut self,
        desk: &Entity<Desk>,
        printer: &SavedPrinter,
        cx: &mut Context<Assistant>,
    ) -> Result<Entity<Connection>, LinkError> {
        let connection = desk.update(cx, |desk, cx| desk.follow(printer, cx))?;
        let address = &printer.address.0;
        let is_shown = desk.read(cx).connection() == Some(&connection);

        let is_kept = self
            .kept
            .get(address)
            .is_some_and(|kept| kept.connection == connection);

        if !is_shown && !is_kept {
            self.kept.insert(
                address.clone(),
                Kept {
                    connection: connection.clone(),
                    letting_go: None,
                },
            );
        }

        Ok(connection)
    }

    pub fn read_everything(&mut self, printer: &SavedPrinter, cx: &mut Context<Assistant>) {
        let address = printer.address.0.clone();

        if let Some(kept) = self.kept.get_mut(&address) {
            kept.connection.read(cx).read_everything();
            kept.letting_go = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(READ_NO_MORE_AFTER).await;

                let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                    if let Some(kept) = assistant.in_touch.kept.get_mut(&address) {
                        kept.read_no_more(cx);
                    }
                });
            }));
        }
    }
}

pub fn is_out_of_reach(connection: &Connection) -> bool {
    matches!(
        connection.standing(),
        Standing::Connecting { after: Some(_) } | Standing::Waiting { .. } | Standing::Closed
    )
}

pub fn takes_a_stop(connection: &Connection) -> bool {
    connection.read(Session::phase) != Phase::Offline
}

pub fn is_known_to_answer(connection: &Connection) -> bool {
    is_out_of_reach(connection)
        || !matches!(
            connection.read(Session::phase),
            Phase::Offline | Phase::Opening
        )
}

pub fn is_read(connection: &Connection) -> bool {
    is_out_of_reach(connection) || connection.read(Session::has_read_everything)
}

pub async fn until(
    connection: &Entity<Connection>,
    holds: impl Fn(&Connection) -> bool,
    cx: &mut AsyncApp,
) {
    let (told, stirs) = async_channel::bounded(1);
    let _heeding = cx.update(|cx| {
        let told_too = told.clone();

        [
            cx.subscribe(connection, move |_, _: &Heard, _| {
                let _one_is_enough = told.try_send(());
            }),
            cx.observe(connection, move |_, _| {
                let _one_is_enough = told_too.try_send(());
            }),
        ]
    });
    let executor = cx.background_executor().clone();
    let holding = async {
        while !connection.read_with(cx, |connection, _| holds(connection)) {
            if stirs.recv().await.is_err() {
                return;
            }
        }
    };

    let _it_is_looked_at_again_anyway = holding.with_timeout(SETTLED_WITHIN, &executor).await;
}

pub fn wants_signing_in(connection: &Connection) -> bool {
    connection.read(Session::wants_a_key)
        || connection
            .standing()
            .problem()
            .is_some_and(LinkError::is_answered_by_signing_in)
}

pub fn why_not_read(connection: &Connection, name: &str) -> Option<String> {
    let (phase, knows_everything, is_settled) = connection.read(|session| {
        (
            session.phase(),
            session.knows_everything(),
            session.has_read_everything(),
        )
    });

    if wants_signing_in(connection) {
        Some(format!(
            "{name} wants signing in, and tiller has no sign-in for it at hand. The person has to \
             open {name} in tiller's window once."
        ))
    } else if connection.stranger().is_some() {
        Some(format!(
            "What answers at the address of {name} does not look like that printer, so tiller asks \
             it nothing. The person has to open {name} in tiller's window and look."
        ))
    } else if phase == Phase::Offline && !knows_everything {
        Some(format!(
            "tiller has no connection to {name}. It may be switched off or out of reach."
        ))
    } else if !is_settled && !knows_everything {
        Some(format!(
            "tiller is still reading {name}. Ask again in a moment."
        ))
    } else {
        None
    }
}

pub fn in_short(connection: &Connection) -> &'static str {
    if wants_signing_in(connection) {
        WANTS_SIGNING_IN
    } else {
        connection.read(|session| session.summary().headline)
    }
}

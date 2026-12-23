use std::convert::Infallible;

use tokio::time::Instant;

use super::{
    announce::announce_root,
    metadata::{Reading, carry, forget, gcode_at},
};
use crate::{App, files::GCODES, gcodes::owed::Debt, turns::Urgency};

pub async fn pay(app: &App) -> Infallible {
    let mut not_told_of = 0;

    loop {
        app.gcodes().until_a_debt_is_due().await;

        while let Some(debt) = app.gcodes().next_debt(Instant::now()) {
            not_told_of += usize::from(changes_what_is_shown(app, debt).await);
        }

        if not_told_of > 0 && !app.gcodes().is_in_debt() {
            tracing::info!(
                files = not_told_of,
                "kept the metadata a fault of the store kept out"
            );
            announce_root(app, GCODES).await;

            not_told_of = 0;
        }
    }
}

async fn changes_what_is_shown(app: &App, debt: Debt) -> bool {
    match debt {
        Debt::Reading(path) => gcode_at(app, &path, Reading::IfChanged, Urgency::Whenever)
            .await
            .inspect_err(|error| tracing::warn!(%error, %path, "metadata was not read"))
            .ok()
            .flatten()
            .is_some_and(|gcode| gcode.is_newly_kept),

        Debt::Forgetting(path) => {
            forget(app, vec![path]).await;

            false
        }

        Debt::Carrying { from, to, action } => {
            carry(app, from, to, action).await;

            true
        }

        Debt::LookingOver => {
            app.gcodes().look_over();

            false
        }
    }
}

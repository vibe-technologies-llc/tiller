use std::time::Duration;

use gpui::{Context, Entity, Task};
use tiller_client::{FilmPart, Films, Session, with_token};
use tiller_link::{Errand, Fetch, Wanted};
use tiller_protocol::calls::access::GetOneShotToken;

use crate::connection::Connection;

const PATIENCE: Duration = Duration::from_secs(15);

pub fn measure_the_next<V: 'static>(
    connection: &Entity<Connection>,
    most: usize,
    is_done: impl FnOnce(&mut V, &mut Context<V>) + 'static,
    cx: &mut Context<V>,
) -> Option<Task<()>> {
    let mut probe = connection
        .read(cx)
        .read(|session| Films::next_to_measure(session, most))?;
    let connection = connection.downgrade();

    Some(cx.spawn(async move |this, cx| {
        while let Some(part) = probe.next() {
            let token = connection.update(cx, |connection, _| {
                connection
                    .read(Session::needs_a_token)
                    .then(|| connection.ask(&GetOneShotToken {}))
            });
            let Ok(token) = token else {
                return;
            };

            let path = probe.path().served_at();
            let path = match token {
                None => Some(path),
                Some(Ok(asked)) => asked
                    .answer()
                    .await
                    .ok()
                    .map(|token| with_token(&path, &token)),
                Some(Err(_)) => None,
            };

            let reading = path.and_then(|path| {
                connection
                    .read_with(cx, |connection, _| read(connection, path, part))
                    .ok()?
            });
            let bytes = match reading {
                Some(reading) => reading.finish().await.ok(),
                None => None,
            };

            match bytes {
                Some(bytes) => probe.took(&bytes),
                None => probe.failed(),
            }
        }

        let _the_page_may_be_gone = this.update(cx, |view, cx| {
            let _the_printer_may_be_gone =
                connection.update(cx, |connection, _| connection.film_was_measured(probe));

            is_done(view, cx);
        });
    }))
}

fn read(connection: &Connection, path: String, part: FilmPart) -> Option<Fetch> {
    let (address, pass) = connection.is_answering_at();
    let length = usize::try_from(part.length).ok()?;

    Fetch::start(Wanted {
        address: address.clone(),
        vouching: connection.vouching(),
        path,
        pass,
        largest: length,
        limit: PATIENCE,
        errand: Errand::Part {
            from: part.from,
            length,
        },
    })
    .ok()
}

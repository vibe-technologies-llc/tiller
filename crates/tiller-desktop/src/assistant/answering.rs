use gpui::AsyncApp;
use serde_json::{Value, json};
use tiller_client::Session;
use tiller_protocol::calls::{
    files::GetMetadata,
    history::{GetJobTotals, HistoryOrder, ListJobs},
};

use crate::{
    assistant::{
        asking::fits_a_root,
        files::{Reach, Trouble},
        reading,
        reply::Reply,
        tools::{Look, Request, Tool},
    },
    clock::{since_the_epoch, written_out},
};

const LONGEST_IN_SHORT: usize = 80;

pub fn at_once(session: &Session, look: &Look) -> Option<Result<Value, Trouble>> {
    Some(Ok(match look {
        Look::State => reading::state(session),
        Look::Temperatures { minutes } => reading::temperatures(session, *minutes),
        Look::Console { count, before } => reading::console(session, *count, *before),

        Look::Macros {
            containing,
            start,
            count,
        } => reading::macros(session, containing, *start, *count),

        Look::Mesh => {
            return Some(reading::mesh(session).ok_or_else(|| {
                Trouble::ours(
                    "No bed mesh is loaded. The printer may load one when a print starts, or \
                     have none.",
                )
            }));
        }

        Look::History { .. }
        | Look::Totals
        | Look::Files { .. }
        | Look::Details { .. }
        | Look::Check { .. }
        | Look::File { .. } => return None,
    }))
}

pub async fn after_asking(reach: Reach, look: Look, cx: &mut AsyncApp) -> Result<Value, Trouble> {
    match look {
        Look::History { start, count } => {
            let call = ListJobs {
                start: Some(start),
                limit: Some(count),
                order: Some(HistoryOrder::Desc),
                ..ListJobs::default()
            };

            Ok(reading::history(&reach.ask(&call, cx).await?, start))
        }

        Look::Totals => Ok(reading::totals(
            &reach.ask(&GetJobTotals::default(), cx).await?,
        )),

        Look::Files {
            root,
            containing,
            start,
            count,
        } => Ok(reading::files(
            reach.list(root, cx).await?,
            &containing,
            start,
            count,
        )),

        Look::Details { file } => {
            fits_a_root(&file).map_err(Trouble::Ours)?;

            let metadata = reach.ask(&GetMetadata { filename: file }, cx).await?;

            reach.look(|session| reading::details(session, &metadata), cx)
        }

        Look::Check { file, start, count } => {
            Ok(reading::check(&reach.check(&file, cx).await?, start, count))
        }

        Look::File {
            root,
            file,
            from_byte,
            bytes,
        } => reach.read(root, &file, from_byte, bytes, cx).await,

        Look::State
        | Look::Temperatures { .. }
        | Look::Console { .. }
        | Look::Macros { .. }
        | Look::Mesh => Err(Trouble::ours("The question was asked the wrong way round.")),
    }
}

pub fn reply(printer: &str, found: Result<Value, Trouble>) -> Reply {
    match found {
        Ok(mut data) => {
            let read_at = written_out(since_the_epoch()).unwrap_or_default();

            data["printer"] = json!(printer);
            data["read_at"] = json!(read_at);

            Reply::done(format!("Read from {printer} at {read_at}.")).with(data)
        }

        Err(trouble) => trouble.reply(""),
    }
}

pub fn in_short(tool: Tool, request: &Request) -> String {
    let about = match request {
        Request::Look { at, .. } => match at {
            Look::Details { file } | Look::Check { file, .. } => Some(file.clone()),
            Look::File { root, file, .. } => Some(format!("{}/{file}", root.name())),
            _ => None,
        },
        Request::Search(words) => Some(words.clone()),
        _ => None,
    };

    match about {
        Some(about) => format!(
            "{}: {}",
            tool.title(),
            super::foreign::bounded(&super::shown(&about), LONGEST_IN_SHORT)
        ),
        None => tool.title().to_owned(),
    }
}

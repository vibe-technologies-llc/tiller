use std::path::Path;

use serde::Serialize;
use serde_json::{Value, json};
use tiller_firmware::Snapshot;
use tiller_protocol::{
    KlippyState,
    calls::printer::{ObjectSelection, ObjectStatus, PrinterInfo},
};

use crate::{
    KlippyError, SocketReader, SocketWriter, board::NoParams, klippy::Query, link::without_nulls,
    message::Message, selection::Selection, socket::connect,
};

pub async fn glance_at(path: &Path, objects: ObjectSelection) -> Result<Snapshot, KlippyError> {
    let (reader, writer) = connect(path).await?;
    let peer = reader.peer();

    let mut questions = Questions {
        reader,
        writer,
        last_id: 0,
    };

    let info = questions.ask("info", &NoParams {}).await?;
    let info = serde_json::from_value::<PrinterInfo>(without_nulls(info))?;

    let mut seen = Snapshot {
        state: info.state,
        reason: info.state_message.clone(),
        peer,
        info: Some(info),
        ..Snapshot::default()
    };

    if seen.state == KlippyState::Ready {
        let query = Query {
            objects: Selection::from(objects),
        };
        let told = questions.ask("objects/query", &query).await?;
        let told = serde_json::from_value::<ObjectStatus>(told)?;

        seen.eventtime = told.eventtime;
        seen.status = told.status;
    }

    Ok(seen)
}

#[derive(Debug)]
struct Questions {
    reader: SocketReader,
    writer: SocketWriter,
    last_id: u64,
}

impl Questions {
    async fn ask(&mut self, method: &str, params: &impl Serialize) -> Result<Value, KlippyError> {
        self.last_id += 1;

        let question = json!({"id": self.last_id, "method": method, "params": params});

        self.writer.send(question.to_string().as_bytes()).await?;

        loop {
            if let Message::Reply { id, outcome } = Message::read(&self.reader.next().await?)?
                && id == self.last_id
            {
                return Ok(outcome?);
            }
        }
    }
}

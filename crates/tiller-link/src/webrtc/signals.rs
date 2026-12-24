use async_channel::bounded;
use tiller_client::with_token;
use tiller_protocol::calls::webcams::{
    FromAStreamer, FromAViewer, Signalling, SignallingError, WebRtcSession,
};

use super::WebRtcCall;
use crate::{
    LinkError,
    fetch::{Answered, CREATED, Errand, OK, Request, exchange, nothing_there},
    trust::Trust,
};

pub async fn say(
    call: &WebRtcCall,
    trust: &Trust,
    said: &FromAViewer,
) -> Result<(FromAStreamer, Option<WebRtcSession>), LinkError> {
    let not_understood = |source| LinkError::SignalNotUnderstood {
        address: call.address.clone(),
        source,
    };

    let errand = Errand::Hand {
        kind: call.signalling.kind().to_owned(),
        body: said.written(call.signalling).into_bytes(),
    };
    let answered = ask(call, trust, &call.path, &errand).await?;

    match answered.status {
        OK | CREATED => {}
        404 | 410 => return Err(nothing_there(&call.address, &call.path)),
        _ => return Err(answered.refusal(&call.address)),
    }

    let body = str::from_utf8(&answered.body)
        .map_err(|_| not_understood(SignallingError::UnfitDescription))?;
    let heard = FromAStreamer::read(call.signalling, said, body).map_err(not_understood)?;

    let session = answered
        .location
        .as_deref()
        .filter(|_| call.signalling.is_ended_by_the_viewer())
        .and_then(|location| WebRtcSession::located(location).ok());

    Ok((heard, session))
}

pub async fn end(call: &WebRtcCall, trust: &Trust, session: &WebRtcSession) {
    let path = call.signalling.address_of(&call.path, session);

    let _the_streamer_ends_it_by_itself_in_a_while = ask(call, trust, &path, &Errand::Remove).await;
}

async fn ask(
    call: &WebRtcCall,
    trust: &Trust,
    path: &str,
    errand: &Errand,
) -> Result<Answered, LinkError> {
    let path = let_in(call, path).await?;

    exchange(
        &Request {
            address: &call.address,
            path: &path,
            pass: call.pass.as_ref(),
            errand,
            largest: Signalling::LARGEST_MESSAGE,
            limit: call.answers_within,
        },
        trust,
    )
    .await
}

async fn let_in(call: &WebRtcCall, path: &str) -> Result<String, LinkError> {
    let Some(tokens) = &call.tokens else {
        return Ok(path.to_owned());
    };
    let (hands_over, token) = bounded(1);

    tokens
        .send(hands_over)
        .await
        .map_err(|_| LinkError::NoToken)?;

    let token = token.recv().await.map_err(|_| LinkError::NoToken)?;

    Ok(with_token(path, &token))
}

use std::sync::Arc;

use tokio::time::sleep;

use crate::{
    KlippyError, SocketReader, SocketWriter, backoff::Backoff, link::Link, socket::connect,
};

pub async fn keep_connected(link: Arc<Link>) {
    let mut backoff = Backoff::default();

    loop {
        let end = match connect(&link.path).await {
            Ok((reader, writer)) => follow(&link, reader, writer).await,
            Err(error) => error,
        };

        if link.is_settled() {
            backoff = Backoff::default();
        }

        link.closed(&end);
        sleep(backoff.wait()).await;
    }
}

async fn follow(link: &Link, reader: SocketReader, writer: SocketWriter) -> KlippyError {
    link.opened(reader.listening_process());

    tokio::select! {
        end = read_all(link, reader) => end,
        never = write_all(link, writer) => never,
    }
}

async fn read_all(link: &Link, mut reader: SocketReader) -> KlippyError {
    loop {
        let received = match reader.next().await {
            Ok(message) => link.receive(&message),
            Err(error) => Err(error),
        };

        if let Err(error) = received {
            return error;
        }
    }
}

async fn write_all(link: &Link, mut writer: SocketWriter) -> ! {
    loop {
        let message = link.calls.next_message().await;

        if writer.send(&message).await.is_err() {
            leave_the_last_replies_to_the_reader().await;
        }
    }
}

async fn leave_the_last_replies_to_the_reader() -> ! {
    std::future::pending().await
}

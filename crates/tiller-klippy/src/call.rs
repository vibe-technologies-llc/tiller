use std::{
    pin::Pin,
    task::{Context, Poll, ready},
};

use tiller_firmware::FirmwareError;
use tokio::sync::oneshot;

use crate::{Klippy, calls::Reply};

#[derive(Debug)]
#[must_use = "a call is taken back when it is dropped"]
pub struct Call {
    pub(crate) klippy: Klippy,
    pub(crate) id: u64,
    pub(crate) reply: oneshot::Receiver<Reply>,
}

impl Future for Call {
    type Output = Reply;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context) -> Poll<Reply> {
        let reply = ready!(Pin::new(&mut self.reply).poll(context));

        Poll::Ready(reply.unwrap_or(Err(FirmwareError::HungUp)))
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.klippy.link.calls.give_up(self.id);
    }
}

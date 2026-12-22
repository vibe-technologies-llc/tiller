use std::{
    future::{Future, poll_fn},
    task::Poll,
};

use tokio::task::JoinHandle;

pub enum Started<T> {
    Finished(T),
    Running(JoinHandle<T>),
}

pub async fn start_in_turn<F>(work: F) -> Started<F::Output>
where
    F: Future<Output: Send> + Send + 'static,
{
    let mut work = Box::pin(work);

    match poll_fn(|context| Poll::Ready(work.as_mut().poll(context))).await {
        Poll::Ready(output) => Started::Finished(output),
        Poll::Pending => Started::Running(tokio::spawn(work)),
    }
}

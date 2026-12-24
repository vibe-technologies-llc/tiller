use std::{
    pin::pin,
    task::{Context, Poll, Waker},
};

pub fn begin(errand: impl Future<Output = ()> + 'static) {
    at_once(errand);
}

pub fn at_once<T>(errand: impl Future<Output = T>) -> T {
    match pin!(errand).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(outcome) => outcome,
        Poll::Pending => panic!("nothing it waits for ever comes"),
    }
}

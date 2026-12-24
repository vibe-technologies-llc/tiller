use std::{cell::RefCell, collections::VecDeque, future::ready, rc::Rc};

use tiller_client::ViewerError;

type Pieces = VecDeque<Result<Vec<u8>, ViewerError>>;

thread_local! {
    static SERVED: RefCell<Option<Result<Pieces, ViewerError>>> = const { RefCell::new(None) };
    static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

pub struct CallOff(Rc<RefCell<bool>>);

pub struct Stream {
    pieces: Pieces,
    size: Option<u64>,
}

impl CallOff {
    pub fn new() -> Self {
        Self(Rc::default())
    }
}

impl Drop for CallOff {
    fn drop(&mut self) {
        *self.0.borrow_mut() = true;
    }
}

impl Stream {
    pub fn serves(pieces: Result<Vec<Result<&str, ViewerError>>, ViewerError>) {
        let pieces = pieces.map(|pieces| {
            pieces
                .into_iter()
                .map(|piece| piece.map(|piece| piece.as_bytes().to_vec()))
                .collect()
        });

        SERVED.set(Some(pieces));
    }

    pub fn asked() -> Vec<String> {
        ASKED.with_borrow(Clone::clone)
    }

    pub async fn open(address: &str, _: &CallOff) -> Result<Self, ViewerError> {
        ASKED.with_borrow_mut(|asked| asked.push(address.to_owned()));

        let pieces = ready(SERVED.take()).await.ok_or(ViewerError::Gone)??;
        let size = pieces
            .iter()
            .flatten()
            .map(|piece| piece.len() as u64)
            .sum();

        Ok(Self {
            pieces,
            size: Some(size),
        })
    }

    pub fn size(&self) -> Option<u64> {
        self.size
    }

    pub async fn next(&mut self) -> Result<Option<Vec<u8>>, ViewerError> {
        ready(self.pieces.pop_front().transpose()).await
    }
}

pub async fn let_the_page_live() {
    ready(()).await;
}

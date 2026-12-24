use async_channel::{Receiver, Sender, bounded};

const MOST_WAITING: usize = 8;

#[derive(Clone, Debug)]
pub struct Pieces(Sender<Vec<u8>>);

impl PartialEq for Pieces {
    fn eq(&self, other: &Self) -> bool {
        self.0.same_channel(&other.0)
    }
}

impl Eq for Pieces {}

impl Pieces {
    pub fn handed_over() -> (Self, Receiver<Vec<u8>>) {
        let (hands, takes) = bounded(MOST_WAITING);

        (Self(hands), takes)
    }

    pub(super) async fn hand_over(&self, piece: &[u8]) -> bool {
        self.0.send(piece.to_vec()).await.is_ok()
    }

    pub(super) fn are_all_there(&self) {
        self.0.close();
    }
}

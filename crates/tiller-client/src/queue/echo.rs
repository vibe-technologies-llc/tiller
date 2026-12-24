use super::{PrintQueue, QueueDeed};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QueueEcho {
    id: String,
    is_a_move: bool,
    before: String,
}

impl QueueEcho {
    pub fn of(queue: &PrintQueue, deed: QueueDeed, id: &str) -> Self {
        Self::listening(queue, deed.moves(), id)
    }

    pub fn of_a_drop(queue: &PrintQueue, id: &str) -> Self {
        Self::listening(queue, true, id)
    }

    pub fn heard(&self, queue: &PrintQueue) -> Option<String> {
        let now = words(queue, self.is_a_move, &self.id);

        (now != self.before).then_some(now)
    }

    fn listening(queue: &PrintQueue, is_a_move: bool, id: &str) -> Self {
        Self {
            id: id.to_owned(),
            is_a_move,
            before: words(queue, is_a_move, id),
        }
    }
}

fn words(queue: &PrintQueue, is_a_move: bool, id: &str) -> String {
    if is_a_move {
        queue.place_in_words(id)
    } else {
        queue.count_in_words(id)
    }
}

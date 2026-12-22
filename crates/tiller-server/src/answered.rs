use tokio::sync::watch;

#[derive(Debug)]
pub struct Answering {
    _until_dropped: watch::Sender<()>,
}

#[derive(Clone, Debug)]
pub struct Answered(watch::Receiver<()>);

pub fn answering() -> (Answering, Answered) {
    let (sender, receiver) = watch::channel(());

    (
        Answering {
            _until_dropped: sender,
        },
        Answered(receiver),
    )
}

impl Answered {
    pub async fn wait(mut self) {
        while self.0.changed().await.is_ok() {}
    }
}

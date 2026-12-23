use std::sync::Arc;

use async_channel::Receiver;
use tiller_client::{Changes, CloudflarePass};

use crate::{Standing, shared::Shared};

pub struct Updates {
    shared: Arc<Shared>,
    woken: Receiver<()>,
}

#[derive(Clone, Debug)]
pub struct News {
    pub standing: Option<Standing>,
    pub changes: Changes,
    pub pass: Option<PassNews>,
}

#[derive(Clone, Debug)]
pub enum PassNews {
    Renewed(CloudflarePass),
    Over,
}

impl News {
    fn is_empty(&self) -> bool {
        self.standing.is_none() && self.changes.is_empty() && self.pass.is_none()
    }
}

impl Updates {
    pub(crate) fn new(shared: Arc<Shared>, woken: Receiver<()>) -> Self {
        Self { shared, woken }
    }

    pub async fn next(&self) -> Option<News> {
        loop {
            self.woken.recv().await.ok()?;

            if let Some(news) = self.collect() {
                return Some(news);
            }
        }
    }

    pub fn next_blocking(&self) -> Option<News> {
        loop {
            self.woken.recv_blocking().ok()?;

            if let Some(news) = self.collect() {
                return Some(news);
            }
        }
    }

    fn collect(&self) -> Option<News> {
        let news = self.shared.take_news();

        (!news.is_empty()).then_some(news)
    }
}

use tiller_link::{AccessState, Address, SignIn};
use tokio::{net::TcpStream, sync::mpsc, time::timeout};

use crate::pretend::{Client, PATIENCE};

pub struct PretendAccess {
    pub port: u16,
    access: tiller_link::PretendAccess,
    let_through: mpsc::UnboundedReceiver<TcpStream>,
}

impl PretendAccess {
    pub async fn start() -> Self {
        let (access, let_through) = tiller_link::PretendAccess::start_accepting().await;

        Self {
            port: access.port,
            access,
            let_through,
        }
    }

    pub fn address(&self) -> Address {
        self.access.address()
    }

    pub fn set<T>(&self, change: impl FnOnce(&mut AccessState) -> T) -> T {
        self.access.set(change)
    }

    pub async fn accept(&mut self) -> Client {
        let stream = timeout(PATIENCE, self.let_through.recv())
            .await
            .unwrap()
            .unwrap();

        Client::welcome(stream).await
    }

    pub async fn accept_and_open(&mut self) -> Client {
        let mut client = self.accept().await;

        client.answer_until("server.gcode_store").await;
        client
    }

    pub fn somebody_signs_in(&self, page: &str) -> String {
        self.access.somebody_signs_in(page)
    }

    pub fn sign_in(&self) -> SignIn {
        self.access.sign_in()
    }

    pub fn sign_in_by_app_link(&self, app_link: &str) -> SignIn {
        self.access.sign_in_by_app_link(app_link)
    }
}

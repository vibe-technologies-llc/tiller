use tokio::net::{TcpListener, TcpSocket};

pub struct HeldPort {
    pub number: u16,
    _held: TcpSocket,
}

impl HeldPort {
    pub fn take() -> Self {
        let held = TcpSocket::new_v4().unwrap();

        held.set_reuseaddr(true).unwrap();
        held.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        Self {
            number: held.local_addr().unwrap().port(),
            _held: held,
        }
    }

    pub fn listen(&self) -> TcpListener {
        let socket = TcpSocket::new_v4().unwrap();

        socket.set_reuseaddr(true).unwrap();
        socket.bind(([127, 0, 0, 1], self.number).into()).unwrap();
        socket.listen(16).unwrap()
    }
}

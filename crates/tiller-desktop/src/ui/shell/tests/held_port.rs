use tokio::net::TcpSocket;

pub struct HeldPort {
    pub number: u16,
    _held: Option<TcpSocket>,
}

impl HeldPort {
    pub fn take() -> Self {
        let socket = TcpSocket::new_v4().unwrap();

        socket.set_reuseaddr(true).unwrap();
        socket.bind("127.0.0.1:0".parse().unwrap()).unwrap();

        Self {
            number: socket.local_addr().unwrap().port(),
            _held: cfg!(target_os = "linux").then_some(socket),
        }
    }
}

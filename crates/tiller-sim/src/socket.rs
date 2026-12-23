use std::{
    collections::BTreeMap,
    fs,
    io::{self, ErrorKind},
    os::unix::{
        fs::{FileTypeExt, MetadataExt},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    task::{Context, Poll, Waker},
};

use tokio::net::UnixListener as WatchedListener;

use crate::{
    connection::ConnectionId,
    error::SimError,
    link::{Health, Link},
    printer::{Arrival, Effect, Host, SimulatedPrinter},
};

#[derive(Debug)]
pub struct Socket {
    path: PathBuf,
    pub printer: SimulatedPrinter,
    listener: Option<Listener>,
    links: BTreeMap<ConnectionId, Link>,
    last_connection: u64,
    driver: Option<Waker>,
    has_heard: bool,
    is_silent: bool,
    fault: Option<SimError>,
}

impl Socket {
    pub fn open(path: PathBuf, gcodes: PathBuf, arrival: Arrival) -> Result<Self, SimError> {
        let listener = listen(&path)?;
        let owner = fs::metadata(&path).map_err(|source| SimError::Listen {
            path: path.clone(),
            source,
        })?;
        let host = Host {
            process: std::process::id(),
            user: owner.uid(),
            group: owner.gid(),
        };

        Ok(Self {
            path,
            printer: SimulatedPrinter::new(gcodes, host, arrival),
            listener: Some(listener),
            links: BTreeMap::new(),
            last_connection: 0,
            driver: None,
            has_heard: false,
            is_silent: false,
            fault: None,
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn connection_count(&self) -> usize {
        self.links.len()
    }

    pub fn catch_up(&mut self) {
        if self.is_silent {
            return;
        }

        self.accept();

        for connection in self.connections() {
            let health = self
                .links
                .get_mut(&connection)
                .map_or(Health::Open, Link::read);

            self.take_in(connection, health);
        }

        if self.links.values().any(Link::has_backlog) {
            self.wake_driver();
        }
    }

    pub fn poll(&mut self, context: &mut Context) -> bool {
        self.driver = Some(context.waker().clone());

        if self.is_silent {
            return false;
        }

        self.poll_accept(context);

        for connection in self.connections() {
            let health = self
                .links
                .get_mut(&connection)
                .map_or(Health::Open, |link| link.poll_read(context));

            self.take_in(connection, health);
        }

        for connection in self.connections() {
            let health = self
                .links
                .get_mut(&connection)
                .map_or(Health::Open, |link| link.poll_write(context));

            if health == Health::Closed {
                self.drop_connection(connection);
            }
        }

        std::mem::take(&mut self.has_heard)
    }

    pub fn apply(&mut self) -> Result<(), SimError> {
        self.apply_effects();
        self.wake_driver();

        self.fault.take().map_or(Ok(()), Err)
    }

    pub fn fall_silent(&mut self) {
        self.is_silent = true;
    }

    pub fn speak_again(&mut self) {
        self.is_silent = false;
        self.wake_driver();
    }

    pub fn drop_connections(&mut self) {
        for connection in self.connections() {
            self.drop_connection(connection);
        }
    }

    pub fn close(&mut self) {
        self.drop_connections();
        self.listener = None;
    }

    fn wake_driver(&mut self) {
        if let Some(driver) = self.driver.take() {
            driver.wake();
        }
    }

    fn connections(&self) -> Vec<ConnectionId> {
        self.links.keys().copied().collect()
    }

    fn drop_connection(&mut self, connection: ConnectionId) {
        self.links.remove(&connection);
        self.printer.closed(connection);
    }

    fn take_in(&mut self, connection: ConnectionId, health: Health) {
        let messages = self
            .links
            .get_mut(&connection)
            .map_or_default(Link::take_messages);

        self.has_heard |= !messages.is_empty() || health == Health::Closed;

        for message in messages {
            self.printer.receive(connection, &message);
        }

        self.apply_effects();

        if health == Health::Closed {
            self.drop_connection(connection);
        }
    }

    fn apply_effects(&mut self) {
        for effect in self.printer.take_effects() {
            match effect {
                Effect::Send {
                    connection,
                    message,
                } => {
                    if let Some(link) = self.links.get_mut(&connection) {
                        link.queue(message.to_string().as_bytes());
                    }
                }

                Effect::Vanish => {
                    self.write();
                    self.links.clear();
                    self.listener = None;
                }

                Effect::Appear => match listen(&self.path) {
                    Ok(listener) => self.listener = Some(listener),
                    Err(error) => self.fault = Some(error),
                },
            }
        }

        self.write();
    }

    fn write(&mut self) {
        if self.is_silent {
            return;
        }

        for connection in self.connections() {
            let health = self
                .links
                .get_mut(&connection)
                .map_or(Health::Open, Link::write);

            if health == Health::Closed {
                self.drop_connection(connection);
            }
        }
    }

    fn accept(&mut self) {
        loop {
            match self.listener.as_ref().map(Listener::accept) {
                Some(Ok(stream)) => self.greet(stream),
                Some(Err(error)) if error.kind() == ErrorKind::Interrupted => {}
                Some(Err(_)) | None => return,
            }
        }
    }

    fn poll_accept(&mut self, context: &mut Context) {
        while let Some(listener) = &self.listener
            && let Poll::Ready(Ok(stream)) = listener.poll_accept(context)
        {
            self.greet(stream);
        }
    }

    fn greet(&mut self, stream: UnixStream) {
        let Ok(link) = Link::new(stream) else {
            return;
        };

        self.last_connection += 1;
        self.has_heard = true;

        let connection = ConnectionId(self.last_connection);

        self.links.insert(connection, link);
        self.printer.opened(connection);
    }
}

#[derive(Debug)]
struct Listener {
    direct: UnixListener,
    watched: WatchedListener,
}

impl Listener {
    fn bind(path: &Path) -> io::Result<Self> {
        let direct = UnixListener::bind(path)?;

        direct.set_nonblocking(true)?;

        Ok(Self {
            watched: WatchedListener::from_std(direct.try_clone()?)?,
            direct,
        })
    }

    fn accept(&self) -> io::Result<UnixStream> {
        self.direct.accept().map(|(stream, _)| stream)
    }

    fn poll_accept(&self, context: &mut Context) -> Poll<io::Result<UnixStream>> {
        self.watched
            .poll_accept(context)
            .map(|accepted| accepted.and_then(|(stream, _)| stream.into_std()))
    }
}

fn listen(path: &Path) -> Result<Listener, SimError> {
    if fs::symlink_metadata(path).is_ok_and(|entry| entry.file_type().is_socket()) {
        if UnixStream::connect(path).is_ok() {
            return Err(SimError::SocketInUse {
                path: path.to_owned(),
            });
        }

        fs::remove_file(path).map_err(|source| SimError::Listen {
            path: path.to_owned(),
            source,
        })?;
    }

    Listener::bind(path).map_err(|source| SimError::Listen {
        path: path.to_owned(),
        source,
    })
}

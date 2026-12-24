mod foreground;
mod private;

use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::{self, Read as _, Write as _},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::Path,
    process,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use async_channel::{Receiver, Sender};
use subtle::ConstantTimeEq as _;
use tiller_client::Page;

use crate::{
    assistant::{FULL, OFF, WELCOME},
    error::DesktopError,
};

const LOCK_FILE: &str = "desktop.lock";
const DOOR_FILE: &str = "desktop.door";
const UNFINISHED_DOOR_FILE: &str = "desktop.door.new";

const RAISE: &str = "raise";
const RAISED: &str = "raised";
const STAY: &str = "stay";
const HERE: &str = "here";
const ASSISTANT: &str = "assistant";
const LONGEST_LINE: usize = 128;
const KEY_BYTES: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Timing {
    pub patience: Duration,
    pub between_looks: Duration,
    pub a_caller_speaks_within: Duration,
    pub the_window_answers_within: Duration,
}

impl Timing {
    pub const USUAL: Self = Self {
        patience: Duration::from_secs(5),
        between_looks: Duration::from_millis(50),
        a_caller_speaks_within: Duration::from_secs(1),
        the_window_answers_within: Duration::from_secs(2),
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrival {
    Raise(Option<Page>),
    InTheTray,
}

pub enum Claim {
    Ours(Door),
    AlreadyOpen,
}

pub struct Door {
    lock: File,
    listener: TcpListener,
    key: String,
    timing: Timing,
}

pub struct Knocks {
    _lock: File,
    knocks: Receiver<Knock>,
}

pub enum Knock {
    Raise(Raise),
    Stay(Stay),
    Assistant(TcpStream),
}

pub struct Raise {
    pub page: Option<Page>,
    answered: mpsc::SyncSender<()>,
}

pub struct Stay {
    answered: mpsc::SyncSender<()>,
}

#[derive(Debug)]
pub enum NotLetIn {
    NobodyThere,
    SwitchedOff,
    Full,
    Silent(io::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wish {
    Raise(Option<Page>),
    Stay,
    Assistant,
}

struct Address {
    port: u16,
    process: u32,
    key: String,
}

pub fn claim(folder: &Path, arrival: Arrival, timing: Timing) -> Result<Claim, DesktopError> {
    let given_up_at = Instant::now() + timing.patience;
    let path = folder.join(LOCK_FILE);
    let unusable = |source| DesktopError::LockUnusable {
        path: path.clone(),
        source,
    };

    let lock = fs::create_dir_all(folder)
        .and_then(|()| {
            OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(&path)
        })
        .map_err(unusable)?;

    loop {
        match lock.try_lock() {
            Ok(()) => return Door::hang(folder, lock, timing).map(Claim::Ours),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(source)) => return Err(unusable(source)),
        }

        if knock(folder, arrival, given_up_at).is_ok() {
            return Ok(Claim::AlreadyOpen);
        }

        if Instant::now() >= given_up_at {
            return Err(DesktopError::OpenWindowSilent {
                folder: folder.to_owned(),
            });
        }

        thread::sleep(timing.between_looks);
    }
}

impl Door {
    fn hang(folder: &Path, lock: File, timing: Timing) -> Result<Self, DesktopError> {
        let listener =
            TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(DesktopError::NotListening)?;
        let port = listener
            .local_addr()
            .map_err(DesktopError::NotListening)?
            .port();

        let mut bytes = [0; KEY_BYTES];

        getrandom::fill(&mut bytes)?;

        let key = format!("{:032x}", u128::from_ne_bytes(bytes));
        let address = Address {
            port,
            process: process::id(),
            key: key.clone(),
        };

        address
            .write(folder)
            .map_err(|source| DesktopError::DoorNotWritten {
                path: folder.join(DOOR_FILE),
                source,
            })?;

        Ok(Self {
            lock,
            listener,
            key,
            timing,
        })
    }

    pub fn open(self) -> Knocks {
        let (told, knocks) = async_channel::unbounded();
        let Self {
            lock,
            listener,
            key,
            timing,
        } = self;

        thread::spawn(move || {
            while !told.is_closed() {
                match listener.accept() {
                    Ok((caller, _)) => {
                        let _a_stranger_is_sent_away = let_in(caller, &key, &told, timing);
                    }

                    Err(_) => thread::sleep(timing.between_looks),
                }
            }
        });

        Knocks {
            _lock: lock,
            knocks,
        }
    }
}

impl Knocks {
    pub async fn next(&self) -> Option<Knock> {
        self.knocks.recv().await.ok()
    }
}

impl Raise {
    pub fn answer(self) {
        let _the_caller_may_have_given_up = self.answered.send(());
    }
}

impl Stay {
    pub fn answer(self) {
        let _the_caller_may_have_given_up = self.answered.send(());
    }
}

impl Address {
    fn write(&self, folder: &Path) -> io::Result<()> {
        let unfinished = folder.join(UNFINISHED_DOOR_FILE);

        match fs::remove_file(&unfinished) {
            Err(problem) if problem.kind() != io::ErrorKind::NotFound => return Err(problem),
            _ => {}
        }

        let Self { port, process, key } = self;

        private::create(&unfinished)?.write_all(format!("{port} {process} {key}").as_bytes())?;
        fs::rename(&unfinished, folder.join(DOOR_FILE))
    }

    fn read(folder: &Path) -> io::Result<Self> {
        let text = fs::read_to_string(folder.join(DOOR_FILE))?;

        Self::parse(&text).ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    fn parse(text: &str) -> Option<Self> {
        let mut words = text.split(' ');

        let address = Self {
            port: words.next()?.parse().ok()?,
            process: words.next()?.parse().ok()?,
            key: words.next()?.to_owned(),
        };

        words.next().is_none().then_some(address)
    }
}

fn let_in(
    mut caller: TcpStream,
    key: &str,
    told: &Sender<Knock>,
    timing: Timing,
) -> io::Result<()> {
    let line = read_line(&mut caller, Instant::now() + timing.a_caller_speaks_within)?;
    let is_gone = |_| io::ErrorKind::BrokenPipe;

    let (answered, answer) = mpsc::sync_channel(1);
    let reply = match asked_for(&line, key)? {
        Wish::Raise(page) => {
            told.try_send(Knock::Raise(Raise { page, answered }))
                .map_err(is_gone)?;
            RAISED
        }

        Wish::Stay => {
            told.try_send(Knock::Stay(Stay { answered }))
                .map_err(is_gone)?;
            HERE
        }

        Wish::Assistant => {
            caller.set_read_timeout(None)?;
            caller.set_write_timeout(Some(timing.a_caller_speaks_within))?;
            told.try_send(Knock::Assistant(caller)).map_err(is_gone)?;

            return Ok(());
        }
    };

    answer
        .recv_timeout(timing.the_window_answers_within)
        .map_err(|_| io::ErrorKind::TimedOut)?;

    caller.set_write_timeout(Some(timing.a_caller_speaks_within))?;
    caller.write_all(format!("{reply}\n").as_bytes())
}

fn asked_for(line: &str, key: &str) -> io::Result<Wish> {
    let refused = || io::Error::from(io::ErrorKind::PermissionDenied);

    let (shown_key, wish) = line.split_once(' ').ok_or_else(refused)?;
    let is_one_of_us = bool::from(shown_key.as_bytes().ct_eq(key.as_bytes()));

    match wish.split_once(' ') {
        _ if !is_one_of_us => Err(refused()),
        None if wish == RAISE => Ok(Wish::Raise(None)),
        None if wish == STAY => Ok(Wish::Stay),
        None if wish == ASSISTANT => Ok(Wish::Assistant),

        Some((RAISE, page)) => Page::from_slug(page)
            .map(|page| Wish::Raise(Some(page)))
            .ok_or_else(refused),

        _ => Err(refused()),
    }
}

fn knock(folder: &Path, arrival: Arrival, given_up_at: Instant) -> io::Result<()> {
    let Address { port, process, key } = Address::read(folder)?;
    let door = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let (wish, expected) = match arrival {
        Arrival::Raise(None) => (RAISE.to_owned(), RAISED),
        Arrival::Raise(Some(page)) => (format!("{RAISE} {}", page.slug()), RAISED),
        Arrival::InTheTray => (STAY.to_owned(), HERE),
    };

    let mut stream = TcpStream::connect_timeout(&door, left_until(given_up_at)?)?;

    if matches!(arrival, Arrival::Raise(_)) {
        foreground::hand_over_to(process);
    }

    stream.set_write_timeout(Some(left_until(given_up_at)?))?;
    stream.write_all(format!("{key} {wish}\n").as_bytes())?;

    if read_line(&mut stream, given_up_at)? == expected {
        Ok(())
    } else {
        Err(io::ErrorKind::InvalidData.into())
    }
}

pub fn visit(folder: &Path, timing: Timing) -> Result<TcpStream, NotLetIn> {
    let given_up_at = Instant::now() + timing.patience;

    if !is_somebody_there(folder) {
        return Err(NotLetIn::NobodyThere);
    }

    let (stream, answer) = ask_to_come_in(folder, given_up_at).map_err(NotLetIn::Silent)?;

    match answer.as_str() {
        WELCOME => Ok(stream),
        OFF => Err(NotLetIn::SwitchedOff),
        FULL => Err(NotLetIn::Full),
        _ => Err(NotLetIn::Silent(io::ErrorKind::InvalidData.into())),
    }
}

fn ask_to_come_in(folder: &Path, given_up_at: Instant) -> io::Result<(TcpStream, String)> {
    let Address { port, key, .. } = Address::read(folder)?;
    let door = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&door, left_until(given_up_at)?)?;

    stream.set_write_timeout(Some(left_until(given_up_at)?))?;
    stream.write_all(format!("{key} {ASSISTANT}\n").as_bytes())?;

    let answer = read_line(&mut stream, given_up_at)?;

    stream.set_read_timeout(None)?;
    Ok((stream, answer))
}

fn is_somebody_there(folder: &Path) -> bool {
    OpenOptions::new()
        .write(true)
        .open(folder.join(LOCK_FILE))
        .is_ok_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock)))
}

fn read_line(stream: &mut TcpStream, given_up_at: Instant) -> io::Result<String> {
    let mut heard = [0; LONGEST_LINE];
    let mut length = 0;

    loop {
        stream.set_read_timeout(Some(left_until(given_up_at)?))?;

        let count = stream.read(&mut heard[length..])?;

        if count == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }

        length += count;

        if let Some(end) = heard[..length].iter().position(|byte| *byte == b'\n') {
            return str::from_utf8(&heard[..end])
                .map(str::to_owned)
                .map_err(|_| io::ErrorKind::InvalidData.into());
        }
    }
}

fn left_until(moment: Instant) -> io::Result<Duration> {
    let left = moment.saturating_duration_since(Instant::now());

    if left.is_zero() {
        Err(io::ErrorKind::TimedOut.into())
    } else {
        Ok(left)
    }
}

#[cfg(test)]
mod tests;

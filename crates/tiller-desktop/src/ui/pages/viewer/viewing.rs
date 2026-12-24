use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use gpui::{AsyncApp, Context, Entity, Subscription, Task, WeakEntity};
use tiller_client::{
    DecodedFile, Decoding, Depth, FilePath, Session, SessionOptions, Topic, Viewer, ViewerError,
    ViewerRoom,
};
use tiller_link::{Carry, LinkError, Load, Pieces};
use tiller_protocol::calls::server::ClientKind;

use crate::{
    clock::since_the_epoch,
    connection::{Connection, Feed, Heard},
    errand::{ErrandError, set_off},
};

const BETWEEN_LOOKS: Duration = Duration::from_millis(250);

pub struct Viewing {
    viewer: Viewer,
    listens: Listens,
    under_way: Option<Task<()>>,
}

enum Listens {
    To {
        connection: Entity<Connection>,
        _following: Subscription,
    },
    ToNobody(Box<Session>),
}

impl Viewing {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        let following = cx.subscribe(connection, |viewing: &mut Self, _, Heard(changes), cx| {
            if Feed::Printer.is_touched_by(changes) || changes.is_about(Topic::Files) {
                viewing.change(|_| {}, cx);
            }
        });

        Self {
            viewer: Viewer::within(ViewerRoom::Computer),
            listens: Listens::To {
                connection: connection.clone(),
                _following: following,
            },
            under_way: None,
        }
    }

    pub fn an_example(viewer: Viewer) -> Self {
        let options = SessionOptions::new("example", "1", ClientKind::Desktop);

        Self {
            viewer,
            listens: Listens::ToNobody(Box::new(Session::new(options))),
            under_way: None,
        }
    }

    pub fn viewer(&self) -> &Viewer {
        &self.viewer
    }

    pub fn read<T>(&self, cx: &gpui::App, look: impl FnOnce(&Session, &Viewer) -> T) -> T {
        self.listens.read(cx, |session| look(session, &self.viewer))
    }

    pub fn change(&mut self, change: impl FnOnce(&mut Viewer), cx: &mut Context<Self>) {
        let Self {
            viewer, listens, ..
        } = self;

        listens.read(cx, |session| {
            viewer.hear(session);
        });
        change(viewer);
        cx.notify();
    }

    pub fn show(&mut self, path: FilePath, cx: &mut Context<Self>) {
        let is_there = self.read(cx, |session, viewer| viewer.is_up_to_date(session, &path));

        if is_there {
            self.viewer.name(Some(path));
            cx.notify();
        } else {
            self.load(&path, cx);
        }
    }

    pub fn load(&mut self, path: &FilePath, cx: &mut Context<Self>) {
        let Self {
            viewer, listens, ..
        } = self;

        listens.read(cx, |session| {
            viewer.load(session, path, since_the_epoch());
        });
        self.look_into_the_folder(cx);
        self.under_way = self.fetch(path, cx);
        cx.notify();
    }

    pub fn call_off(&mut self, cx: &mut Context<Self>) {
        self.under_way = None;
        self.viewer.call_off();
        cx.notify();
    }

    pub fn look_into_the_folder(&self, cx: &Context<Self>) {
        let folder = self.viewer.named().and_then(FilePath::parent);

        if let (Listens::To { connection, .. }, Some(folder)) = (&self.listens, folder) {
            connection.read(cx).read_files(&folder, Depth::Here);
        }
    }

    fn fetch(&self, path: &FilePath, cx: &Context<Self>) -> Option<Task<()>> {
        let Listens::To { connection, .. } = &self.listens else {
            return None;
        };
        let (connection, path) = (connection.clone(), path.served_at());
        let room = self.viewer.room();

        Some(cx.spawn(async move |this, cx| {
            let decoded = read(&connection, path, room, &this, cx).await;

            let _the_printer_may_be_gone =
                this.update(cx, |viewing, cx| viewing.has_read(decoded, cx));
        }))
    }

    fn is_on_its_way(&mut self, bytes: u64, whole: Option<u64>, cx: &mut Context<Self>) {
        if let Some(whole) = whole {
            self.viewer.is_as_large_as(whole);
        }

        self.viewer.has_read(bytes);
        cx.notify();
    }

    fn has_read(&mut self, decoded: Result<DecodedFile, ViewerError>, cx: &mut Context<Self>) {
        let Self {
            viewer, listens, ..
        } = self;

        match decoded {
            Ok(file) => listens.read(cx, |session| viewer.open(session, Arc::new(file))),
            Err(problem) => viewer.fail(&problem),
        }

        cx.notify();
    }
}

impl Listens {
    fn read<T>(&self, cx: &gpui::App, look: impl FnOnce(&Session) -> T) -> T {
        match self {
            Self::To { connection, .. } => connection.read(cx).read(look),
            Self::ToNobody(session) => look(session),
        }
    }
}

async fn read(
    connection: &Entity<Connection>,
    path: String,
    room: ViewerRoom,
    viewing: &WeakEntity<Viewing>,
    cx: &mut AsyncApp,
) -> Result<DecodedFile, ViewerError> {
    let (into, pieces) = Pieces::handed_over();
    let decoded_so_far = Arc::new(AtomicU64::new(0));

    let carry = set_off(connection, path, Load::Read { into }, cx)
        .await
        .map(Rc::new)
        .map_err(|problem| why(&problem))?;
    let _telling = tell_how_far(&carry, &decoded_so_far, viewing, cx);

    let decoded = cx
        .background_executor()
        .spawn(async move {
            let mut decoding = Decoding::within(room);

            while let Ok(piece) = pieces.recv().await {
                decoding.read(&piece);
                decoded_so_far.store(decoding.bytes_read(), Ordering::Relaxed);
            }

            let mut ready = decoding.finish();

            while !ready.go_on() {}

            ready.finish()
        })
        .await;

    match carry.finish().await {
        Ok(()) => Ok(decoded),
        Err(problem) => Err(why(&problem.into())),
    }
}

fn tell_how_far(
    carry: &Rc<Carry>,
    decoded: &Arc<AtomicU64>,
    viewing: &WeakEntity<Viewing>,
    cx: &AsyncApp,
) -> Task<()> {
    let (carry, decoded, viewing) = (Rc::clone(carry), Arc::clone(decoded), viewing.clone());

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(BETWEEN_LOOKS).await;

            let bytes = decoded.load(Ordering::Relaxed);
            let told = viewing.update(cx, |viewing, cx| {
                viewing.is_on_its_way(bytes, carry.whole(), cx);
            });

            if told.is_err() {
                return;
            }
        }
    })
}

fn why(problem: &ErrandError) -> ViewerError {
    match problem {
        ErrandError::NotLetIn | ErrandError::Link(LinkError::Unauthorised(_)) => {
            ViewerError::NotLetIn
        }

        ErrandError::Link(LinkError::NothingThere { .. }) => ViewerError::Gone,
        ErrandError::Link(LinkError::TurnedDown { status, .. }) => ViewerError::Answered(*status),

        ErrandError::Link(LinkError::RefusedInWords { words, .. }) => ViewerError::RefusedInWords {
            words: words.clone(),
        },

        ErrandError::NotConnected | ErrandError::Link(_) => ViewerError::Lost,
    }
}

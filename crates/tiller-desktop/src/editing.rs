mod carrying;

use std::{sync::Arc, time::Duration};

use gpui::{App, Context, Entity, Subscription, Task};
use tiller_client::{
    Changes, Editor, EditorDeed, EditorKnowledge, EditorRoom, EditorTask, EditorWork, Reason,
    Session, SessionOptions, ShownRow, Subject, Topic,
};
use tiller_protocol::calls::server::ClientKind;

use self::carrying::{fetch, send, work};
use crate::{
    clock::since_the_epoch,
    connection::{Connection, Heard},
};

const WAKE_IT: [Topic; 4] = [
    Topic::Phase,
    Topic::Klippy,
    Topic::PrintedFile,
    Topic::Files,
];

pub struct Editing {
    editor: Editor,
    listens: Listens,
    refused: Option<String>,
    fraction: Option<f64>,
    under_way: Vec<Task<()>>,
    timer: Option<Task<()>>,
}

enum Listens {
    To {
        connection: Entity<Connection>,
        _following: Subscription,
    },
    ToNobody(Box<Session>),
}

impl Editing {
    pub fn new(connection: &Entity<Connection>, subject: Subject, cx: &mut Context<Self>) -> Self {
        let mut editing = Self::over(
            Editor::within(EditorRoom::Computer),
            Self::listen_to(connection, cx),
        );

        editing.learn(cx);
        editing.change(cx, |editor, session| editor.open(session, subject));
        editing
    }

    pub fn an_example(editor: Editor) -> Self {
        let options = SessionOptions::new("example", "1", ClientKind::Desktop);

        Self::over(editor, Listens::ToNobody(Box::new(Session::new(options))))
    }

    fn over(editor: Editor, listens: Listens) -> Self {
        Self {
            editor,
            listens,
            refused: None,
            fraction: None,
            under_way: Vec::new(),
            timer: None,
        }
    }

    fn listen_to(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Listens {
        Listens::To {
            connection: connection.clone(),
            _following: cx.subscribe(connection, |editing: &mut Self, _, Heard(changes), cx| {
                editing.hear(changes, cx);
            }),
        }
    }

    pub fn move_to(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        self.listens = Self::listen_to(connection, cx);
        self.learn(cx);
        self.go_on(cx);
    }

    fn hear(&mut self, changes: &Changes, cx: &mut Context<Self>) {
        let is_outdated = EditorKnowledge::is_outdated_by(changes);

        if is_outdated {
            self.learn(cx);
        }

        let is_woken = is_outdated
            || !changes.answers.is_empty()
            || WAKE_IT.into_iter().any(|topic| changes.is_about(topic));

        if is_woken {
            self.go_on(cx);
        }
    }

    fn learn(&mut self, cx: &App) {
        let knowledge = self.listens.read(cx, EditorKnowledge::of);

        self.editor.knows(Arc::new(knowledge));
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn is_unsaved(&self) -> bool {
        self.editor.is_unsaved()
    }

    pub fn refused(&self) -> Option<&str> {
        self.refused.as_deref()
    }

    pub fn fraction(&self) -> Option<f64> {
        self.fraction
    }

    pub fn read<T>(&self, cx: &App, look: impl FnOnce(&Session, &Editor) -> T) -> T {
        self.listens.read(cx, |session| look(session, &self.editor))
    }

    pub fn look<T>(&mut self, look: impl FnOnce(&mut Editor) -> T) -> T {
        look(&mut self.editor)
    }

    pub fn rows_within(&mut self, rows: f64) -> Vec<ShownRow> {
        if (self.editor.scroll().rows() - rows).abs() > f64::EPSILON {
            self.editor.has_room_for(rows);
        }

        self.editor.rows()
    }

    pub fn turn<T>(&mut self, cx: &mut Context<Self>, turn: impl FnOnce(&mut Editor) -> T) -> T {
        let turned = turn(&mut self.editor);

        self.refused = None;
        self.go_on(cx);
        turned
    }

    pub fn change<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut Editor, &Session) -> T,
    ) -> T {
        let Self {
            editor, listens, ..
        } = self;

        let changed = listens.read(cx, |session| change(editor, session));

        self.refused = None;
        self.go_on(cx);
        changed
    }

    pub fn press(&mut self, deed: EditorDeed, cx: &mut Context<Self>) {
        let refused: Option<Reason> =
            self.change(cx, |editor, session| editor.press(deed, session).err());

        self.refused = refused.map(|reason| reason.to_string());
    }

    pub fn save_as(&mut self, name: &str, cx: &mut Context<Self>) {
        let refused: Option<Reason> =
            self.change(cx, |editor, session| editor.save_as(name, session).err());

        self.refused = refused.map(|reason| reason.to_string());
    }

    pub fn put_away(&mut self) {
        self.under_way.clear();
        self.timer = None;
        self.editor.close();
    }

    fn go_on(&mut self, cx: &mut Context<Self>) {
        let now = since_the_epoch();
        let EditorWork { tasks, again_at } = self.listens.go_on_editing(&mut self.editor, now, cx);

        self.come_back_at(again_at, cx);
        self.under_way.retain(|task| !task.is_ready());

        for task in tasks {
            self.take(task, cx);
        }

        cx.notify();
    }

    fn come_back_at(&mut self, moment: Option<Duration>, cx: &Context<Self>) {
        self.timer = moment.map(|moment| {
            let rest = moment.saturating_sub(since_the_epoch());

            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(rest).await;

                let _the_text_may_be_put_away = this.update(cx, Self::go_on);
            })
        });
    }

    fn take(&mut self, task: EditorTask, cx: &Context<Self>) {
        let Listens::To { connection, .. } = &self.listens else {
            return;
        };
        let connection = connection.clone();

        self.under_way.push(match task {
            EditorTask::Fetch(wanted) => fetch(connection, wanted, cx),
            EditorTask::Send(sending) => send(connection, sending, cx),
            EditorTask::Work(errand) => work(*errand, cx),
        });
    }
}

impl Listens {
    fn read<T>(&self, cx: &App, look: impl FnOnce(&Session) -> T) -> T {
        match self {
            Self::To { connection, .. } => connection.read(cx).read(look),
            Self::ToNobody(session) => look(session),
        }
    }

    fn go_on_editing(&mut self, editor: &mut Editor, now: Duration, cx: &App) -> EditorWork {
        match self {
            Self::To { connection, .. } => connection.read(cx).go_on_editing(editor),
            Self::ToNobody(session) => editor.go_on(session, now),
        }
    }
}

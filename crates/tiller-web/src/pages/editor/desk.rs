use std::{sync::Arc, time::Duration};

use leptos::prelude::*;
use tiller_client::{
    Editor, EditorErrand, EditorKnowledge, EditorRoom, EditorTask, EditorWork, Fetch, FetchId,
    Reason, SendId, Sending, Session, Subject, Ticket, Topic, ViewerError, with_token,
};
use tiller_protocol::Secret;
use web_sys::BeforeUnloadEvent;

use crate::{
    browser::{
        CallOff, Parcel, Posting, Slice, Stream, begin, is_held_in_a_hand, let_the_page_live,
        since_the_epoch, uptime, wake_after,
    },
    link::{Feed, Link},
    routes::{Departure, Router},
};

const TAKEN_AT_ONCE: usize = 64 * 1024;
const BETWEEN_TWO_LOOKS: Duration = Duration::from_millis(100);
const LOST: u16 = 0;
const NOT_LET_IN: u16 = 401;

#[derive(Clone, Copy)]
pub struct EditorDesk {
    link: Link,
    held: StoredValue<Held, LocalStorage>,
    changed: Trigger,
    fraction: RwSignal<Option<f64>>,
    departing: RwSignal<Option<Departure>>,
    refused: RwSignal<Option<String>>,
}

struct Held {
    editor: Editor,
    visit: u64,
    waits_for_a_token: Vec<(Errands, Ticket<Secret>)>,
    posting: Option<Posting>,
    timer: Option<TimeoutHandle>,
}

enum Errands {
    Fetch(Fetch),
    Send(Sending),
}

impl EditorDesk {
    pub fn new(link: Link) -> Self {
        Self::over(link, Editor::within(EditorRoom::Browser))
    }

    pub fn over(link: Link, editor: Editor) -> Self {
        Self {
            link,
            held: StoredValue::new_local(Held {
                editor,
                visit: 0,
                waits_for_a_token: Vec::new(),
                posting: None,
                timer: None,
            }),
            changed: Trigger::new(),
            fraction: RwSignal::new(None),
            departing: RwSignal::new(None),
            refused: RwSignal::new(None),
        }
    }

    #[must_use]
    pub fn goes_on_by_itself(self, router: Router) -> Self {
        if is_held_in_a_hand() {
            self.held
                .update_value(|held| held.editor = Editor::within(EditorRoom::Phone));
        }

        Effect::new(move |_| {
            self.link.wakes(Feed::Answers);
            self.link.wakes(Feed::Topic(Topic::Phase));
            self.link.wakes(Feed::Topic(Topic::Files));

            if self.has_a_subject() {
                self.enter_once_let_in();
                self.go_on();
            }
        });

        Effect::new(move |_| {
            self.link.wakes(Feed::Knowledge);

            if self.has_a_subject() {
                self.learn();
                self.go_on();
            }
        });

        let closing =
            window_event_listener(leptos::ev::beforeunload, move |event: BeforeUnloadEvent| {
                if self.read(|editor| editor.leaving().is_some()) {
                    event.prevent_default();
                }
            });

        on_cleanup(move || closing.remove());
        router.is_guarded_by(Callback::new(move |departure| self.lets_go(departure)));

        self
    }

    fn has_a_subject(self) -> bool {
        self.read(|editor| editor.subject().is_some())
    }

    pub fn read<T>(self, look: impl FnOnce(&Editor) -> T) -> T {
        self.held.with_value(|held| look(&held.editor))
    }

    pub fn follow<T>(
        self,
        feed: Feed,
        look: impl Fn(&Session, &mut Editor) -> T + Send + Sync + 'static,
    ) -> Memo<T>
    where
        T: Default + PartialEq + Send + Sync + 'static,
    {
        Memo::new(move |_| {
            self.changed.track();
            self.link.wakes(feed.clone());
            self.look(&look)
        })
    }

    pub fn follow_the_text<T>(
        self,
        look: impl Fn(&mut Editor) -> T + Send + Sync + 'static,
    ) -> Memo<T>
    where
        T: Default + PartialEq + Send + Sync + 'static,
    {
        Memo::new(move |_| {
            self.changed.track();
            self.held
                .try_update_value(|held| look(&mut held.editor))
                .unwrap_or_default()
        })
    }

    pub fn look<T: Default>(self, look: impl FnOnce(&Session, &mut Editor) -> T) -> T {
        self.link.read(|session| {
            self.held
                .try_update_value(|held| look(session, &mut held.editor))
                .unwrap_or_default()
        })
    }

    pub fn fraction(self) -> Signal<Option<f64>> {
        self.fraction.into()
    }

    pub fn refused(self) -> Signal<Option<String>> {
        self.refused.into()
    }

    pub fn departing(self) -> Signal<Option<Departure>> {
        self.departing.into()
    }

    pub fn open(self, subject: Subject) {
        self.put_everything_down();
        self.learn();
        self.change(|editor, session| editor.open(session, subject));
    }

    pub fn close(self) {
        self.put_everything_down();
        self.change(|editor, _| editor.close());
    }

    fn put_everything_down(self) {
        self.held.update_value(|held| {
            held.visit += 1;
            held.waits_for_a_token.clear();
            held.posting = None;
        });
        self.fraction.set(None);
    }

    fn learn(self) {
        let knowledge = Arc::new(self.link.read(EditorKnowledge::of));

        self.held.update_value(|held| held.editor.knows(knowledge));
    }

    pub fn lets_go(self, departure: Departure) -> bool {
        let is_held_back = self.read(|editor| editor.leaving().is_some());

        if is_held_back {
            self.departing.set(Some(departure));
        }

        !is_held_back
    }

    pub fn stay(self) {
        self.departing.set(None);
    }

    pub fn leave(self) -> Option<Departure> {
        let departure = self.departing.get_untracked()?;

        self.departing.set(None);
        self.close();
        Some(departure)
    }

    pub fn change<T: Default>(self, change: impl FnOnce(&mut Editor, &Session) -> T) -> T {
        let result = self.look(|session, editor| change(editor, session));

        self.forget_the_refusal();
        self.go_on();
        result
    }

    pub fn try_to(self, change: impl FnOnce(&mut Editor, &Session) -> Result<(), Reason>) {
        let refused = self.look(|session, editor| change(editor, session).err());

        self.go_on();
        self.refused.set(refused.map(|reason| reason.to_string()));
    }

    pub fn turn(self, change: impl FnOnce(&mut Editor)) {
        self.held.update_value(|held| change(&mut held.editor));
        self.forget_the_refusal();
        self.go_on();
    }

    fn forget_the_refusal(self) {
        if self.refused.read_untracked().is_some() {
            self.refused.set(None);
        }
    }

    pub fn go_on(self) {
        let work = self
            .held
            .try_update_value(|held| self.link.go_on_editing(&mut held.editor));
        let Some(EditorWork { tasks, again_at }) = work else {
            return;
        };

        self.changed.notify();
        self.come_back_at(again_at);

        for task in tasks {
            self.take(task);
        }
    }

    fn come_back_at(self, moment: Option<Duration>) {
        let timer = moment.and_then(|moment| {
            wake_after(moment.saturating_sub(since_the_epoch()), move || {
                self.go_on();
            })
        });
        let before = self
            .held
            .try_update_value(|held| std::mem::replace(&mut held.timer, timer))
            .flatten();

        if let Some(before) = before {
            before.clear();
        }
    }

    fn take(self, task: EditorTask) {
        let errands = match task {
            EditorTask::Work(errand) => return begin(self.work(errand)),
            EditorTask::Fetch(fetch) => Errands::Fetch(fetch),
            EditorTask::Send(sending) => Errands::Send(sending),
        };

        if !self.link.read(Session::needs_a_token) {
            return self.run(errands, None);
        }

        match self.link.ask_for_a_token() {
            Some(token) => self
                .held
                .update_value(|held| held.waits_for_a_token.push((errands, token))),
            None => self.give_up(&errands, ViewerError::Lost, LOST),
        }
    }

    pub fn enter_once_let_in(self) {
        let answered = self.held.try_update_value(|held| {
            held.waits_for_a_token
                .extract_if(.., |(_, token)| !token.is_waiting())
                .collect::<Vec<_>>()
        });

        for (errands, token) in answered.unwrap_or_default() {
            match token.outcome() {
                Some(Ok(token)) => self.run(errands, Some(token)),
                _ => self.give_up(&errands, ViewerError::NotLetIn, NOT_LET_IN),
            }
        }
    }

    fn give_up(self, errands: &Errands, error: ViewerError, status: u16) {
        self.turn(|editor| match errands {
            Errands::Fetch(fetch) => editor.fetched(fetch.id, Err(error)),
            Errands::Send(sending) => editor.sent(sending.id, status, b""),
        });
    }

    fn run(self, errands: Errands, token: Option<&Secret>) {
        let let_in = |address: &str| match token {
            Some(token) => with_token(address, token),
            None => address.to_owned(),
        };

        match errands {
            Errands::Fetch(fetch) => {
                let address = let_in(&fetch.path.served_at());

                begin(self.fetch(fetch.id, address));
            }

            Errands::Send(sending) => {
                let address = let_in(Sending::SENT_TO);

                begin(self.send(sending, address));
            }
        }
    }

    fn visit(self) -> u64 {
        self.held.with_value(|held| held.visit)
    }

    async fn fetch(self, id: FetchId, address: String) {
        let visit = self.visit();
        let outcome = self.receive(id, &address, visit).await;

        if self.visit() == visit {
            self.turn(|editor| editor.fetched(id, outcome));
        }
    }

    async fn receive(self, id: FetchId, address: &str, visit: u64) -> Result<(), ViewerError> {
        let call_off = CallOff::new();

        let mut stream = Stream::open(address, &call_off).await?;
        let mut slice = Slice::begin();
        let mut last_look = uptime();

        while let Some(piece) = stream.next().await? {
            for part in piece.chunks(TAKEN_AT_ONCE) {
                if self.visit() != visit {
                    return Err(ViewerError::Lost);
                }

                self.held.update_value(|held| held.editor.arrived(id, part));
                slice.rest_when_it_is_time().await;
            }

            if uptime().saturating_sub(last_look) >= BETWEEN_TWO_LOOKS {
                last_look = uptime();
                self.changed.notify();
            }
        }

        Ok(())
    }

    async fn work(self, errand: Box<EditorErrand>) {
        let mut run = errand.begin();
        let mut slice = Slice::begin();

        while run.go_on() {
            if slice.is_over() {
                self.fraction.set(Some(run.fraction()));
                let_the_page_live().await;
                slice = Slice::begin();
            }
        }

        self.fraction.set(None);

        if let Some(done) = run.finish() {
            self.turn(|editor| editor.took(done));
        }
    }

    async fn send(self, sending: Sending, address: String) {
        let visit = self.visit();
        let id = sending.id;

        let fields = sending.fields();
        let named: Vec<_> = fields
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        let parcel = Parcel::of_pieces(sending.name(), sending.pieces()).await;

        if self.visit() != visit {
            return;
        }

        let posting = parcel.and_then(|parcel| {
            Posting::send(
                &address,
                &named,
                &parcel,
                move |bytes| self.turn(|editor| editor.has_sent(id, bytes)),
                move |answer| self.end_sending(id, answer.status, &answer.body),
            )
        });

        if posting.is_some() {
            self.held.update_value(|held| held.posting = posting);
        } else {
            self.end_sending(id, LOST, b"");
        }
    }

    fn end_sending(self, id: SendId, status: u16, body: &[u8]) {
        self.held.update_value(|held| held.posting = None);
        self.turn(|editor| editor.sent(id, status, body));
    }
}

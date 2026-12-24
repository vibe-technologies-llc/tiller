use std::{
    collections::{BTreeMap, HashMap},
    io::Write as _,
    net::TcpStream,
    time::{Duration, Instant},
};

use async_channel::Sender;
use gpui::{
    App, AsyncApp, Context, Entity, EventEmitter, FutureExt as _, Subscription, Task, WeakEntity,
};
use tiller_link::Address;
use tiller_protocol::calls::printer::Acknowledged;

use crate::{
    assistant::{
        answering,
        asking::{Ground, Order, Proposal},
        files::{PrintFile, Reach, Trouble},
        foreign::{bounded, shown},
        in_touch::{self, InTouch},
        limits::{
            ANSWERED_WITHIN, ARMED_AFTER, Allowance, CHECKED_WITHIN, LAPSES_AFTER, READ_WITHIN,
            REFUSALS_IN_A_ROW, SETTLED_WITHIN, VISITORS,
        },
        names::{Names, NotFound},
        record::{Entry, Record},
        reply::Reply,
        tools::{Deed, Kind, Look, Request, Root, Tool},
        visitors::{News, Visitor},
        wire::{FULL, OFF, Said, Told, WELCOME},
    },
    clock::since_the_epoch,
    connection::{Asked, Connection, Heard},
    desk::{Desk, Way},
    preferences::{Allowed, SavedPrinter},
};

const NEWS_WAITING: usize = 64;
const LONGEST_CLIENT_NAME: usize = 60;
const UNNAMED: &str = "An assistant";

const UNKNOWN_PRINTER: &str =
    "tiller has no printer of that name that you may see. list_printers names them.";
const NO_PRINTER_OPEN: &str = "No printer that you may see is open in tiller. Name one from list_printers, or ask the person \
     to open one.";
const NO_PRINTER: &str = "There is no printer in tiller that you may see. The person can add one, or let you see it under \
     Settings, Assistant.";
const SAME_NAMES: &str =
    "Several printers have this name, so tiller numbers them. Name the one you mean";
const NOTHING_STOPPED: &str = "Nothing was stopped: it has to be clear which printer is meant. Call again at once with one of \
     these names";
const NOTHING_READ: &str = "tiller has not read this from the printer, since Klipper is not running. get_printer_state says \
     how it is.";
const ONLY_READING: &str = "Only reading is allowed for this printer. The person can allow asking in tiller, under \
     Settings, Assistant. Do not look for another way: tell them what you would do instead.";
const ANOTHER_QUESTION: &str =
    "Another question is still open in tiller's window. One at a time: wait for its answer.";
const TOO_MANY_QUESTIONS: &str = "Too many questions in a short time. Wait some minutes, and ask only for what the person wants.";
const TOO_MANY_CALLS: &str = "Too many calls in a short time. Wait a minute.";
const A_PERSON_HAS_TO_BEGIN: &str = "The last questions were refused or left unanswered, so tiller asks no more. A person has \
     to begin again: with “Let it ask again” in tiller, under Settings, Assistant. Tell them, \
     and do not try other tools for the same.";
const NO_WINDOW: &str =
    "tiller's window is closed, so nobody can be asked. The person has to open it.";
const WINDOW_CLOSED: &str = "tiller's window was closed before the person answered. Nothing was sent to the printer, and \
     nothing will be. They have to open it before you can ask again.";
const SAID_NO: &str = "The person said no. Nothing was sent to the printer. Do not ask for the same again unless \
     they bring it up.";
const NOBODY_ANSWERED: &str = "Nobody answered in time. Nothing was sent to the printer, and nothing will be. Ask the \
     person whether they are there before you try again.";
const NOT_DONE: &str = "Not done, and nothing was sent to the printer";
const CHANGED: &str = "what it was about has changed since the question was asked";
const FILE_EXISTS: &str =
    "There is a file of that name already. Files are never replaced: choose another name.";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Call {
    visitor: u64,
    id: u64,
}

struct Running {
    entry: u64,
    about: Option<Address>,
    reads: Option<Address>,
    task: Option<Task<()>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Open,
    Checking,
}

pub struct Asking {
    pub serial: u64,
    pub client: String,
    pub printer: String,
    pub stage: Stage,
    ground: Ground,
    facts: Facts,
    call: Call,
    address: Address,
    called: String,
    way: Way,
    connection: Entity<Connection>,
    deed: Deed,
    shown_at: Instant,
    _lapsing: Task<()>,
    _heeding: [Subscription; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Facts {
    file: Option<PrintFile>,
}

pub struct Assistant {
    desk: Entity<Desk>,
    visitors: BTreeMap<u64, Visitor>,
    next_visitor: u64,
    told: Sender<(u64, News)>,
    running: HashMap<Call, Running>,
    asking: Option<Asking>,
    next_question: u64,
    refusals: u8,
    calls: Allowance,
    questions: Allowance,
    record: Record,
    names: Names,
    pub(super) in_touch: InTouch,
    has_told_that_nobody_is_there: bool,
    _listening: Task<()>,
    _closing: Subscription,
}

pub struct Unasked {
    pub printer: String,
}

impl EventEmitter<Unasked> for Assistant {}

#[derive(Clone)]
struct Open {
    printer: SavedPrinter,
    called: String,
    connection: Entity<Connection>,
}

impl Open {
    fn at_once(&self, at: &Look, cx: &App) -> Option<Reply> {
        let connection = self.connection.read(cx);
        let from_the_reference = connection
            .read(|session| answering::from_the_reference(Some((&self.called, session)), at));

        from_the_reference.or_else(|| {
            if let Some(words) = in_touch::why_not_read(connection, &self.called) {
                return Some(Reply::refused(words));
            }

            connection.read(|session| {
                let is_there = session.knows_everything() || !at.needs_everything();

                if is_there {
                    answering::at_once(session, at)
                        .map(|found| answering::reply(&self.called, found))
                } else {
                    Some(Reply::refused(NOTHING_READ))
                }
            })
        })
    }

    fn reach(&self) -> Reach {
        Reach(self.connection.clone())
    }
}

impl Asking {
    pub fn proposal(&self) -> &Proposal {
        &self.ground.proposal
    }

    pub fn about_the_file(&self) -> Option<&str> {
        self.facts
            .file
            .as_ref()
            .map(|file| file.words.as_str())
            .filter(|words| !words.is_empty())
    }

    pub fn is_armed(&self, now: Instant) -> bool {
        self.stage == Stage::Open && now.duration_since(self.shown_at) >= ARMED_AFTER
    }

    pub fn left(&self, now: Instant) -> Duration {
        LAPSES_AFTER.saturating_sub(now.duration_since(self.shown_at))
    }
}

impl Assistant {
    pub fn new(desk: Entity<Desk>, cx: &mut Context<Self>) -> Self {
        let (told, news) = async_channel::bounded(NEWS_WAITING);
        let listening = cx.spawn(async move |this, cx| {
            while let Ok((visitor, news)) = news.recv().await {
                let heard = this.update(cx, |assistant, cx| assistant.heard(visitor, news, cx));

                if heard.is_err() {
                    return;
                }
            }
        });

        cx.observe(&desk, |assistant, _, cx| assistant.look_at_the_desk(cx))
            .detach();

        let this = cx.weak_entity();
        let closing = cx.on_window_closed(move |cx, _| {
            if cx.windows().is_empty() {
                let _the_app_may_be_gone = this.update(cx, Assistant::the_window_is_gone);
            }
        });

        let mut assistant = Self {
            desk,
            visitors: BTreeMap::new(),
            next_visitor: 0,
            told,
            running: HashMap::new(),
            asking: None,
            next_question: 0,
            refusals: 0,
            calls: Allowance::of_calls(),
            questions: Allowance::of_questions(),
            record: Record::default(),
            names: Names::default(),
            in_touch: InTouch::default(),
            has_told_that_nobody_is_there: false,
            _listening: listening,
            _closing: closing,
        };

        assistant.look_at_the_desk(cx);
        assistant
    }

    pub fn asking(&self) -> Option<&Asking> {
        self.asking.as_ref()
    }

    pub fn clients(&self) -> Vec<String> {
        let mut clients: Vec<_> = self
            .visitors
            .values()
            .map(|visitor| visitor.client.clone().unwrap_or(UNNAMED.to_owned()))
            .collect();

        clients.sort_unstable();
        clients.dedup();
        clients
    }

    pub fn record(&self) -> impl Iterator<Item = &Entry> {
        self.record.newest_first()
    }

    pub fn has_to_wait_for_a_person(&self) -> bool {
        self.refusals >= REFUSALS_IN_A_ROW
    }

    pub fn let_it_ask_again(&mut self, cx: &mut Context<Self>) {
        self.refusals = 0;
        cx.notify();
    }

    pub fn end(&mut self, cx: &mut Context<Self>) {
        self.desk
            .clone()
            .update(cx, |desk, cx| desk.let_an_assistant_in(false, cx));
        self.look_at_the_desk(cx);
    }

    pub fn welcome(&mut self, mut stream: TcpStream, cx: &mut Context<Self>) {
        let answer = if !self.desk.read(cx).lets_an_assistant_in() {
            OFF
        } else if self.visitors.len() >= VISITORS {
            FULL
        } else {
            WELCOME
        };

        if stream.write_all(format!("{answer}\n").as_bytes()).is_err() || answer != WELCOME {
            return;
        }

        let number = self.next_visitor;

        if let Ok(visitor) = Visitor::receive(stream, number, self.told.clone()) {
            self.next_visitor += 1;
            self.visitors.insert(number, visitor);
            self.look_at_the_desk(cx);
            cx.notify();
        }
    }

    fn heard(&mut self, visitor: u64, news: News, cx: &mut Context<Self>) {
        let Some(known) = self.visitors.get_mut(&visitor) else {
            return;
        };

        match news {
            News::Left => {
                self.visitors.remove(&visitor);
                self.forget_calls("The assistant left", cx, |call| call.visitor == visitor);
                self.look_at_the_desk(cx);
            }

            News::Said(Said::Hello { client }) => known.client = Some(fit_for_a_name(&client)),

            News::Said(Said::Cancel { id }) => {
                let withdrawn = Call { visitor, id };

                self.forget_calls("Withdrawn by the assistant", cx, |call| *call == withdrawn);
            }

            News::Said(Said::Ask {
                id,
                client,
                tool,
                arguments,
            }) => {
                let client = fit_for_a_name(&client);
                let call = Call { visitor, id };

                known.client = Some(client.clone());

                if !self.running.contains_key(&call) {
                    self.take(call, client, &tool, arguments, cx);
                }
            }
        }

        cx.notify();
    }

    fn take(
        &mut self,
        call: Call,
        client: String,
        tool: &str,
        arguments: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let asked = Tool::named(tool).ok_or_else(|| "tiller has no such tool.".to_owned());
        let title = asked.as_ref().map_or(tool, |tool| tool.title());
        let entry = self.record.begin(
            since_the_epoch(),
            client.clone(),
            bounded(&shown(title), LONGEST_CLIENT_NAME),
        );

        self.running.insert(
            call,
            Running {
                entry,
                about: None,
                reads: None,
                task: None,
            },
        );

        let is_a_stop = asked
            .as_ref()
            .is_ok_and(|tool| tool.kind() == Kind::Stopping);

        if !is_a_stop && !self.calls.take(cx.background_executor().now()) {
            return self.refuse(call, TOO_MANY_CALLS, cx);
        }

        let understood = asked.and_then(|tool| {
            tool.request(arguments)
                .map(|request| (tool, request))
                .map_err(|problem| format!("The arguments do not fit: {}.", bounded(&problem, 300)))
        });

        match understood {
            Err(words) => self.refuse(call, words, cx),

            Ok((tool, request)) => {
                self.record.name(entry, answering::in_short(tool, &request));
                self.carry_out(call, client, request, cx);
            }
        }
    }

    fn carry_out(&mut self, call: Call, client: String, request: Request, cx: &mut Context<Self>) {
        match request {
            Request::ListPrinters => self.list(call, cx),

            Request::Look { printer, at } => match self.to_look_at(printer.as_deref(), cx) {
                Ok(printer) => match self.reach(call, &printer, cx) {
                    Ok(open) => {
                        self.in_touch.read_everything(&open.printer, cx);
                        self.look(call, open, at, cx);
                    }

                    Err(words) => self.refuse(call, words, cx),
                },

                Err(words) => {
                    let without_a_printer = printer
                        .is_none()
                        .then(|| answering::from_the_reference(None, &at))
                        .flatten();

                    match without_a_printer {
                        Some(reply) => self.finish(call, reply, "Answered", cx),
                        None => self.refuse(call, words, cx),
                    }
                }
            },

            Request::Act { printer, deed } => {
                let open = self
                    .named(&printer, cx)
                    .inspect(|printer| self.is_about(call, printer, cx))
                    .and_then(|printer| self.may_ask(&printer, cx).map(|()| printer))
                    .and_then(|printer| self.reach(call, &printer, cx));

                match open {
                    Ok(open) => {
                        self.in_touch.read_everything(&open.printer, cx);
                        self.prepare(call, client, open, deed, cx);
                    }

                    Err(words) => self.refuse(call, words, cx),
                }
            }

            Request::Stop { printer } => {
                let open = self
                    .to_stop(printer.as_deref(), cx)
                    .and_then(|printer| self.reach(call, &printer, cx));

                match open {
                    Ok(open) => self.stop(call, open, cx),
                    Err(words) => self.refuse(call, words, cx),
                }
            }
        }
    }

    fn reach(
        &mut self,
        call: Call,
        printer: &SavedPrinter,
        cx: &mut Context<Self>,
    ) -> Result<Open, String> {
        self.is_about(call, printer, cx);

        let called = self.names.called(printer, &self.visible(cx));
        let desk = self.desk.clone();

        self.in_touch
            .reach(&desk, printer, cx)
            .map(|connection| Open {
                printer: printer.clone(),
                called: called.clone(),
                connection,
            })
            .map_err(|_| {
                format!("tiller could not begin a connection to {called}. The person can open it to see why.")
            })
    }

    fn is_about(&mut self, call: Call, printer: &SavedPrinter, cx: &App) {
        let called = self.names.called(printer, &self.visible(cx));
        let in_full = self.desk.read(cx).name_in_full(printer, &called);

        if let Some(running) = self.running.get_mut(&call) {
            running.about = Some(printer.address.0.clone());
            running.reads.clone_from(&running.about);
            self.record.is_about(running.entry, in_full);
        }
    }

    fn look(&mut self, call: Call, open: Open, at: Look, cx: &mut Context<Self>) {
        let is_read = in_touch::is_read(open.connection.read(cx));

        if is_read && let Some(reply) = open.at_once(&at, cx) {
            return self.finish(call, reply, "Answered", cx);
        }

        self.run(call, cx, async move |this, cx| {
            in_touch::until(&open.connection, in_touch::is_read, cx).await;

            let reply = if let Some(reply) = cx.update(|cx| open.at_once(&at, cx)) {
                reply
            } else {
                let executor = cx.background_executor().clone();
                let found = answering::after_asking(open.reach(), at, cx)
                    .with_timeout(READ_WITHIN, &executor)
                    .await
                    .unwrap_or_else(|_| Err(Trouble::ours("The printer did not answer in time.")));

                answering::reply(&open.called, found)
            };

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                assistant.finish(call, reply, "Answered", cx);
            });
        });
    }

    fn stop(&mut self, call: Call, open: Open, cx: &mut Context<Self>) {
        let connection = open.connection.read(cx);
        let goes_now = in_touch::takes_a_stop(connection) || in_touch::is_out_of_reach(connection);

        if goes_now {
            return self.stop_now(call, &open, cx);
        }

        self.run(call, cx, async move |this, cx| {
            in_touch::until(
                &open.connection,
                |connection| {
                    in_touch::takes_a_stop(connection) || in_touch::is_out_of_reach(connection)
                },
                cx,
            )
            .await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                if assistant.running.contains_key(&call) {
                    assistant.stop_now(call, &open, cx);
                }
            });
        });
    }

    fn stop_now(&mut self, call: Call, open: &Open, cx: &mut Context<Self>) {
        let unreached = in_touch::why_not_read(open.connection.read(cx), &open.called);
        let sent = open
            .connection
            .update(cx, Connection::stop_and_listen)
            .map_err(|problem| match unreached {
                Some(words) => Trouble::Ours(words),
                None => Trouble::of_a_session(&problem),
            });

        if let Err(trouble) = &sent {
            let words = format!("{} was not stopped. ", open.called);

            return self.finish(call, trouble.reply(&words), "It did not go through", cx);
        }

        self.wait_for_the_printer(
            call,
            open.connection.clone(),
            vec![sent],
            format!(
                "The emergency stop was sent to {}. Klipper has shut down: a person has to look at \
                 the printer and restart it.",
                open.called
            ),
            cx,
        );
    }

    fn may_ask(&mut self, printer: &SavedPrinter, cx: &mut Context<Self>) -> Result<(), String> {
        let refused = if printer.assistant != Allowed::Asking {
            ONLY_READING
        } else if self.has_to_wait_for_a_person() {
            A_PERSON_HAS_TO_BEGIN
        } else if self.asking.is_some() {
            ANOTHER_QUESTION
        } else if cx.windows().is_empty() {
            self.tell_that_nobody_is_there(printer, cx);
            NO_WINDOW
        } else {
            self.has_told_that_nobody_is_there = false;
            return Ok(());
        };

        Err(refused.to_owned())
    }

    fn tell_that_nobody_is_there(&mut self, printer: &SavedPrinter, cx: &mut Context<Self>) {
        if !std::mem::replace(&mut self.has_told_that_nobody_is_there, true) {
            let called = self.names.called(printer, &self.visible(cx));

            cx.emit(Unasked {
                printer: self.desk.read(cx).name_in_full(printer, &called),
            });
        }
    }

    fn the_window_is_gone(&mut self, cx: &mut Context<Self>) {
        self.has_told_that_nobody_is_there = false;

        let unanswered = self
            .asking
            .take_if(|asking| asking.stage == Stage::Open)
            .map(|asking| (asking.call, asking.address));

        if let Some((call, address)) = unanswered {
            if let Some(printer) = self.saved(&address, cx) {
                self.tell_that_nobody_is_there(&printer, cx);
            }

            self.finish(
                call,
                Reply::refused(WINDOW_CLOSED),
                "Not done: the window was closed",
                cx,
            );
        }
    }

    fn prepare(
        &mut self,
        call: Call,
        client: String,
        open: Open,
        deed: Deed,
        cx: &mut Context<Self>,
    ) {
        if in_touch::is_read(open.connection.read(cx)) {
            return self.propose(call, client, open, deed, cx);
        }

        self.run(call, cx, async move |this, cx| {
            in_touch::until(&open.connection, in_touch::is_read, cx).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                assistant.propose(call, client, open, deed, cx);
            });
        });
    }

    fn propose(
        &mut self,
        call: Call,
        client: String,
        open: Open,
        deed: Deed,
        cx: &mut Context<Self>,
    ) {
        let unread = in_touch::why_not_read(open.connection.read(cx), &open.called);

        if let Some(words) = unread {
            return self.refuse(call, words, cx);
        }

        if let Err(words) = ground(&open.printer, &open.connection, &deed, cx) {
            return self.refuse(call, words, cx);
        }

        if !self.questions.take(cx.background_executor().now()) {
            return self.refuse(call, TOO_MANY_QUESTIONS, cx);
        }

        if !takes_a_look_first(&deed) {
            return self.ask(call, client, open, deed, Facts::default(), cx);
        }

        self.run(call, cx, async move |this, cx| {
            let found = facts(&open.reach(), &deed, cx).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| match found {
                Ok(facts) => assistant.ask(call, client, open, deed, facts, cx),
                Err(trouble) => assistant.not_done(call, &trouble, cx),
            });
        });
    }

    fn ask(
        &mut self,
        call: Call,
        client: String,
        open: Open,
        deed: Deed,
        facts: Facts,
        cx: &mut Context<Self>,
    ) {
        if !self.running.contains_key(&call) {
            return;
        }

        let asked = self
            .saved(&open.printer.address.0, cx)
            .filter(|printer| printer.assistant != Allowed::Nothing)
            .ok_or_else(|| UNKNOWN_PRINTER.to_owned())
            .and_then(|printer| self.may_ask(&printer, cx).map(|()| printer))
            .and_then(|printer| {
                ground(&printer, &open.connection, &deed, cx).map(|ground| (printer, ground))
            });

        let (open, ground) = match asked {
            Ok((printer, ground)) => (Open { printer, ..open }, ground),
            Err(words) => return self.refuse(call, words, cx),
        };
        let serial = self.next_question;
        let lapsing = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LAPSES_AFTER).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                assistant.nobody_answered(serial, cx);
            });
        });

        if let Some(running) = self.running.get(&call) {
            self.record
                .name(running.entry, shown(&ground.proposal.title));
        }

        let heeding = [
            cx.subscribe(&open.connection, |assistant, _, _: &Heard, cx| {
                assistant.check_the_ground(cx);
            }),
            cx.observe(&open.connection, |assistant, _, cx| {
                assistant.check_the_ground(cx);
            }),
        ];

        self.next_question += 1;
        self.asking = Some(Asking {
            serial,
            client,
            printer: self.desk.read(cx).name_in_full(&open.printer, &open.called),
            stage: Stage::Open,
            ground,
            facts,
            call,
            way: Way::to(&open.printer),
            called: open.called,
            address: open.printer.address.0,
            connection: open.connection,
            deed,
            shown_at: cx.background_executor().now(),
            _lapsing: lapsing,
            _heeding: heeding,
        });
        cx.notify();
    }

    pub fn say_no(&mut self, serial: u64, cx: &mut Context<Self>) {
        if let Some(asking) = self.take_the_question(serial) {
            self.refusals = self.refusals.saturating_add(1);
            self.finish(asking.call, Reply::refused(SAID_NO), "You said no", cx);
        }
    }

    fn nobody_answered(&mut self, serial: u64, cx: &mut Context<Self>) {
        let is_still_open = self
            .asking
            .as_ref()
            .is_some_and(|asking| asking.stage == Stage::Open);

        if is_still_open && let Some(asking) = self.take_the_question(serial) {
            self.refusals = self.refusals.saturating_add(1);
            self.finish(
                asking.call,
                Reply::refused(NOBODY_ANSWERED),
                "Not answered in time",
                cx,
            );
        }
    }

    pub fn say_yes(&mut self, serial: u64, cx: &mut Context<Self>) {
        self.check_the_ground(cx);

        let now = cx.background_executor().now();
        let Some(asking) = self
            .asking
            .as_mut()
            .filter(|asking| asking.serial == serial && asking.is_armed(now))
        else {
            return;
        };

        if !takes_a_look_first(&asking.deed) {
            return self.send(serial, cx);
        }

        asking.stage = Stage::Checking;

        let (call, deed, before) = (asking.call, asking.deed.clone(), asking.facts.clone());
        let reach = Reach(asking.connection.clone());

        self.run(call, cx, async move |this, cx| {
            let executor = cx.background_executor().clone();

            let after = facts(&reach, &deed, cx)
                .with_timeout(CHECKED_WITHIN, &executor)
                .await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| match after {
                Ok(Ok(after)) if after == before => {
                    assistant.check_the_ground(cx);
                    assistant.send(serial, cx);
                }

                Ok(Ok(_)) => assistant.lapse(serial, CHANGED, cx),
                Ok(Err(trouble)) => assistant.lapse(serial, trouble.in_short(), cx),
                Err(_) => assistant.lapse(serial, "the printer did not answer in time", cx),
            });
        });
        cx.notify();
    }

    fn send(&mut self, serial: u64, cx: &mut Context<Self>) {
        let Some(asking) = self.take_the_question(serial) else {
            return;
        };
        let connection = asking.connection;
        let mut sent = Vec::new();

        self.refusals = 0;

        for order in asking.ground.proposal.orders {
            match order {
                Order::Press { action, question } => {
                    sent.push(connection.update(cx, |connection, cx| {
                        connection.press_and_listen(&action, question.as_ref(), cx)
                    }));
                }

                Order::Type(text) => sent.push(connection.update(cx, |connection, cx| {
                    connection.send_typed_and_listen(&text, cx)
                })),

                Order::Write { root, path, text } => {
                    let reach = Reach(connection);

                    return self.write(asking.call, asking.called, reach, (root, path, text), cx);
                }
            }
        }

        let sent = sent
            .into_iter()
            .map(|sent| sent.map_err(|problem| Trouble::of_a_session(&problem)))
            .collect();

        self.wait_for_the_printer(
            asking.call,
            connection,
            sent,
            format!("The person allowed it, and {} did it.", asking.called),
            cx,
        );
    }

    fn write(
        &mut self,
        call: Call,
        called: String,
        reach: Reach,
        (root, path, text): (Root, String, String),
        cx: &mut Context<Self>,
    ) {
        self.run(call, cx, async move |this, cx| {
            let written = reach.write(root, &path, &text, cx).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| match written {
                Ok(()) => {
                    let words = format!(
                        "The person allowed it. {}/{path} is written on {called}.",
                        root.name()
                    );

                    assistant.finish(call, Reply::done(words), "Allowed and done", cx);
                }

                Err(trouble) => assistant.finish(
                    call,
                    trouble.reply("The person allowed it, but the file was not written. "),
                    "Allowed, but it failed",
                    cx,
                ),
            });
        });
    }

    fn wait_for_the_printer(
        &mut self,
        call: Call,
        connection: Entity<Connection>,
        sent: Vec<Result<Asked<Acknowledged>, Trouble>>,
        done: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(running) = self.running.get_mut(&call) {
            running.reads = None;
        }

        self.run(call, cx, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let answers = all_answers(sent)
                .with_timeout(ANSWERED_WITHIN, &executor)
                .await;

            drop(connection);

            let (reply, outcome) = match answers {
                Ok(Ok(())) => (Reply::done(done), "Done"),

                Ok(Err(trouble)) => (
                    trouble.reply("It was allowed, but did not go through. "),
                    "It did not go through",
                ),

                Err(_) => (
                    Reply::done(
                        "It was sent, and the printer is still at it. Look at its state before \
                         you go on.",
                    ),
                    "Sent, still under way",
                ),
            };

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                assistant.finish(call, reply, outcome, cx);
            });
        });
    }

    fn look_at_the_desk(&mut self, cx: &mut Context<Self>) {
        let desk = self.desk.read(cx);

        if !desk.lets_an_assistant_in() && !self.visitors.is_empty() {
            self.forget_calls("You ended it", cx, |_| true);
            self.visitors.clear();
            cx.notify();
        }

        let visible = self.visible(cx);

        self.names.learn(&visible);
        self.refuse_what_is_no_longer_seen(&visible, cx);
        self.check_the_ground(cx);

        let wanted = if self.visitors.is_empty() {
            Vec::new()
        } else {
            visible
        };
        let desk = self.desk.clone();

        self.in_touch.keep_up(&desk, &wanted, cx);
    }

    fn refuse_what_is_no_longer_seen(&mut self, visible: &[SavedPrinter], cx: &mut Context<Self>) {
        let asked_about = self.asking.as_ref().map(|asking| asking.call);
        let unseen: Vec<_> = self
            .running
            .iter()
            .filter(|(call, _)| Some(**call) != asked_about)
            .filter(|(_, running)| {
                running.reads.as_ref().is_some_and(|address| {
                    visible.iter().all(|printer| printer.address.0 != *address)
                })
            })
            .map(|(call, _)| *call)
            .collect();

        for call in unseen {
            self.refuse(call, UNKNOWN_PRINTER, cx);
        }
    }

    fn check_the_ground(&mut self, cx: &mut Context<Self>) {
        let Some(asking) = &self.asking else {
            return;
        };

        let now = self
            .saved(&asking.address, cx)
            .filter(|printer| {
                printer.assistant == Allowed::Asking && Way::to(printer) == asking.way
            })
            .ok_or_else(|| CHANGED.to_owned())
            .and_then(|printer| ground(&printer, &asking.connection, &asking.deed, cx));

        match now {
            Ok(now) if now == asking.ground => {}
            Ok(_) => self.lapse(asking.serial, CHANGED, cx),
            Err(words) => self.lapse(asking.serial, &words, cx),
        }
    }

    fn lapse(&mut self, serial: u64, why: &str, cx: &mut Context<Self>) {
        if let Some(asking) = self.take_the_question(serial) {
            let why = why.trim_end_matches('.');

            self.finish(
                asking.call,
                Reply::refused(format!(
                    "{NOT_DONE}: {why}. Read the printer's state again before you suggest it anew."
                )),
                "Not done: it had changed meanwhile",
                cx,
            );
        }
    }

    fn not_done(&mut self, call: Call, trouble: &Trouble, cx: &mut Context<Self>) {
        self.finish(call, trouble.reply(""), "Not possible", cx);
    }

    fn take_the_question(&mut self, serial: u64) -> Option<Asking> {
        self.asking.take_if(|asking| asking.serial == serial)
    }

    fn visible(&self, cx: &App) -> Vec<SavedPrinter> {
        self.desk
            .read(cx)
            .printers()
            .iter()
            .filter(|printer| printer.assistant != Allowed::Nothing)
            .cloned()
            .collect()
    }

    fn saved(&self, address: &Address, cx: &App) -> Option<SavedPrinter> {
        self.desk
            .read(cx)
            .printers()
            .iter()
            .find(|printer| printer.address.0 == *address)
            .cloned()
    }

    fn named(&self, name: &str, cx: &App) -> Result<SavedPrinter, String> {
        let visible = self.visible(cx);

        self.names
            .find(name, &visible)
            .cloned()
            .map_err(|missing| match missing {
                NotFound::Unknown => UNKNOWN_PRINTER.to_owned(),
                NotFound::Several => format!("{SAME_NAMES}: {}.", self.names.all(&visible)),
            })
    }

    fn to_look_at(&self, name: Option<&str>, cx: &App) -> Result<SavedPrinter, String> {
        match name {
            Some(name) => self.named(name, cx),

            None => self
                .desk
                .read(cx)
                .shown()
                .filter(|printer| printer.assistant != Allowed::Nothing)
                .cloned()
                .ok_or_else(|| NO_PRINTER_OPEN.to_owned()),
        }
    }

    fn to_stop(&self, name: Option<&str>, cx: &App) -> Result<SavedPrinter, String> {
        let visible = self.visible(cx);
        let meant = match (name, &visible[..]) {
            (_, []) => return Err(NO_PRINTER.to_owned()),
            (Some(name), _) => self.names.find(name, &visible).ok(),
            (None, [only]) => Some(only),
            (None, _) => None,
        };

        meant
            .cloned()
            .ok_or_else(|| format!("{NOTHING_STOPPED}: {}.", self.names.all(&visible)))
    }

    pub fn asks_about_another_printer(&self, cx: &App) -> bool {
        let shown = self.desk.read(cx).shown();

        self.asking
            .as_ref()
            .is_some_and(|asking| shown.is_none_or(|printer| printer.address.0 != asking.address))
    }

    fn list(&mut self, call: Call, cx: &mut Context<Self>) {
        let desk = self.desk.clone();
        let mut unheard = Vec::new();

        for printer in self.visible(cx) {
            if let Ok(connection) = self.in_touch.reach(&desk, &printer, cx)
                && !in_touch::is_known_to_answer(connection.read(cx))
            {
                unheard.push(connection);
            }
        }

        if unheard.is_empty() {
            let reply = self.printers(cx);

            return self.finish(call, reply, "Answered", cx);
        }

        self.run(call, cx, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let given_up_at = executor.now() + SETTLED_WITHIN;

            for connection in unheard {
                let left = given_up_at.saturating_duration_since(executor.now());

                let _it_is_listed_as_it_stands =
                    in_touch::until(&connection, in_touch::is_known_to_answer, cx)
                        .with_timeout(left, &executor)
                        .await;
            }

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                let reply = assistant.printers(cx);

                assistant.finish(call, reply, "Answered", cx);
            });
        });
    }

    fn printers(&mut self, cx: &mut Context<Self>) -> Reply {
        let visible = self.visible(cx);
        let desk = self.desk.clone();
        let open = desk
            .read(cx)
            .shown()
            .map(|printer| printer.address.0.clone());

        let printers: Vec<_> = visible
            .iter()
            .map(|printer| {
                let state = self
                    .in_touch
                    .reach(&desk, printer, cx)
                    .map_or("No connection", |connection| {
                        in_touch::in_short(connection.read(cx))
                    });

                serde_json::json!({
                    "name": self.names.called(printer, &visible),
                    "is_open_in_the_window": Some(&printer.address.0) == open.as_ref(),
                    "state": state,
                    "you_may": match printer.assistant {
                        Allowed::Nothing => "nothing",
                        Allowed::Reading => "read",
                        Allowed::Asking => "read, and ask the person to act",
                    },
                    "gcode_as_text": printer.assistant_gcode
                })
            })
            .collect();

        if printers.is_empty() {
            return Reply::refused(NO_PRINTER);
        }

        Reply::done(
            "The printers tiller lets you see. Each can be read, whichever is open: use its name as it stands here.",
        )
        .with(serde_json::json!({"printers": printers}))
    }

    fn run(
        &mut self,
        call: Call,
        cx: &mut Context<Self>,
        work: impl AsyncFnOnce(WeakEntity<Self>, &mut AsyncApp) + 'static,
    ) {
        let task = cx.spawn(work);

        if let Some(running) = self.running.get_mut(&call)
            && let Some(before) = running.task.replace(task)
        {
            before.detach();
        }
    }

    fn refuse(&mut self, call: Call, words: impl Into<String>, cx: &mut Context<Self>) {
        self.finish(call, Reply::refused(words), "Refused by tiller", cx);
    }

    fn finish(&mut self, call: Call, reply: Reply, outcome: &str, cx: &mut Context<Self>) {
        let Some(running) = self.running.remove(&call) else {
            return;
        };
        let outcome = if reply.is_refusal && outcome == "Answered" {
            "Could not be read"
        } else {
            outcome
        };
        let visible = self.visible(cx);

        let about = visible
            .iter()
            .find(|printer| Some(&printer.address.0) == running.about.as_ref())
            .map(|printer| self.names.called(printer, &visible));
        let reply = reply.fit_to_leave(&self.desk.read(cx).secrets(cx));

        let reply = match about {
            Some(called) => reply.naming(&shown(&called)),
            None => reply,
        };

        if let Some(task) = running.task {
            task.detach();
        }

        if let Some(visitor) = self.visitors.get(&call.visitor) {
            visitor.tell(&Told { id: call.id, reply });
        }

        self.record.end(running.entry, outcome.to_owned());
        cx.notify();
    }

    fn forget_calls(
        &mut self,
        why: &str,
        cx: &mut Context<Self>,
        is_meant: impl Fn(&Call) -> bool,
    ) {
        self.asking.take_if(|asking| is_meant(&asking.call));

        let forgotten: Vec<_> = self
            .running
            .extract_if(|call, _| is_meant(call))
            .map(|(_, running)| running.entry)
            .collect();

        for entry in forgotten {
            self.record.end(entry, why.to_owned());
        }

        cx.notify();
    }
}

fn ground(
    printer: &SavedPrinter,
    connection: &Entity<Connection>,
    deed: &Deed,
    cx: &App,
) -> Result<Ground, String> {
    connection
        .read(cx)
        .read(|session| Ground::of(deed, session, printer.assistant_gcode))
}

fn takes_a_look_first(deed: &Deed) -> bool {
    matches!(deed, Deed::Start { .. } | Deed::WriteFile { .. })
}

async fn facts(reach: &Reach, deed: &Deed, cx: &mut AsyncApp) -> Result<Facts, Trouble> {
    match deed {
        Deed::Start { file } => Ok(Facts {
            file: Some(reach.print_file(file, cx).await?),
        }),

        Deed::WriteFile { root, path, .. } => {
            let listed = reach.list(*root, cx).await?;

            if listed
                .iter()
                .any(|file| file.path.eq_ignore_ascii_case(path))
            {
                return Err(Trouble::ours(FILE_EXISTS));
            }

            Ok(Facts::default())
        }

        _ => Ok(Facts::default()),
    }
}

async fn all_answers(sent: Vec<Result<Asked<Acknowledged>, Trouble>>) -> Result<(), Trouble> {
    for sent in sent {
        sent?
            .answer()
            .await
            .map_err(|problem| Trouble::of_a_call(&problem))?;
    }

    Ok(())
}

fn fit_for_a_name(client: &str) -> String {
    let name = shown(client).replace(['\n', '\t'], " ");

    match name.trim() {
        "" => UNNAMED.to_owned(),
        name => bounded(name, LONGEST_CLIENT_NAME),
    }
}

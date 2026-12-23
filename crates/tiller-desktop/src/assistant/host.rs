use std::{
    collections::{BTreeMap, HashMap},
    io::Write as _,
    net::TcpStream,
    time::{Duration, Instant},
};

use async_channel::Sender;
use gpui::{
    App, AsyncApp, Context, Entity, EntityId, FutureExt as _, Subscription, Task, WeakEntity,
};
use tiller_client::Session;
use tiller_link::Address;
use tiller_protocol::calls::printer::Acknowledged;

use crate::{
    assistant::{
        answering,
        asking::{Ground, Order, Proposal},
        files::{PrintFile, Reach, Trouble},
        foreign::{bounded, shown},
        limits::{
            ANSWERED_WITHIN, ARMED_AFTER, Allowance, CHECKED_WITHIN, LAPSES_AFTER, READ_WITHIN,
            REFUSALS_IN_A_ROW, VISITORS,
        },
        reading,
        record::{Entry, Record},
        reply::Reply,
        tools::{Deed, Kind, Look, Request, Tool},
        visitors::{News, Visitor},
        wire::{FULL, OFF, Said, Told, WELCOME},
    },
    clock::since_the_epoch,
    connection::{Asked, Connection, Heard},
    desk::Desk,
    preferences::{Allowed, SavedPrinter},
};

const NEWS_WAITING: usize = 64;
const LONGEST_CLIENT_NAME: usize = 60;
const UNNAMED: &str = "An assistant";

const UNKNOWN_PRINTER: &str =
    "tiller has no printer of that name that you may see. list_printers names them.";
const NO_PRINTER_OPEN: &str = "No printer that you may see is open in tiller. The person can open one, or let you see it \
     under Settings, Assistant.";
const SAME_NAMES: &str =
    "Several printers have this name. Ask the person to give them different names in tiller.";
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
    connection: EntityId,
    deed: Deed,
    shown_at: Instant,
    _lapsing: Task<()>,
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
    followed: Option<Followed>,
    _listening: Task<()>,
}

struct Followed {
    connection: EntityId,
    _hearing: Subscription,
    _standing: Subscription,
}

struct Open {
    printer: SavedPrinter,
    connection: Entity<Connection>,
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
            followed: None,
            _listening: listening,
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

        self.running.insert(call, Running { entry, task: None });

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
            Request::ListPrinters => {
                let reply = self.printers(cx);

                self.finish(call, reply, "Answered", cx);
            }

            Request::Explain(gcode) => {
                let reference = self.with_the_open_printer(cx, reading::reference);
                let reply = Reply::done("Explained by tiller's own reference. Nothing was run.")
                    .with(reading::explained(&reference, &gcode));

                self.finish(call, reply, "Answered", cx);
            }

            Request::Search(words) => {
                let reference = self.with_the_open_printer(cx, reading::reference);
                let reply = Reply::done("From tiller's own reference. Nothing was run.")
                    .with(reading::found(&reference, &words));

                self.finish(call, reply, "Answered", cx);
            }

            Request::Look { printer, at } => match self.open_printer(printer.as_deref(), cx) {
                Ok(open) => self.look(call, &open, at, cx),
                Err(words) => self.refuse(call, words, cx),
            },

            Request::Act { printer, deed } => match self.may_ask(&printer, cx) {
                Ok(open) => self.prepare(call, client, open, deed, cx),
                Err(words) => self.refuse(call, words, cx),
            },

            Request::Stop { printer } => match self.open_printer(printer.as_deref(), cx) {
                Ok(open) => self.stop(call, &open, cx),
                Err(words) => self.refuse(call, words, cx),
            },
        }
    }

    fn look(&mut self, call: Call, open: &Open, at: Look, cx: &mut Context<Self>) {
        let name = open.printer.name.clone();
        let at_once = open
            .connection
            .read(cx)
            .read(|session| answering::at_once(session, &at));

        if let Some(found) = at_once {
            return self.finish(call, answering::reply(&name, found), "Answered", cx);
        }

        let reach = Reach(open.connection.downgrade());

        self.run(call, cx, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let found = answering::after_asking(reach, at, cx)
                .with_timeout(READ_WITHIN, &executor)
                .await
                .unwrap_or_else(|_| Err(Trouble::ours("The printer did not answer in time.")));
            let reply = answering::reply(&name, found);

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| {
                assistant.finish(call, reply, "Answered", cx);
            });
        });
    }

    fn stop(&mut self, call: Call, open: &Open, cx: &mut Context<Self>) {
        let sent = open
            .connection
            .update(cx, Connection::stop_and_listen)
            .map_err(|problem| Trouble::of_a_session(&problem));

        self.wait_for_the_printer(
            call,
            vec![sent],
            "The emergency stop was sent. Klipper has shut down: a person has to look at the \
             printer and restart it.",
            cx,
        );
    }

    fn may_ask(&self, printer: &str, cx: &App) -> Result<Open, String> {
        let open = self.open_printer(Some(printer), cx)?;

        let refused = if open.printer.assistant != Allowed::Asking {
            ONLY_READING
        } else if self.has_to_wait_for_a_person() {
            A_PERSON_HAS_TO_BEGIN
        } else if self.asking.is_some() {
            ANOTHER_QUESTION
        } else if cx.windows().is_empty() {
            NO_WINDOW
        } else {
            return Ok(open);
        };

        Err(refused.to_owned())
    }

    fn prepare(
        &mut self,
        call: Call,
        client: String,
        open: Open,
        deed: Deed,
        cx: &mut Context<Self>,
    ) {
        if let Err(words) = ground(&open, &deed, cx) {
            return self.refuse(call, words, cx);
        }

        if !self.questions.take(cx.background_executor().now()) {
            return self.refuse(call, TOO_MANY_QUESTIONS, cx);
        }

        if !takes_a_look_first(&deed) {
            return self.ask(call, client, &open.printer.name, deed, Facts::default(), cx);
        }

        let reach = Reach(open.connection.downgrade());

        self.run(call, cx, async move |this, cx| {
            let found = facts(&reach, &deed, cx).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| match found {
                Ok(facts) => assistant.ask(call, client, &open.printer.name, deed, facts, cx),
                Err(trouble) => assistant.not_done(call, &trouble, cx),
            });
        });
    }

    fn ask(
        &mut self,
        call: Call,
        client: String,
        printer: &str,
        deed: Deed,
        facts: Facts,
        cx: &mut Context<Self>,
    ) {
        let asked = self
            .may_ask(printer, cx)
            .and_then(|open| ground(&open, &deed, cx).map(|ground| (open, ground)));

        let (open, ground) = match asked {
            Ok(asked) => asked,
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

        self.next_question += 1;
        self.asking = Some(Asking {
            serial,
            client,
            printer: open.printer.name,
            stage: Stage::Open,
            ground,
            facts,
            call,
            address: open.printer.address.0,
            connection: open.connection.entity_id(),
            deed,
            shown_at: cx.background_executor().now(),
            _lapsing: lapsing,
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

        self.run(call, cx, async move |this, cx| {
            let Ok(Some(reach)) = this.update(cx, |assistant, cx| {
                let connection = assistant.desk.read(cx).connection()?;

                Some(Reach(connection.downgrade()))
            }) else {
                return;
            };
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
        let Some(connection) = self.desk.read(cx).connection().cloned() else {
            return self.lapse(serial, CHANGED, cx);
        };
        let Some(asking) = self.take_the_question(serial) else {
            return;
        };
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
                    let reach = Reach(connection.downgrade());

                    return self.write(asking.call, reach, root, path, text, cx);
                }
            }
        }

        let sent = sent
            .into_iter()
            .map(|sent| sent.map_err(|problem| Trouble::of_a_session(&problem)))
            .collect();

        self.wait_for_the_printer(
            asking.call,
            sent,
            "The person allowed it, and the printer did it.",
            cx,
        );
    }

    fn write(
        &mut self,
        call: Call,
        reach: Reach,
        root: super::tools::Root,
        path: String,
        text: String,
        cx: &mut Context<Self>,
    ) {
        self.run(call, cx, async move |this, cx| {
            let written = reach.write(root, &path, &text, cx).await;

            let _the_app_may_be_gone = this.update(cx, |assistant, cx| match written {
                Ok(()) => {
                    let words =
                        format!("The person allowed it. {}/{path} is written.", root.name());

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
        sent: Vec<Result<Asked<Acknowledged>, Trouble>>,
        done: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.run(call, cx, async move |this, cx| {
            let executor = cx.background_executor().clone();
            let answers = all_answers(sent)
                .with_timeout(ANSWERED_WITHIN, &executor)
                .await;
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

        let connection = self.desk.read(cx).connection().cloned();
        let followed = self.followed.as_ref().map(|followed| followed.connection);

        if connection.as_ref().map(Entity::entity_id) != followed {
            self.followed = connection.map(|connection| Followed {
                connection: connection.entity_id(),
                _hearing: cx.subscribe(&connection, |assistant, _, _: &Heard, cx| {
                    assistant.check_the_ground(cx);
                }),
                _standing: cx.observe(&connection, |assistant, _, cx| {
                    assistant.check_the_ground(cx);
                }),
            });
        }

        self.check_the_ground(cx);
    }

    fn check_the_ground(&mut self, cx: &mut Context<Self>) {
        let Some(asking) = &self.asking else {
            return;
        };

        let now = self
            .open_printer(Some(&asking.printer), cx)
            .and_then(|open| {
                let is_the_same = open.printer.address.0 == asking.address
                    && open.connection.entity_id() == asking.connection
                    && open.printer.assistant == Allowed::Asking;

                if is_the_same {
                    ground(&open, &asking.deed, cx)
                } else {
                    Err(CHANGED.to_owned())
                }
            });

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

    fn open_printer(&self, name: Option<&str>, cx: &App) -> Result<Open, String> {
        let desk = self.desk.read(cx);
        let open = desk
            .shown()
            .filter(|printer| printer.assistant != Allowed::Nothing);

        if let Some(name) = name {
            let named: Vec<_> = desk
                .printers()
                .iter()
                .filter(|printer| printer.assistant != Allowed::Nothing)
                .filter(|printer| printer.name.trim().eq_ignore_ascii_case(name.trim()))
                .collect();

            match named[..] {
                [] => return Err(UNKNOWN_PRINTER.to_owned()),
                [only] if Some(only) == open => {}

                [only] => {
                    return Err(format!(
                        "{} is not open in tiller's window, and only the printer that is open can \
                         be read or used. Ask the person to open it.",
                        only.name
                    ));
                }

                _ => return Err(SAME_NAMES.to_owned()),
            }
        }

        match (open, desk.connection()) {
            (Some(printer), Some(connection)) => Ok(Open {
                printer: printer.clone(),
                connection: connection.clone(),
            }),

            _ => Err(NO_PRINTER_OPEN.to_owned()),
        }
    }

    fn with_the_open_printer<T>(&self, cx: &App, look: impl Fn(Option<&Session>) -> T) -> T {
        match self.open_printer(None, cx) {
            Ok(open) => open.connection.read(cx).read(|session| look(Some(session))),
            Err(_) => look(None),
        }
    }

    fn printers(&self, cx: &App) -> Reply {
        let desk = self.desk.read(cx);
        let open = desk.shown().map(|printer| printer.address.0.clone());

        let printers: Vec<_> = desk
            .printers()
            .iter()
            .filter(|printer| printer.assistant != Allowed::Nothing)
            .map(|printer| {
                let is_open = Some(&printer.address.0) == open.as_ref();
                let state = desk.connection().filter(|_| is_open).map(|connection| {
                    connection
                        .read(cx)
                        .read(|session| session.summary().headline)
                });

                serde_json::json!({
                    "name": printer.name,
                    "is_open_in_the_window": is_open,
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
            return Reply::refused(NO_PRINTER_OPEN);
        }

        Reply::done("The printers tiller lets you see. Only the open one can be read or used.")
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
        let reply = reply.fit_to_leave(&self.desk.read(cx).secrets(cx));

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

fn ground(open: &Open, deed: &Deed, cx: &App) -> Result<Ground, String> {
    open.connection
        .read(cx)
        .read(|session| Ground::of(deed, session, open.printer.assistant_gcode))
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

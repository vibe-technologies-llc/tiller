use std::{
    collections::HashMap,
    io::{self, BufReader, Write},
    mem,
    net::{Shutdown, TcpStream},
    path::{Path, PathBuf},
    sync::Arc,
    thread,
};

use parking_lot::Mutex;
use serde_json::Value;

use crate::{
    assistant::{
        mcp::{Asked, Conversation, Era, Step, answer_to_a_call},
        reply::Reply,
        wire::{LONGEST_LINE, Said, Told, read_line},
    },
    instance::{NotLetIn, Timing, visit},
};

const LONGEST_MESSAGE: usize = 1024 * 1024;

const NOT_RUNNING: &str = "The tiller app is not running on this computer, so nothing can be read or done. Ask the \
     person to open it.";
const SWITCHED_OFF: &str = "Assistants are switched off in tiller. The person can let one in under Settings, \
     Assistant. Nobody else can.";
const TOO_MANY: &str = "Too many assistants are connected to tiller already.";
const SILENT: &str = "The tiller app does not answer. Ask the person to look at its window.";
const ENDED: &str = "tiller ended the connection before it answered, or was closed. Nothing more is sent for \
     this call. Read the printer's state before you assume anything.";

type Waiting = Arc<Mutex<Calls>>;

#[derive(Default)]
struct Calls {
    is_over: bool,
    next: u64,
    waiting: HashMap<u64, (Value, Era)>,
}

struct Out<W>(Arc<Mutex<W>>);

struct App {
    stream: TcpStream,
    waiting: Waiting,
}

pub struct Bridge<W> {
    folder: PathBuf,
    conversation: Conversation,
    out: Out<W>,
    app: Option<App>,
}

pub fn serve(folder: &Path) -> io::Result<()> {
    Bridge::new(folder, io::stdout()).run(BufReader::new(io::stdin()))
}

impl<W> Clone for Out<W> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<W: Write> Out<W> {
    fn say(&self, message: &Value) -> io::Result<()> {
        let mut out = self.0.lock();

        writeln!(out, "{message}")?;
        out.flush()
    }
}

impl<W: Write + Send + 'static> Bridge<W> {
    fn new(folder: &Path, out: W) -> Self {
        Self {
            folder: folder.to_owned(),
            conversation: Conversation::default(),
            out: Out(Arc::new(Mutex::new(out))),
            app: None,
        }
    }

    fn run(&mut self, mut heard: impl io::BufRead) -> io::Result<()> {
        loop {
            match read_line(&mut heard, LONGEST_MESSAGE) {
                Ok(Some(line)) => {
                    for step in self.conversation.heard(&line) {
                        self.take(step)?;
                    }
                }

                Ok(None) => return Ok(()),

                Err(problem) if problem.kind() == io::ErrorKind::InvalidData => {
                    return self.out.say(&Conversation::too_long());
                }

                Err(problem) => return Err(problem),
            }
        }
    }

    fn take(&mut self, step: Step) -> io::Result<()> {
        match step {
            Step::Say(message) => self.out.say(&message),

            Step::GreetTheApp { client } => {
                if let Ok(app) = self.app() {
                    let _a_call_finds_out = app.say(&Said::Hello { client });
                }

                Ok(())
            }

            Step::Withdraw(id) => {
                if let Some(app) = &self.app {
                    app.withdraw(&id);
                }

                Ok(())
            }

            Step::Ask(asked) => {
                let answered = match self.app() {
                    Ok(app) => app.ask(&asked).map_err(|_| ENDED),
                    Err(words) => Err(words),
                };

                match answered {
                    Ok(()) => Ok(()),

                    Err(words) => {
                        self.app = None;
                        self.out.say(&answer_to_a_call(
                            &asked.id,
                            asked.era,
                            &Reply::refused(words),
                        ))
                    }
                }
            }
        }
    }

    fn app(&mut self) -> Result<&App, &'static str> {
        if self.app.as_ref().is_some_and(App::has_left) {
            self.app = None;
        }

        match &mut self.app {
            Some(app) => Ok(app),

            none => {
                let stream =
                    visit(&self.folder, Timing::USUAL).map_err(|problem| match problem {
                        NotLetIn::NobodyThere => NOT_RUNNING,
                        NotLetIn::SwitchedOff => SWITCHED_OFF,
                        NotLetIn::Full => TOO_MANY,

                        NotLetIn::Silent(problem) => {
                            eprintln!("tiller: the app does not answer: {problem}");
                            SILENT
                        }
                    })?;
                let app = App::follow(stream, self.out.clone()).map_err(|_| SILENT)?;

                Ok(none.insert(app))
            }
        }
    }
}

impl App {
    fn follow<W: Write + Send + 'static>(stream: TcpStream, out: Out<W>) -> io::Result<Self> {
        let waiting = Waiting::default();
        let (heard, asked) = (stream.try_clone()?, Arc::clone(&waiting));

        thread::Builder::new()
            .name("tiller-app-reader".to_owned())
            .spawn(move || {
                let _whoever_started_this_may_be_gone = answer_all(heard, &asked, &out);
            })?;

        Ok(Self { stream, waiting })
    }

    fn has_left(&self) -> bool {
        self.waiting.lock().is_over
    }

    fn say(&self, said: &Said) -> io::Result<()> {
        let mut line = serde_json::to_vec(said)?;

        if line.len() > LONGEST_LINE {
            return Err(io::ErrorKind::InvalidInput.into());
        }

        line.push(b'\n');
        (&self.stream).write_all(&line)
    }

    fn ask(&self, asked: &Asked) -> io::Result<()> {
        let id = {
            let mut calls = self.waiting.lock();

            let id = calls.next;

            if calls.is_over {
                return Err(io::ErrorKind::NotConnected.into());
            }

            calls.next += 1;
            calls.waiting.insert(id, (asked.id.clone(), asked.era));
            id
        };
        let said = self.say(&Said::Ask {
            id,
            client: asked.client.clone(),
            tool: asked.tool.name().to_owned(),
            arguments: asked.arguments.clone(),
        });

        match said {
            Err(problem) if self.waiting.lock().waiting.remove(&id).is_some() => Err(problem),
            _ => Ok(()),
        }
    }

    fn withdraw(&self, wanted: &Value) {
        let mut calls = self.waiting.lock();

        let found = calls
            .waiting
            .iter()
            .find(|(_, (id, _))| id == wanted)
            .map(|(number, _)| *number);

        if let Some(id) = found {
            calls.waiting.remove(&id);
            drop(calls);

            let _the_app_may_be_gone = self.say(&Said::Cancel { id });
        }
    }
}

impl Drop for App {
    fn drop(&mut self) {
        let _it_may_be_gone_already = self.stream.shutdown(Shutdown::Both);
    }
}

fn answer_all<W: Write>(stream: TcpStream, asked: &Waiting, out: &Out<W>) -> io::Result<()> {
    let mut stream = BufReader::new(stream);

    while let Ok(Some(line)) = read_line(&mut stream, LONGEST_LINE) {
        let Ok(Told { id, reply }) = serde_json::from_slice(&line) else {
            break;
        };
        let found = asked.lock().waiting.remove(&id);

        if let Some((id, era)) = found {
            out.say(&answer_to_a_call(&id, era, &reply))?;
        }
    }

    let left = {
        let mut calls = asked.lock();

        calls.is_over = true;
        mem::take(&mut calls.waiting)
    };

    for (id, era) in left.into_values() {
        out.say(&answer_to_a_call(&id, era, &Reply::refused(ENDED)))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests;

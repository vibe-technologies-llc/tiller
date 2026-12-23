use std::{
    io::{self, BufReader, Write as _},
    net::{Shutdown, TcpStream},
    sync::mpsc::{Receiver, SyncSender, sync_channel},
    thread,
};

use async_channel::Sender;

use crate::assistant::wire::{LONGEST_LINE, Said, Told, WRITTEN_WITHIN, read_line};

const ANSWERS_WAITING: usize = 256;

pub enum News {
    Said(Said),
    Left,
}

pub struct Visitor {
    pub client: Option<String>,
    stream: TcpStream,
    answers: SyncSender<String>,
}

impl Visitor {
    pub fn receive(stream: TcpStream, number: u64, told: Sender<(u64, News)>) -> io::Result<Self> {
        stream.set_read_timeout(None)?;
        stream.set_write_timeout(Some(WRITTEN_WITHIN))?;

        let (heard, written) = (stream.try_clone()?, stream.try_clone()?);
        let (answers, waiting) = sync_channel(ANSWERS_WAITING);

        thread::Builder::new()
            .name("tiller-assistant-reader".to_owned())
            .spawn(move || {
                pass_on(heard, number, &told);

                let _the_app_may_be_gone = told.send_blocking((number, News::Left));
            })?;
        thread::Builder::new()
            .name("tiller-assistant-writer".to_owned())
            .spawn(move || {
                let _the_reader_tells_that_it_is_gone = write_out(written, &waiting);
            })?;

        Ok(Self {
            client: None,
            stream,
            answers,
        })
    }

    pub fn tell(&self, told: &Told) {
        let is_told =
            serde_json::to_string(told).is_ok_and(|line| self.answers.try_send(line).is_ok());

        if !is_told {
            self.hang_up();
        }
    }

    fn hang_up(&self) {
        let _it_may_be_gone_already = self.stream.shutdown(Shutdown::Both);
    }
}

impl Drop for Visitor {
    fn drop(&mut self) {
        self.hang_up();
    }
}

fn pass_on(stream: TcpStream, number: u64, told: &Sender<(u64, News)>) {
    let mut stream = BufReader::new(stream);

    while let Ok(Some(line)) = read_line(&mut stream, LONGEST_LINE) {
        let Ok(said) = serde_json::from_slice(&line) else {
            return;
        };

        if told.send_blocking((number, News::Said(said))).is_err() {
            return;
        }
    }
}

fn write_out(mut stream: TcpStream, waiting: &Receiver<String>) -> io::Result<()> {
    for mut line in waiting {
        line.push('\n');
        stream.write_all(line.as_bytes())?;
    }

    Ok(())
}

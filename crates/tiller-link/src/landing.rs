use std::{fmt::Write as _, io, time::Duration};

use httparse::{EMPTY_HEADER, Status};
use tiller_client::{CloudflareError, Errand};
use tiller_protocol::Secret;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    select,
    sync::{Notify, mpsc},
    task::JoinSet,
    time::timeout,
};

const PATH: &str = "/signed-in";
const THANKS: &str = "/thanks";
const LARGEST_HEAD: usize = 16 * 1024;
const MOST_HEADERS: usize = 64;
const MOST_AT_ONCE: usize = 16;
const SLOWEST_BROWSER: Duration = Duration::from_secs(5);

pub struct Landing {
    listener: TcpListener,
    port: u16,
}

#[derive(Debug, PartialEq, Eq)]
struct Reply {
    status: &'static str,
    goes_on_to: Option<&'static str>,
    headline: &'static str,
    words: &'static str,
}

#[derive(Debug, PartialEq, Eq)]
struct Asked<'a> {
    path: &'a str,
    query: &'a str,
}

const NOT_HERE: Reply = Reply {
    status: "404 Not Found",
    goes_on_to: None,
    headline: "Nothing here",
    words: "tiller only waits here for Cloudflare's answer to a sign-in.",
};
const NOT_FROM_THERE: Reply = Reply {
    status: "403 Forbidden",
    goes_on_to: None,
    headline: "This is not the answer tiller waits for",
    words: "Start the sign-in again from tiller.",
};
const USED_UP: Reply = Reply {
    status: "410 Gone",
    goes_on_to: None,
    headline: "This sign-in has been answered already",
    words: "Go back to tiller. If it still asks, start again from there.",
};
const ANSWERED: Reply = Reply {
    status: "303 See Other",
    goes_on_to: Some(THANKS),
    headline: "Go back to tiller",
    words: "It has Cloudflare's answer. This window can be closed.",
};
const THANK_YOU: Reply = Reply {
    status: "200 OK",
    goes_on_to: None,
    ..ANSWERED
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Served {
    NotThanked,
    Thanked,
}

impl Landing {
    pub async fn open() -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await?;
        let port = listener.local_addr()?.port();

        Ok(Self { listener, port })
    }

    pub fn comes_back_to(&self) -> String {
        format!("http://{}{PATH}", self.authority())
    }

    pub async fn answer_browsers(
        &self,
        errand: &Errand,
        found: mpsc::Sender<Result<Secret, CloudflareError>>,
        thanked: &Notify,
    ) {
        let authority = self.authority();
        let mut browsers = JoinSet::new();
        let (asks, mut asked) = mpsc::channel::<(String, TcpStream)>(MOST_AT_ONCE);
        let mut is_answered = false;

        loop {
            select! {
                accepted = self.listener.accept(), if browsers.len() < MOST_AT_ONCE => {
                    if let Ok((browser, _)) = accepted {
                        browsers.spawn(listen_to(browser, asks.clone()));
                    }
                }

                Some(served) = browsers.join_next() => {
                    if matches!(served, Ok(Served::Thanked)) {
                        thanked.notify_one();
                    }
                }

                Some((head, browser)) = asked.recv() => {
                    let (reply, answer) = judge(&head, &authority, errand, is_answered);

                    if let Some(answer) = answer {
                        is_answered = true;
                        let _nobody_waits_any_more = found.try_send(answer);
                    }

                    browsers.spawn(reply_to(browser, reply));
                }
            }
        }
    }

    fn authority(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }
}

fn judge(
    head: &str,
    authority: &str,
    errand: &Errand,
    is_answered: bool,
) -> (Reply, Option<Result<Secret, CloudflareError>>) {
    let Some(asked) = understand(head, authority) else {
        return (NOT_FROM_THERE, None);
    };

    match asked.path {
        THANKS if is_answered => (THANK_YOU, None),
        PATH if is_answered => (USED_UP, None),

        PATH => match errand.is_answered_by(asked.query) {
            Err(CloudflareError::AnotherSignIn) => (NOT_FROM_THERE, None),
            answer => (ANSWERED, Some(answer)),
        },

        _ => (NOT_HERE, None),
    }
}

fn understand<'a>(head: &'a str, authority: &str) -> Option<Asked<'a>> {
    let mut headers = [EMPTY_HEADER; MOST_HEADERS];

    let mut request = httparse::Request::new(&mut headers);

    if !matches!(request.parse(head.as_bytes()), Ok(Status::Complete(_))) {
        return None;
    }

    let named = |name: &str| {
        let mut named = request
            .headers
            .iter()
            .filter(|header| header.name.eq_ignore_ascii_case(name))
            .map(|header| header.value);

        (named.next(), named.next())
    };

    let is_for_us = named("host") == (Some(authority.as_bytes()), None);
    let is_a_page_being_opened =
        matches!(named("sec-fetch-mode"), (None | Some(b"navigate"), None));
    let is_a_window = matches!(named("sec-fetch-dest"), (None | Some(b"document"), None));

    if request.method != Some("GET") || !is_for_us || !is_a_page_being_opened || !is_a_window {
        return None;
    }

    let target = request.path?;
    let (path, query) = target.split_once('?').unwrap_or((target, ""));

    Some(Asked { path, query })
}

async fn listen_to(mut browser: TcpStream, asks: mpsc::Sender<(String, TcpStream)>) -> Served {
    let read = timeout(SLOWEST_BROWSER, async {
        let mut head = Vec::new();
        let mut piece = [0; 4 * 1024];

        while !head.windows(4).any(|end| end == b"\r\n\r\n") {
            match browser.read(&mut piece).await {
                Ok(read) if read > 0 && head.len() < LARGEST_HEAD => {
                    head.extend_from_slice(&piece[..read]);
                }

                Ok(_) | Err(_) => return None,
            }
        }

        String::from_utf8(head).ok()
    });

    if let Ok(Some(head)) = read.await {
        let _the_sign_in_is_over = asks.send((head, browser)).await;
    }

    Served::NotThanked
}

async fn reply_to(mut browser: TcpStream, reply: Reply) -> Served {
    let _whoever_is_slow_is_left = timeout(SLOWEST_BROWSER, async {
        browser.write_all(reply.written().as_bytes()).await?;
        browser.shutdown().await
    })
    .await;

    if reply == THANK_YOU {
        Served::Thanked
    } else {
        Served::NotThanked
    }
}

impl Reply {
    fn written(&self) -> String {
        let page = format!(
            "<!doctype html><html lang=\"en\"><meta charset=\"utf-8\"><title>tiller</title>\
             <h1>{}</h1><p>{}</p></html>",
            self.headline, self.words
        );
        let mut written = format!(
            "HTTP/1.1 {}\r\n\
             Content-Type: text/html; charset=utf-8\r\n\
             Content-Length: {}\r\n\
             Content-Security-Policy: default-src 'none'; frame-ancestors 'none'\r\n\
             Referrer-Policy: no-referrer\r\n\
             X-Content-Type-Options: nosniff\r\n\
             Cache-Control: no-store\r\n\
             Connection: close\r\n",
            self.status,
            page.len()
        );

        if let Some(path) = self.goes_on_to {
            let _a_string_takes_everything = write!(written, "Location: {path}\r\n");
        }

        written.push_str("\r\n");
        written.push_str(&page);
        written
    }
}

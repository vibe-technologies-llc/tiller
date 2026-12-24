use tokio::{net::TcpListener, task::JoinHandle};

use super::*;

const LIMIT: Duration = Duration::from_secs(10);
const PATH: &str = "/server/files/gcodes/.thumbs/benchy%20one-300x300.png?modified=1706359465";
const PATH_WITHOUT_QUERY: &str = "/server/files/gcodes/.thumbs/benchy%20one-300x300.png";

struct Told {
    asked: String,
    fetched: Result<Vec<u8>, LinkError>,
}

async fn answer_with(answer: &'static [u8], prefix: &str, path: &str) -> Told {
    run(answer, prefix, path, Errand::Whole).await
}

async fn run(answer: &'static [u8], prefix: &str, path: &str, errand: Errand) -> Told {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let wanted = Wanted {
        address: format!("http://127.0.0.1:{port}{prefix}").parse().unwrap(),
        vouching: Vouching::default(),
        path: path.to_owned(),
        largest: 10,
        limit: LIMIT,
        pass: None,
        errand,
    };

    let server: JoinHandle<String> = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut asked = Vec::new();

        while !asked.ends_with(b"\r\n\r\n") {
            asked.push(stream.read_u8().await.unwrap());
        }

        let said = String::from_utf8_lossy(&asked).into_owned();
        let follows = said
            .lines()
            .find_map(|line| line.strip_prefix("Content-Length: "))
            .map_or(0, |length| length.parse().unwrap());
        let mut body = vec![0; follows];

        stream.read_exact(&mut body).await.unwrap();
        asked.extend(body);
        stream.write_all(answer).await.unwrap();
        String::from_utf8(asked).unwrap()
    });
    let fetched = Fetch::start(wanted).unwrap().finish().await;

    Told {
        asked: server.await.unwrap(),
        fetched,
    }
}

async fn problem_after(answer: &'static [u8]) -> LinkError {
    answer_with(answer, "", PATH).await.fetched.unwrap_err()
}

#[tokio::test]
async fn a_file_is_asked_for_under_the_printers_path_and_comes_back_whole() {
    let told = answer_with(
        b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\npicture",
        "/voron",
        PATH,
    )
    .await;

    assert_eq!(told.fetched.unwrap(), b"picture");
    assert!(
        told.asked
            .starts_with(&format!("GET /voron{PATH} HTTP/1.0\r\nHost: 127.0.0.1:"))
    );
}

#[tokio::test]
async fn a_file_without_a_length_ends_where_the_server_hangs_up() {
    let told = answer_with(b"HTTP/1.0 200 OK\r\n\r\npicture", "", PATH).await;

    assert_eq!(told.fetched.unwrap(), b"picture");
}

#[tokio::test]
async fn more_than_is_wanted_is_never_kept() {
    let announced = problem_after(b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n").await;
    let sent = problem_after(b"HTTP/1.0 200 OK\r\n\r\nfar more than ten bytes").await;

    assert!(matches!(announced, LinkError::TooLarge));
    assert!(matches!(sent, LinkError::TooLarge));
}

#[tokio::test]
async fn a_part_is_the_same_whether_the_server_cuts_it_out_or_sends_everything() {
    let errand = || Errand::Part { from: 3, length: 4 };
    let cut_out = run(
        b"HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\n\r\n3456",
        "",
        PATH,
        errand(),
    )
    .await;
    let everything = run(
        b"HTTP/1.1 200 OK\r\nContent-Length: 20\r\n\r\n0123456789",
        "",
        PATH,
        errand(),
    )
    .await;

    assert!(cut_out.asked.contains("\r\nRange: bytes=3-6\r\n"));
    assert_eq!(cut_out.fetched.unwrap(), b"3456");
    assert_eq!(everything.fetched.unwrap(), b"3456");
}

#[tokio::test]
async fn what_is_handed_over_arrives_whole() {
    let told = run(
        b"HTTP/1.1 201 Created\r\nContent-Length: 2\r\n\r\n{}",
        "",
        "/server/files/upload",
        Errand::Hand {
            kind: "text/plain".to_owned(),
            body: b"G28\n".to_vec(),
        },
    )
    .await;

    assert_eq!(told.fetched.unwrap(), b"{}");
    assert!(told.asked.starts_with("POST /server/files/upload HTTP/1.0"));
    assert!(
        told.asked
            .ends_with("Content-Length: 4\r\nConnection: close\r\n\r\nG28\n")
    );
}

#[tokio::test]
async fn a_file_cut_short_is_no_file() {
    let problem = problem_after(b"HTTP/1.1 200 OK\r\nContent-Length: 7\r\n\r\npic").await;

    assert!(matches!(problem, LinkError::ServerLeft));
}

#[tokio::test]
async fn what_is_answered_instead_of_a_file_is_named() {
    let missing = problem_after(b"HTTP/1.1 404 Not Found\r\n\r\n").await;
    let locked = problem_after(b"HTTP/1.1 401 Unauthorized\r\n\r\n").await;
    let full = problem_after(b"HTTP/1.1 503 Service Unavailable\r\n\r\n").await;
    let something_else = problem_after(b"SSH-2.0-OpenSSH_10.0\r\n").await;

    assert!(matches!(missing, LinkError::NothingThere { path, .. } if path == PATH_WITHOUT_QUERY));
    assert!(matches!(locked, LinkError::Unauthorised(_)));
    assert!(matches!(full, LinkError::TurnedDown { status: 503, .. }));
    assert!(matches!(something_else, LinkError::NotAPrintersServer(_)));
}

#[tokio::test]
async fn a_path_that_would_break_the_request_is_never_sent() {
    for path in ["no/slash", "/a b", "/a\r\nX-Api-Key: b", "/ł"] {
        let wanted = Wanted {
            address: "127.0.0.1:1".parse().unwrap(),
            vouching: Vouching::default(),
            path: path.to_owned(),
            largest: 10,
            limit: LIMIT,
            pass: None,
            errand: Errand::Whole,
        };

        let problem = Fetch::start(wanted).unwrap().finish().await.unwrap_err();

        assert!(matches!(problem, LinkError::NothingThere { .. }));
    }
}

#[tokio::test]
async fn a_server_that_never_answers_is_given_up_on_and_so_is_a_file_nobody_wants() {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let wanted = |limit| Wanted {
        address: format!("127.0.0.1:{port}").parse().unwrap(),
        vouching: Vouching::default(),
        path: PATH.to_owned(),
        largest: 10,
        limit,
        pass: None,
        errand: Errand::Whole,
    };

    let late = Fetch::start(wanted(Duration::from_millis(50)))
        .unwrap()
        .finish()
        .await;
    let (_, _) = listener.accept().await.unwrap();

    assert!(matches!(late, Err(LinkError::TimedOut(_))));

    let unwanted = Fetch::start(wanted(Duration::from_hours(1))).unwrap();
    let (mut asking, _) = listener.accept().await.unwrap();

    drop(unwanted);

    let mut heard = Vec::new();

    let hung_up = timeout(LIMIT, asking.read_to_end(&mut heard)).await;

    assert!(hung_up.is_ok());
}

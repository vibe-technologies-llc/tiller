use std::{
    fs,
    sync::atomic::{AtomicU32, Ordering as Order},
};

use tokio::{net::TcpListener, task::JoinHandle};

use super::*;

const A_MEGABYTE: usize = 1024 * 1024;

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static LAST: AtomicU32 = AtomicU32::new(0);

        let path = std::env::temp_dir().join(format!(
            "tiller-carry-{}-{}",
            std::process::id(),
            LAST.fetch_add(1, Order::Relaxed)
        ));

        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn names(&self) -> Vec<String> {
        fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _it_lies_among_what_is_temporary = fs::remove_dir_all(&self.0);
    }
}

struct Server {
    listener: TcpListener,
    address: Address,
}

impl Server {
    async fn new() -> Self {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();

        Self {
            listener,
            address: format!("http://127.0.0.1:{port}").parse().unwrap(),
        }
    }

    fn haul(&self, path: &str, load: Load) -> Haul {
        Haul {
            address: self.address.clone(),
            vouching: Vouching::default(),
            path: path.to_owned(),
            pass: None,
            load,
            silence: Duration::from_secs(5),
            answers_within: Duration::from_secs(5),
        }
    }

    fn answers(self, takes: Takes, answer: Vec<u8>) -> JoinHandle<Vec<u8>> {
        tokio::spawn(async move {
            let (mut stream, _) = self.listener.accept().await.unwrap();
            let mut asked = Vec::new();

            while !asked.ends_with(b"\r\n\r\n") {
                asked.push(stream.read_u8().await.unwrap());
            }

            let said = String::from_utf8_lossy(&asked).into_owned();
            let follows = said
                .lines()
                .find_map(|line| line.strip_prefix("Content-Length: "))
                .map_or(0, |length| length.parse().unwrap());
            let mut body = vec![
                0;
                match takes {
                    Takes::Everything => follows,
                    Takes::OnlyTheBeginning => 500,
                }
            ];

            stream.read_exact(&mut body).await.unwrap();
            asked.extend(body);
            stream.write_all(&answer).await.unwrap();

            if takes == Takes::OnlyTheBeginning {
                tokio::time::sleep(Duration::from_millis(200)).await;
            }

            asked
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Takes {
    Everything,
    OnlyTheBeginning,
}

fn answer(status: &str, body: &str) -> Vec<u8> {
    format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .into_bytes()
}

fn upload(file: PathBuf, name: &str) -> Load {
    Load::Upload {
        file,
        name: name.to_owned(),
        fields: vec![("root", "gcodes".to_owned()), ("path", "parts".to_owned())],
    }
}

#[tokio::test]
async fn a_file_is_sent_from_the_disk_and_its_progress_is_told() {
    let folder = Folder::new();
    let file = folder.0.join("part.gcode");
    let content = "G1 X1\n".repeat(A_MEGABYTE / 2);

    fs::write(&file, &content).unwrap();

    let server = Server::new().await;
    let haul = server.haul("/server/files/upload", upload(file, "50% \"ł\".gcode"));
    let taken = server.answers(Takes::Everything, answer("201 Created", "{}"));
    let carry = Carry::start(haul).unwrap();

    carry.finish().await.unwrap();

    let asked = String::from_utf8(taken.await.unwrap()).unwrap();
    let place_of = |text: &str| asked.find(text).unwrap_or_else(|| panic!("no {text}"));

    assert_eq!(carry.moved(), content.len() as u64);
    assert!(asked.starts_with("POST /server/files/upload HTTP/1.0\r\n"));
    assert!(place_of("name=\"root\"") < place_of("name=\"path\""));
    assert!(place_of("name=\"path\"") < place_of("filename=\"50% %22ł%22.gcode\""));
    assert!(asked.contains(&content));
    assert!(asked.ends_with("--\r\n"));
}

#[tokio::test]
async fn a_refusal_in_the_middle_of_an_upload_is_told_in_the_servers_words() {
    let folder = Folder::new();
    let file = folder.0.join("part.gcode");

    fs::write(&file, vec![b'\n'; 40 * A_MEGABYTE]).unwrap();

    let server = Server::new().await;
    let haul = server.haul("/server/files/upload", upload(file, "part.gcode"));
    let refusal = r#"{"error": {"code": 403, "message": "File is loaded, upload not permitted"}}"#;

    let taken = server.answers(Takes::OnlyTheBeginning, answer("403 Forbidden", refusal));
    let problem = Carry::start(haul).unwrap().finish().await.unwrap_err();

    assert_eq!(problem.to_string(), "File is loaded, upload not permitted");

    taken.await.unwrap();
}

#[tokio::test]
async fn a_text_is_sent_from_memory_and_whatever_the_server_answers_is_handed_on() {
    let written = "G1 X1\n".repeat(A_MEGABYTE / 2);
    let refusal = r#"{"error": {"code": 403, "message": "File is loaded, upload not permitted"}}"#;

    for (status, code, body) in [
        ("201 Created", 201, r#"{"item": {"size": 3145728}}"#),
        ("403 Forbidden", 403, refusal),
    ] {
        let server = Server::new().await;
        let haul = server.haul(
            "/server/files/upload",
            Load::Post {
                text: Text::from(written.as_bytes()),
                name: "part.gcode".to_owned(),
                fields: vec![("root", "gcodes".to_owned())],
            },
        );
        let taken = server.answers(Takes::Everything, answer(status, body));
        let carry = Carry::start(haul).unwrap();
        let answered = carry.answer().await.unwrap();

        let asked = String::from_utf8(taken.await.unwrap()).unwrap();

        assert_eq!(answered.status, code);
        assert_eq!(answered.body, body.as_bytes());
        assert_eq!(carry.moved(), written.len() as u64);
        assert!(asked.contains(&written));
        assert!(asked.contains("filename=\"part.gcode\""));
        assert!(asked.ends_with("--\r\n"));
    }
}

#[tokio::test]
async fn an_upload_nobody_wants_any_more_is_cut_off() {
    let folder = Folder::new();
    let file = folder.0.join("part.gcode");

    fs::write(&file, vec![b'\n'; 40 * A_MEGABYTE]).unwrap();

    let server = Server::new().await;
    let carry = Carry::start(server.haul("/upload", upload(file, "part.gcode"))).unwrap();
    let (mut stream, _) = server.listener.accept().await.unwrap();
    let mut read = 0;
    let mut piece = vec![0; A_MEGABYTE];

    while read < A_MEGABYTE {
        read += stream.read(&mut piece).await.unwrap();
    }

    drop(carry);

    loop {
        match stream.read(&mut piece).await {
            Ok(0) | Err(_) => break,
            Ok(more) => read += more,
        }
    }

    assert!(read < 40 * A_MEGABYTE);
}

#[tokio::test]
async fn a_download_is_in_its_place_only_once_it_is_whole() {
    let folder = Folder::new();
    let place = folder.0.join("printer.cfg");

    fs::write(&place, "the one before").unwrap();

    let cut_short = Server::new().await;
    let haul = cut_short.haul(
        "/server/files/config/printer.cfg",
        Load::Download {
            into: place.clone(),
        },
    );
    let taken = cut_short.answers(
        Takes::Everything,
        b"HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\n[mcu]".to_vec(),
    );
    let problem = Carry::start(haul).unwrap().finish().await.unwrap_err();

    taken.await.unwrap();

    assert!(matches!(problem, LinkError::ServerLeft));
    assert_eq!(fs::read_to_string(&place).unwrap(), "the one before");
    assert_eq!(folder.names(), ["printer.cfg"]);

    let whole = Server::new().await;
    let haul = whole.haul(
        "/server/files/config/printer.cfg",
        Load::Download {
            into: place.clone(),
        },
    );
    let taken = whole.answers(Takes::Everything, answer("200 OK", "[mcu]"));

    Carry::start(haul).unwrap().finish().await.unwrap();
    taken.await.unwrap();

    assert_eq!(fs::read_to_string(&place).unwrap(), "[mcu]");
    assert_eq!(folder.names(), ["printer.cfg"]);
}

#[tokio::test]
async fn what_is_not_there_is_said_without_the_token_of_its_path() {
    let folder = Folder::new();
    let missing = Server::new().await;

    let haul = missing.haul(
        "/server/files/upload?token=SECRET",
        upload(folder.0.join("gone.gcode"), "gone.gcode"),
    );
    let no_file = Carry::start(haul).unwrap().finish().await.unwrap_err();

    assert!(matches!(no_file, LinkError::FileNotRead { .. }));

    let server = Server::new().await;
    let haul = server.haul(
        "/server/files/config/a.cfg?token=SECRET",
        Load::Download {
            into: folder.0.join("a.cfg"),
        },
    );
    let taken = server.answers(Takes::Everything, answer("404 Not Found", "none"));
    let problem = Carry::start(haul).unwrap().finish().await.unwrap_err();

    taken.await.unwrap();

    assert!(matches!(problem, LinkError::NothingThere { .. }));
    assert!(!format!("{no_file} {problem} {problem:?}").contains("SECRET"));
    assert_eq!(folder.names(), Vec::<String>::new());
}

#[tokio::test]
async fn a_file_that_is_read_comes_in_pieces_in_order_and_waits_for_whoever_takes_them() {
    let folder = Folder::new();
    let server = Server::new().await;
    let gcode = "G1 X10 Y20 E0.5\n".repeat(200_000);
    let (hands, pieces) = Pieces::handed_over();

    let haul = server.haul("/server/files/gcodes/a.gcode", Load::Read { into: hands });
    let taken = server.answers(Takes::Everything, answer("200 OK", &gcode));
    let carry = Carry::start(haul).unwrap();

    let mut read = Vec::new();

    while let Ok(piece) = pieces.recv().await {
        read.extend(piece);
    }

    carry.finish().await.unwrap();
    taken.await.unwrap();

    assert!(read == gcode.as_bytes());
    assert_eq!(carry.moved(), gcode.len() as u64);
    assert_eq!(carry.whole(), Some(gcode.len() as u64));
    assert_eq!(folder.names(), Vec::<String>::new());
}

#[tokio::test]
async fn a_file_that_breaks_off_while_it_is_read_is_no_whole_one() {
    let server = Server::new().await;
    let (hands, pieces) = Pieces::handed_over();

    let haul = server.haul("/server/files/gcodes/a.gcode", Load::Read { into: hands });
    let taken = server.answers(
        Takes::Everything,
        b"HTTP/1.1 200 OK\r\nContent-Length: 90\r\n\r\nG28".to_vec(),
    );
    let carry = Carry::start(haul).unwrap();

    assert_eq!(pieces.recv().await.unwrap(), b"G28");
    assert!(matches!(carry.finish().await, Err(LinkError::ServerLeft)));

    taken.await.unwrap();

    assert!(pieces.recv().await.is_err());
}

#[tokio::test]
async fn a_chunked_download_lands_whole_without_a_length() {
    let server = Server::new().await;
    let folder = Folder::new();
    let into = folder.0.join("packed.zip");
    let reply = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
        5\r\nhello\r\n\
        7\r\n, world\r\n\
        0\r\n\r\n"
        .to_vec();

    let haul = server.haul(
        "/tiller/files/packed/secret",
        Load::Download { into: into.clone() },
    );
    let taken = server.answers(Takes::Everything, reply);
    let carry = Carry::start(haul).unwrap();

    carry.finish().await.unwrap();
    taken.await.unwrap();

    assert_eq!(fs::read(&into).unwrap(), b"hello, world");
    assert_eq!(carry.moved(), 12);
    assert_eq!(carry.whole(), None);
}

#[tokio::test]
async fn a_chunked_download_that_breaks_off_leaves_nothing() {
    let server = Server::new().await;
    let folder = Folder::new();
    let into = folder.0.join("packed.zip");
    let reply = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
        5\r\nhello\r\n"
        .to_vec();

    let haul = server.haul(
        "/tiller/files/packed/secret",
        Load::Download { into: into.clone() },
    );
    let taken = server.answers(Takes::Everything, reply);
    let carry = Carry::start(haul).unwrap();

    assert!(matches!(carry.finish().await, Err(LinkError::ServerLeft)));

    taken.await.unwrap();

    assert_eq!(folder.names(), Vec::<String>::new());
}

#[tokio::test]
async fn a_missing_packed_address_never_shows_its_secret() {
    let server = Server::new().await;
    let folder = Folder::new();
    let into = folder.0.join("packed.zip");
    let secret = "very-secret-pack-token";

    let haul = server.haul(
        &format!("/tiller/files/packed/{secret}"),
        Load::Download { into },
    );
    let taken = server.answers(Takes::Everything, answer("404 Not Found", ""));
    let carry = Carry::start(haul).unwrap();

    let problem = carry.finish().await.unwrap_err();

    taken.await.unwrap();

    assert!(!problem.to_string().contains(secret));
    assert!(!format!("{problem:?}").contains(secret));
}

#[tokio::test]
async fn too_many_chunked_trailers_are_refused_and_leave_nothing() {
    let server = Server::new().await;
    let folder = Folder::new();
    let into = folder.0.join("trailers.zip");
    let mut reply = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n\
        5\r\nhello\r\n\
        0\r\n"
        .to_vec();

    for number in 0..=MOST_TRAILERS {
        reply.extend_from_slice(format!("X-Extra-{number}: value\r\n").as_bytes());
    }

    reply.extend_from_slice(b"\r\n");

    let haul = server.haul("/tiller/files/packed/secret", Load::Download { into });
    let taken = server.answers(Takes::Everything, reply);
    let carry = Carry::start(haul).unwrap();

    assert!(matches!(
        carry.finish().await,
        Err(LinkError::NotAPrintersServer(_))
    ));

    taken.await.unwrap();

    assert_eq!(folder.names(), Vec::<String>::new());
}

use std::{
    collections::BTreeSet,
    convert::Infallible,
    fs,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
};

use axum::{
    Router,
    body::{Body, Bytes, to_bytes},
    extract::ConnectInfo,
    http::{Request, StatusCode},
};
use futures_util::stream;
use tiller_config::Config;
use tiller_machine::Machine;
use tiller_server::{App, Host, Limits, Registry, router};
use tokio::runtime::{Builder, Runtime};
use tower_service::Service as _;

use crate::Scratch;

const LONGEST_ANSWER: usize = 64 * 1024 * 1024;
const FOLDERS_WRITTEN_TO: [&str; 3] = ["config", "gcodes", "timelapse"];
const BESIDE_THE_ROOTS: &str = "nobody-asks-for-this";

pub struct Tillerd {
    pub app: App,
    pub runtime: Runtime,
    router: Router,
    scratch: Scratch,
    there_from_the_start: BTreeSet<PathBuf>,
}

impl Tillerd {
    pub const NEVER_SERVED: &str = "what lies beside the roots is served to nobody";

    pub fn new(runtime: Runtime, mut config: Config) -> Self {
        let scratch = Scratch::new();
        let data = scratch.path().join("data");

        for folder in FOLDERS_WRITTEN_TO.iter().chain(&["logs"]) {
            fs::create_dir_all(data.join(folder)).unwrap();
        }

        for beside in [scratch.path(), &data] {
            fs::write(beside.join(BESIDE_THE_ROOTS), Self::NEVER_SERVED).unwrap();
        }

        config.files.data = Some(data);
        config.files.klipper = Some(scratch.path().join("klipper"));
        config.klippy.socket = Some(scratch.path().join("klippy.sock"));

        let app = {
            let _entered = runtime.enter();
            let host = Host::new(Machine::absent()).without_the_usual_programs();

            App::assemble_on(host, config, Registry::default(), Limits::default()).unwrap()
        };

        let mut tillerd = Self {
            router: router(app.clone()),
            app,
            runtime,
            scratch,
            there_from_the_start: BTreeSet::new(),
        };

        tillerd.there_from_the_start = tillerd.what_lies_outside_of_the_folders_written_to();
        tillerd
    }

    pub fn runtime() -> Runtime {
        Builder::new_current_thread()
            .enable_all()
            .max_blocking_threads(2)
            .build()
            .unwrap()
    }

    pub fn at_home() -> Self {
        Self::new(Self::runtime(), Config::default())
    }

    pub fn answer(&self, mut request: Request<Body>) -> (StatusCode, Bytes) {
        let nearby = SocketAddr::from((Ipv4Addr::LOCALHOST, 50_000));

        request.extensions_mut().insert(ConnectInfo(nearby));

        self.runtime.block_on(async {
            let answer = self.router.clone().call(request).await.unwrap();
            let status = answer.status();

            let body = to_bytes(answer.into_body(), LONGEST_ANSWER)
                .await
                .unwrap_or_default();

            (status, body)
        })
    }

    pub fn body_in_pieces<'a>(pieces: impl IntoIterator<Item = &'a [u8]>) -> Body {
        let pieces = pieces
            .into_iter()
            .map(|piece| Ok::<_, Infallible>(Bytes::copy_from_slice(piece)))
            .collect::<Vec<_>>();

        Body::from_stream(stream::iter(pieces))
    }

    pub fn stored(&self, root: &str, path: &str) -> Vec<u8> {
        fs::read(self.data().join(root).join(path)).unwrap()
    }

    pub fn assert_nothing_was_written_outside(&self) {
        assert_eq!(
            self.what_lies_outside_of_the_folders_written_to(),
            self.there_from_the_start
        );
    }

    pub fn empty_the_folders_written_to(&self) {
        for folder in FOLDERS_WRITTEN_TO.map(|folder| self.data().join(folder)) {
            for inside in fs::read_dir(folder).unwrap() {
                let inside = inside.unwrap();

                if inside.file_type().unwrap().is_dir() {
                    fs::remove_dir_all(inside.path()).unwrap();
                } else {
                    fs::remove_file(inside.path()).unwrap();
                }
            }
        }
    }

    fn data(&self) -> PathBuf {
        self.scratch.path().join("data")
    }

    fn what_lies_outside_of_the_folders_written_to(&self) -> BTreeSet<PathBuf> {
        let folders = [
            self.scratch.path().to_owned(),
            self.data(),
            self.data().join("logs"),
        ];

        folders
            .iter()
            .flat_map(|folder| fs::read_dir(folder).unwrap())
            .map(|inside| inside.unwrap().path())
            .collect()
    }
}

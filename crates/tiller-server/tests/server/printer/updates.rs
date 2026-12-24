use std::{
    fs, io,
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::Duration,
};

use rcgen::generate_simple_self_signed;
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::{Config, RepositorySection};
use tiller_machine::{ServiceAction::Restart, Tools};
use tiller_protocol::KlippyState;
use tiller_server::{App, Host, Limits, Registry, ServerError, UpdateLimits, WayOut};
use tiller_sim::{Arrival, Installation, Simulator};
use tiller_store::{Bounds, Store, StoreError};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpListener,
    time::sleep,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        RootCertStore, ServerConfig,
        crypto::{CryptoProvider, ring},
        pki_types::PrivateKeyDer,
    },
};

use crate::printer::{
    bench::{Client, PATIENCE},
    host::{Computer, DONE, Hang},
    prints_not_told_of::{AnotherPrinter, prints_past_tillerd},
    tillerd::{BETWEEN_LOOKS, Tillerd, until},
};

const STATUS: &str = "machine.update.status";
const REFRESH: &str = "machine.update.refresh";
const KLIPPER: &str = "machine.update.klipper";
const RECOVER: &str = "machine.update.recover";
const ROLL_BACK: &str = "machine.update.rollback";
const RESPONSE: &str = "notify_update_response";
const GIT: &str = "/usr/bin/git";
const REQUIREMENTS: &str = "scripts/klippy-requirements.txt";
const NONE: [String; 0] = [];
const FORGE: &str = "forge.example";
const LONG_PRINT: &str = "G28\nG1 X200 F300\nG1 X0\nG1 X200\nG1 X0\n";

struct Place {
    folder: TempDir,
    computer: Computer,
    simulator: Arc<Simulator>,
    klipper_back_within: Duration,
}

impl Place {
    fn build() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (computer, _host) = Computer::build(false);
        let gcodes = folder.path().join("data/gcodes");

        fs::create_dir_all(&gcodes).unwrap();
        fs::create_dir(folder.path().join("home")).unwrap();
        fs::write(gcodes.join("long.gcode"), LONG_PRINT).unwrap();

        let simulator =
            Simulator::start(folder.path().join("klippy.sock"), gcodes, Arrival::Ready).unwrap();

        simulator.vanish().unwrap();
        simulator
            .install(Installation {
                klipper_path: folder.path().join("klipper"),
                log_file: folder.path().join("klippy.log"),
            })
            .unwrap();
        simulator.come_back(Arrival::Ready).unwrap();

        let place = Self {
            folder,
            computer,
            simulator: Arc::new(simulator),
            klipper_back_within: PATIENCE,
        };

        place.klipper_comes_back_after_a_restart();
        place.pip("echo \"$(cat \"$9\")\" >> ../installed");

        fs::create_dir_all(place.theirs().join("klippy")).unwrap();
        fs::create_dir_all(place.theirs().join("scripts")).unwrap();
        fs::write(place.theirs().join(REQUIREMENTS), "cffi==1").unwrap();
        place.git(
            &place.theirs(),
            &["init", "--quiet", "--initial-branch=master"],
        );
        place.release("one", "Begin");
        place.git(&place.theirs(), &["tag", "v0.12.0"]);
        place.git(
            place.folder.path(),
            &["clone", "--quiet", "theirs", "klipper"],
        );

        place
    }

    fn theirs(&self) -> PathBuf {
        self.folder.path().join("theirs")
    }

    fn klipper(&self) -> PathBuf {
        self.folder.path().join("klipper")
    }

    fn git(&self, folder: &Path, arguments: &[&str]) -> String {
        let done = Command::new(GIT)
            .args(["-c", "user.name=Somebody", "-c", "user.email=a@example.org"])
            .args(arguments)
            .current_dir(folder)
            .env_clear()
            .env("HOME", self.folder.path().join("home"))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();

        assert!(done.status.success(), "{arguments:?} {done:?}");

        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, folder: &Path, program: &str, subject: &str) -> String {
        fs::write(folder.join("klippy/klippy.py"), program).unwrap();
        self.git(folder, &["add", "--all"]);
        self.git(folder, &["commit", "--quiet", "--message", subject]);
        self.git(folder, &["rev-parse", "HEAD"])
    }

    fn release(&self, program: &str, subject: &str) -> String {
        self.commit(&self.theirs(), program, subject)
    }

    fn release_with_packages(&self) -> String {
        fs::write(self.theirs().join(REQUIREMENTS), "cffi==2").unwrap();
        self.release("two", "Second")
    }

    fn pip(&self, script: &str) {
        let environment = self.folder.path().join("env");
        let python = environment.join("bin/python");
        let being_written = environment.join("bin/new");

        fs::create_dir_all(environment.join("bin")).unwrap();
        fs::write(environment.join("pyvenv.cfg"), "").unwrap();
        fs::write(&being_written, format!("#!/bin/sh\n{script}\n")).unwrap();
        fs::set_permissions(&being_written, fs::Permissions::from_mode(0o755)).unwrap();
        fs::rename(being_written, python).unwrap();
    }

    fn installed(&self) -> Vec<String> {
        fs::read_to_string(self.folder.path().join("installed"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    fn klipper_comes_back_after_a_restart(&self) {
        let simulator = Arc::clone(&self.simulator);

        self.computer.services.lock().at_klippers_restart = Some(Box::new(move || {
            simulator.vanish().unwrap();
            simulator.come_back(Arrival::Ready).unwrap();
        }));
    }

    fn klipper_starts_only(&self, program: &'static str) {
        let simulator = Arc::clone(&self.simulator);
        let path = self.klipper().join("klippy/klippy.py");

        self.computer.services.lock().at_klippers_restart = Some(Box::new(move || {
            simulator.vanish().unwrap();

            if fs::read_to_string(&path).unwrap() == program {
                simulator.come_back(Arrival::Ready).unwrap();
            }
        }));
    }

    fn program(&self) -> String {
        self.program_unless_git_is_replacing_it().unwrap()
    }

    fn program_unless_git_is_replacing_it(&self) -> io::Result<String> {
        fs::read_to_string(self.klipper().join("klippy/klippy.py"))
    }

    fn head(&self) -> String {
        self.git(&self.klipper(), &["rev-parse", "HEAD"])
    }

    fn host(&self) -> Host {
        self.computer
            .host()
            .with_tools(Tools::none().with_git(GIT, self.folder.path().join("home")))
    }

    fn assemble(&self, host: Host, configure: &dyn Fn(&mut Config)) -> Result<App, ServerError> {
        let mut config = Config::default();

        config.files.data = Some(self.folder.path().join("data"));
        config.klippy.socket = Some(self.folder.path().join("klippy.sock"));
        config.repository.insert(
            "klipper".to_owned(),
            RepositorySection {
                virtualenv: Some(self.folder.path().join("env")),
                ..RepositorySection::default()
            },
        );
        configure(&mut config);

        let limits = Limits {
            save_again_after: Duration::from_millis(10),
            farewell: Duration::from_millis(50),
            klipper_says_whether_it_prints: Duration::from_millis(500),
            updates: UpdateLimits {
                klipper_back_within: self.klipper_back_within,
                undone_again_after: Duration::from_millis(20),
                ..UpdateLimits::default()
            },
            ..Limits::default()
        };

        App::assemble_on(host, config, Registry::default(), limits)
    }

    async fn start(&self) -> (Tillerd, Client) {
        self.start_with(|| self.host(), &|_| {}).await
    }

    async fn start_with(
        &self,
        host: impl Fn() -> Host,
        configure: &dyn Fn(&mut Config),
    ) -> (Tillerd, Client) {
        let tillerd = Tillerd::start(|| self.assemble(host(), configure)).await;

        until("klipper", async || {
            tillerd
                .app
                .firmware()
                .read(|snapshot| snapshot.state == KlippyState::Ready)
                && tillerd.app.print().current().is_none()
        })
        .await;

        let client = tillerd.client().await;

        (tillerd, client)
    }

    fn unfinished(&self) -> Vec<String> {
        loop {
            match Store::open(&self.folder.path().join("data"), Bounds::default()) {
                Ok(store) => return store.unfinished_updates().unwrap().into_keys().collect(),
                Err(StoreError::Open { .. }) => std::thread::sleep(BETWEEN_LOOKS),
                Err(error) => panic!("{error}"),
            }
        }
    }
}

#[expect(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

async fn klipper_in(client: &mut Client) -> Value {
    client.ask(STATUS, json!({})).await.unwrap()["version_info"]["klipper"].take()
}

async fn warnings_of_the_server(client: &mut Client) -> String {
    client.ask("server.info", json!({})).await.unwrap()["warnings"].to_string()
}

async fn is_looked_at(client: &mut Client) {
    while klipper_in(client).await["repo_detected"] != true {
        sleep(BETWEEN_LOOKS).await;
    }
}

async fn refresh(client: &mut Client) -> Value {
    client.ask(REFRESH, json!({})).await.unwrap()
}

async fn responses(client: &mut Client) -> Vec<Value> {
    let mut heard = Vec::new();

    loop {
        let response = client.hears(RESPONSE).await[0].take();
        let is_the_last = response["complete"] == true;

        heard.push(response);

        if is_the_last {
            return heard;
        }
    }
}

fn words(responses: &[Value]) -> String {
    responses
        .iter()
        .map(|response| response["message"].as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

#[tokio::test]
async fn klipper_goes_forward_with_its_packages_and_back_again() {
    let place = Place::build();
    let before = place.head();
    let newest = place.release_with_packages();
    let (_tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;

    let unasked = klipper_in(&mut client).await;
    let shown = refresh(&mut client).await["version_info"]["klipper"].take();

    assert_eq!(unasked["commits_behind_count"], 0);
    assert_eq!(shown["version"], "v0.12.0-0");
    assert_eq!(shown["remote_version"], "v0.12.0-1");
    assert_eq!(shown["commits_behind"][0]["subject"], "Second");
    assert_eq!(shown["configured_type"], "git_repo");
    assert_eq!(shown["is_valid"], true);
    assert_eq!(place.program(), "one");

    assert_eq!(client.ask(KLIPPER, json!({})).await, Ok(json!(DONE)));

    let told = responses(&mut client).await;
    let shown = klipper_in(&mut client).await;

    assert_eq!(told[0]["application"], "klipper");
    assert!(words(&told).contains("from v0.12.0-0 to v0.12.0-1"));
    assert!(words(&told).ends_with("Finished"));
    assert_eq!(place.head(), newest);
    assert_eq!(place.installed(), ["cffi==2"]);
    assert_eq!(place.computer.done(), ["restart klipper"]);
    assert_eq!(shown["version"], "v0.12.0-1");
    assert_eq!(shown["rollback_version"], "v0.12.0-0");
    assert_eq!(shown["commits_behind_count"], 0);

    let rolled = json!({"name": "klipper"});

    assert_eq!(client.ask(ROLL_BACK, rolled.clone()).await, Ok(json!(DONE)));

    let shown = klipper_in(&mut client).await;
    let again = client.ask(ROLL_BACK, rolled).await.unwrap_err();

    assert_eq!(place.head(), before);
    assert_eq!(place.installed(), ["cffi==2", "cffi==1"]);
    assert_eq!(shown["rollback_version"], "?");
    assert_eq!(shown["commits_behind_count"], 1);
    assert_eq!(again.1, "There is nothing klipper could be rolled back to");
}

#[tokio::test]
async fn an_update_goes_to_what_was_listed_and_not_further() {
    let place = Place::build();
    let listed = place.release("two", "Second");
    let (_tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;
    place.release("three", "Third");

    client.ask(KLIPPER, json!({})).await.unwrap();

    assert_eq!(place.head(), listed);
    assert_eq!(place.installed(), NONE);
}

#[tokio::test]
async fn changed_and_diverged_repositories_are_told_and_not_touched() {
    let place = Place::build();

    place.release("two", "Second");
    fs::write(place.klipper().join("klippy/klippy.py"), "mine").unwrap();

    let (_tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;

    let dirty = refresh(&mut client).await["version_info"]["klipper"].take();
    let refused = client.ask(KLIPPER, json!({})).await.unwrap_err();

    assert_eq!(dirty["is_dirty"], true);
    assert!(refused.1.contains("klippy/klippy.py"), "{refused:?}");

    let own = place.commit(&place.klipper(), "mine", "My own");
    let diverged = refresh(&mut client).await["version_info"]["klipper"].take();
    let refused = client.ask(KLIPPER, json!({})).await.unwrap_err();

    assert_eq!(diverged["is_valid"], false);
    assert!(
        refused.1.contains("1 commits that its remote"),
        "{refused:?}"
    );
    assert_eq!(place.head(), own);
    assert_eq!(place.program(), "mine");
    assert_eq!(place.computer.done(), NONE);

    let asked = client
        .ask("tiller.updates.recovery", json!({"name": "klipper"}))
        .await
        .unwrap();
    let thrown_away = asked["thrown_away"]["commits"][0].as_str().unwrap();

    assert!(thrown_away.ends_with(" My own"));

    client
        .ask(RECOVER, json!({"name": "klipper"}))
        .await
        .unwrap();

    let told = words(&responses_of("recover_klipper", &mut client).await);

    assert!(told.contains("Commit thrown away: "));
    assert_eq!(place.program(), "two");
    assert_eq!(place.computer.done(), ["restart klipper"]);
}

async fn responses_of(application: &str, client: &mut Client) -> Vec<Value> {
    loop {
        let heard = responses(client).await;

        if heard[0]["application"] == application {
            return heard;
        }
    }
}

#[tokio::test]
async fn packages_that_cannot_be_installed_take_the_update_back() {
    let place = Place::build();
    let before = place.head();

    place.release_with_packages();
    place.pip(
        "cat \"$9\" >> ../installed; echo >> ../installed; grep -q ==1 \"$9\" || \
         { echo 'ERROR: no wheel' >&2; exit 1; }",
    );

    let (tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;

    let failed = client.ask(KLIPPER, json!({})).await.unwrap_err();
    let shown = klipper_in(&mut client).await;

    assert!(
        failed.1.starts_with("klipper is as it was before"),
        "{failed:?}"
    );
    assert!(failed.1.contains("ERROR: no wheel"));
    assert_eq!(place.head(), before);
    assert_eq!(place.program(), "one");
    assert_eq!(place.installed(), ["cffi==2", "cffi==1"]);
    assert_eq!(shown["commits_behind_count"], 1);
    assert_eq!(shown["rollback_version"], "?");
    assert_eq!(place.computer.done(), NONE);

    drop(client);
    drop(tillerd);

    assert_eq!(place.unfinished(), NONE);
}

#[tokio::test]
async fn a_klipper_that_does_not_come_back_is_brought_back_to_what_ran() {
    let place = Place {
        klipper_back_within: Duration::from_secs(1),
        ..Place::build()
    };
    let before = place.head();

    place.release("two", "Second");
    place.klipper_starts_only("one");

    let (tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;

    let failed = client.ask(KLIPPER, json!({})).await.unwrap_err();

    assert!(failed.1.contains("did not come back"), "{failed:?}");
    assert_eq!(place.head(), before);
    assert_eq!(
        place.computer.done(),
        ["restart klipper", "restart klipper"]
    );

    until("klipper", async || {
        tillerd
            .app
            .firmware()
            .read(|snapshot| snapshot.state == KlippyState::Ready)
    })
    .await;
}

#[tokio::test]
async fn a_tillerd_killed_at_any_step_of_an_update_undoes_it_once_it_is_back() {
    for step in [
        None,
        Some(Hang::Before(Restart)),
        Some(Hang::After(Restart)),
    ] {
        let place = Place::build();
        let before = place.head();
        let newest = place.release_with_packages();

        if step.is_none() {
            place.pip("echo \"$(cat \"$9\")\" >> ../installed; exec sleep 600");
        }

        place.computer.services.lock().hangs = step;

        let (tillerd, mut client) = place.start().await;

        is_looked_at(&mut client).await;
        refresh(&mut client).await;
        client.call(KLIPPER, json!({})).await;

        until("the update hang", async || match step {
            None => !place.installed().is_empty(),
            Some(_) => place.computer.services.lock().is_hanging,
        })
        .await;
        drop(client);
        drop(tillerd);

        assert_eq!(place.head(), newest);
        assert_eq!(place.unfinished(), ["klipper"]);

        place.computer.services.lock().hangs = None;
        place.pip("echo \"$(cat \"$9\")\" >> ../installed");

        let (tillerd, mut client) = place.start().await;

        until("the update undone", async || place.head() == before).await;
        until("klipper restarted", async || {
            place
                .computer
                .done()
                .last()
                .is_some_and(|done| done == "restart klipper")
        })
        .await;

        while klipper_in(&mut client).await["version"] != "v0.12.0-0"
            || client.ask(STATUS, json!({})).await.unwrap()["busy"] == true
        {
            sleep(BETWEEN_LOOKS).await;
        }

        let kept = client
            .ask("server.gcode_store", json!({"count": 50}))
            .await
            .unwrap()
            .to_string();

        assert!(
            kept.contains("in the middle of an update of klipper"),
            "{kept}"
        );
        assert_eq!(place.installed(), ["cffi==2", "cffi==1"]);

        drop(client);
        drop(tillerd);

        assert_eq!(place.unfinished(), NONE);
    }
}

#[tokio::test]
async fn an_update_cut_short_waits_for_the_end_of_a_print_and_is_told_meanwhile() {
    let place = Place::build();

    place.release("two", "Second");
    place.computer.services.lock().hangs = Some(Hang::Before(Restart));

    let (tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;
    client.call(KLIPPER, json!({})).await;
    until("the update hang", async || {
        place.computer.services.lock().is_hanging
    })
    .await;
    drop(client);
    drop(tillerd);
    place.computer.services.lock().hangs = None;

    prints_past_tillerd(place.simulator.path(), "long.gcode").await;

    let tillerd = Tillerd::start(|| place.assemble(place.host(), &|_| {})).await;
    let mut client = tillerd.client().await;

    let told = klipper_in(&mut client).await["warnings"].to_string();

    let to_every_app = warnings_of_the_server(&mut client).await;

    assert!(told.contains("once nothing prints"), "{told}");
    assert!(
        to_every_app.contains("klipper: An update was cut short"),
        "{to_every_app}"
    );

    until("the print", async || {
        tillerd
            .app
            .firmware()
            .read(|snapshot| snapshot.state == KlippyState::Ready)
    })
    .await;

    let refused = client.ask(REFRESH, json!({})).await.unwrap_err();

    assert_eq!(
        refused,
        (
            503,
            "Refused during a print: long.gcode is printing".to_owned()
        )
    );
    assert_eq!(place.program(), "two");

    client.call("printer.print.cancel", json!({})).await;
    until("the end of the print", async || {
        place.simulator.advance(Duration::from_secs(5)).unwrap();
        tillerd.app.print().current().is_none()
    })
    .await;
    until("the update undone", async || {
        place
            .program_unless_git_is_replacing_it()
            .is_ok_and(|program| program == "one")
    })
    .await;
    until("the end of the warning", async || {
        let mut client = tillerd.client().await;

        !warnings_of_the_server(&mut client)
            .await
            .contains("An update was cut short")
    })
    .await;
}

#[tokio::test]
async fn nothing_is_updated_during_a_print_of_ours_or_of_another_printer() {
    let place = Place::build();
    let before = place.head();

    place.release("two", "Second");

    let (_tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;

    let other = AnotherPrinter::beside(&place.computer, Arrival::Ready);

    other.prints().await;

    let beside = client.ask(KLIPPER, json!({})).await.unwrap_err();

    assert_eq!(beside.0, 503);
    assert!(beside.1.contains("print of klipper-2"), "{beside:?}");

    place.computer.forget("proc/4711");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();

    for (method, params) in [
        (KLIPPER, json!({})),
        (REFRESH, json!({})),
        ("machine.update.full", json!({})),
        (RECOVER, json!({"name": "klipper", "hard": true})),
        (ROLL_BACK, json!({"name": "klipper"})),
    ] {
        let refused = client.ask(method, params).await.unwrap_err();

        assert_eq!(refused.0, 503, "{method}");
        assert!(
            refused.1.starts_with("Refused during a print"),
            "{refused:?}"
        );
    }

    assert_eq!(place.head(), before);
    assert!(client.ask(STATUS, json!({})).await.is_ok());
}

#[tokio::test]
async fn neither_a_print_nor_another_update_begins_while_one_runs() {
    let place = Place::build();

    place.release("two", "Second");
    place.computer.services.lock().hangs = Some(Hang::Before(Restart));

    let (_tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;
    client.call(KLIPPER, json!({})).await;
    until("the update hang", async || {
        place.computer.services.lock().is_hanging
    })
    .await;

    for (method, params) in [
        (KLIPPER, json!({})),
        (REFRESH, json!({})),
        ("printer.print.start", json!({"filename": "long.gcode"})),
        ("server.restart", json!({})),
        ("machine.reboot", json!({})),
    ] {
        assert_eq!(
            client.ask(method, params).await,
            Err((
                503,
                "Update Refused: an update of klipper is under way".to_owned()
            )),
            "{method}"
        );
    }

    let status = client.ask(STATUS, json!({})).await.unwrap();
    let warnings = warnings_of_the_server(&mut client).await;

    assert_eq!(status["busy"], true);
    assert_eq!(status["version_info"]["klipper"]["warnings"], json!([]));
    assert!(!warnings.contains("cut short"), "{warnings}");
    assert!(
        client
            .ask("printer.emergency_stop", json!({}))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn packages_of_the_system_are_listed_and_with_tiller_itself_not_installed() {
    let place = Place::build();
    let apt_get = place.folder.path().join("apt-get");

    fs::write(&apt_get, "#!/bin/sh\necho 'Inst bash [5.2] (5.3 Debian)'\n").unwrap();
    fs::set_permissions(&apt_get, fs::Permissions::from_mode(0o755)).unwrap();

    let host = || {
        place.computer.host().with_tools(
            Tools::none()
                .with_git(GIT, place.folder.path().join("home"))
                .with_apt_get(&apt_get),
        )
    };
    let (_tillerd, mut client) = place.start_with(host, &|_| {}).await;

    let before = client.ask(STATUS, json!({})).await.unwrap();
    let after = refresh(&mut client).await;

    assert!(before["version_info"]["system"].is_null());
    assert_eq!(
        after["version_info"]["system"],
        json!({
            "name": "system",
            "configured_type": "system",
            "package_count": 1,
            "package_list": ["bash"]
        })
    );
    assert_eq!(after["version_info"]["tiller"]["remote_version"], "?");

    for (method, params, code) in [
        ("machine.update.system", json!({}), 403),
        ("machine.update.moonraker", json!({}), 501),
        ("machine.update.client", json!({"name": "tiller"}), 501),
        ("machine.update.client", json!({"name": "nobody"}), -32601),
        (REFRESH, json!({"name": "nobody"}), 400),
    ] {
        assert_eq!(
            client.ask(method, params).await.unwrap_err().0,
            code,
            "{method}"
        );
    }
}

#[tokio::test]
async fn the_newest_release_of_tiller_is_asked_for_only_where_the_owner_says() {
    let place = Place::build();
    let shown = generate_simple_self_signed([FORGE.to_owned()]).unwrap();
    let private = PrivateKeyDer::Pkcs8(shown.signing_key.serialize_der().into());
    let mut authorities = RootCertStore::empty();

    authorities.add(shown.cert.der().clone()).unwrap();

    let config = ServerConfig::builder_with_provider(provider())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![shown.cert.der().clone()], private)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let forge = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = forge.local_addr().unwrap();

    let asked = tokio::spawn(async move {
        let (stream, _) = forge.accept().await.unwrap();
        let mut stream = acceptor.accept(stream).await.unwrap();
        let mut request = vec![0; 4096];

        let read = stream.read(&mut request).await.unwrap();
        let body = r#"{"tag_name": "v9.9.9"}"#;

        stream
            .write_all(
                format!(
                    "HTTP/1.1 200 OK\r\ncontent-length: {}\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            )
            .await
            .unwrap();
        stream.shutdown().await.unwrap();

        String::from_utf8(request[..read].to_vec()).unwrap()
    });

    let authorities = Arc::new(authorities);
    let host = || {
        place.host().with_way_out(WayOut::Only {
            address,
            authorities: Arc::clone(&authorities),
        })
    };
    let (_tillerd, mut client) = place
        .start_with(host, &|config| {
            config.updates.tiller_release =
                Some(format!("https://{FORGE}/latest").try_into().unwrap());
        })
        .await;

    let tiller = refresh(&mut client).await["version_info"]["tiller"].take();
    let request = asked.await.unwrap().to_lowercase();

    assert_eq!(tiller["remote_version"], "v9.9.9");
    assert!(request.starts_with("get /latest http/1.1"));
    assert!(request.contains("user-agent: tillerd/"));
    assert!(!request.contains('@'));
}

#[tokio::test]
async fn everything_is_updated_with_klipper_last_and_what_cannot_be_is_left_out() {
    let place = Place::build();
    let screen = place.folder.path().join("screen");

    place.git(
        place.folder.path(),
        &["clone", "--quiet", "theirs", "screen"],
    );

    let changed = place.folder.path().join("changed");

    place.git(
        place.folder.path(),
        &["clone", "--quiet", "theirs", "changed"],
    );
    fs::write(changed.join("klippy/klippy.py"), "mine").unwrap();

    let newest = place.release("two", "Second");
    let configure = |config: &mut Config| {
        for (name, path) in [("screen", &screen), ("changed", &changed)] {
            config.repository.insert(
                name.to_owned(),
                RepositorySection {
                    path: Some(path.clone()),
                    services: Some(
                        (name == "screen")
                            .then(|| "crowsnest".to_owned().try_into().unwrap())
                            .into_iter()
                            .collect(),
                    ),
                    ..RepositorySection::default()
                },
            );
        }
    };
    let (_tillerd, mut client) = place.start_with(|| place.host(), &configure).await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;

    client.ask("machine.update.full", json!({})).await.unwrap();

    let told = responses(&mut client).await;

    assert_eq!(told[0]["application"], "full");
    assert!(words(&told).contains("changed is left out: "));
    assert_eq!(place.head(), newest);
    assert_eq!(place.git(&screen, &["rev-parse", "HEAD"]), newest);
    assert_eq!(
        fs::read_to_string(changed.join("klippy/klippy.py")).unwrap(),
        "mine"
    );
    assert_eq!(
        place.computer.done(),
        ["restart crowsnest", "restart klipper"]
    );
}

#[tokio::test]
async fn off_the_network_the_status_answers_from_what_is_known() {
    let place = Place::build();

    place.release("two", "Second");

    let (tillerd, mut client) = place.start().await;

    is_looked_at(&mut client).await;
    refresh(&mut client).await;
    fs::rename(place.theirs(), place.folder.path().join("gone")).unwrap();

    let failed = refresh(&mut client).await["version_info"]["klipper"].take();

    assert_eq!(failed["commits_behind_count"], 1);
    assert!(
        failed["warnings"]
            .to_string()
            .contains("Nothing new could be looked for")
    );

    drop(client);
    drop(tillerd);

    let (_tillerd, mut client) = place.start().await;

    assert_eq!(klipper_in(&mut client).await["commits_behind_count"], 1);
}

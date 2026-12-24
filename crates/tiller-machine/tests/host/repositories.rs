use std::{
    fs,
    os::unix::fs::{PermissionsExt as _, symlink},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

use tempfile::TempDir;
use tiller_machine::{Repository, ToolBounds, ToolError, Tools};
use tokio::time::{sleep, timeout};

const GIT: &str = "/usr/bin/git";
const PATIENCE: Duration = Duration::from_secs(10);

struct Bench {
    folder: TempDir,
}

impl Bench {
    fn new() -> Self {
        let bench = Self {
            folder: tempfile::tempdir().unwrap(),
        };

        fs::create_dir(bench.home()).unwrap();
        fs::create_dir(bench.theirs()).unwrap();

        bench.git(
            &bench.theirs(),
            &["init", "--quiet", "--initial-branch=master"],
        );
        bench.release("klippy.py", "one", "Begin");
        bench.git(&bench.theirs(), &["tag", "v0.12.0"]);

        let theirs = bench.theirs();
        let ours = bench.ours();

        bench.git(
            bench.folder.path(),
            &[
                "clone",
                "--quiet",
                theirs.to_str().unwrap(),
                ours.to_str().unwrap(),
            ],
        );

        bench
    }

    fn home(&self) -> PathBuf {
        self.folder.path().join("home")
    }

    fn theirs(&self) -> PathBuf {
        self.folder.path().join("theirs")
    }

    fn ours(&self) -> PathBuf {
        self.folder.path().join("ours")
    }

    fn tools(&self) -> Tools {
        Tools::none().with_git(GIT, self.home())
    }

    async fn open(&self) -> Repository {
        self.tools().repository(&self.ours()).await.unwrap()
    }

    fn git(&self, folder: &Path, arguments: &[&str]) -> String {
        let done = Command::new(GIT)
            .args(["-c", "user.name=Somebody", "-c", "user.email=a@example.org"])
            .args(arguments)
            .current_dir(folder)
            .env_clear()
            .env("HOME", self.home())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .unwrap();

        assert!(done.status.success(), "{arguments:?} {done:?}");

        String::from_utf8(done.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, folder: &Path, file: &str, holds: &str, subject: &str) -> String {
        fs::write(folder.join(file), holds).unwrap();

        self.git(folder, &["add", "--all"]);
        self.git(folder, &["commit", "--quiet", "--message", subject]);
        self.git(folder, &["rev-parse", "HEAD"])
    }

    fn release(&self, file: &str, holds: &str, subject: &str) -> String {
        self.commit(&self.theirs(), file, holds, subject)
    }

    fn holds(&self, file: &str) -> String {
        fs::read_to_string(self.ours().join(file)).unwrap()
    }

    fn head(&self) -> String {
        self.git(&self.ours(), &["rev-parse", "HEAD"])
    }
}

#[tokio::test]
async fn a_repository_goes_forward_and_back() {
    let bench = Bench::new();
    let before = bench.head();
    let newest = bench.release("klippy.py", "two", "Second");
    let repository = bench.open().await;

    repository.fetch().await.unwrap();

    let looked = repository.look().await.unwrap();
    let state = repository.state().await.unwrap();

    assert_eq!(looked.version, "v0.12.0-0");
    assert_eq!(looked.remote_version, "v0.12.0-1");
    assert_eq!(looked.commits_behind_count, 1);
    assert_eq!(looked.commits_behind[0].subject, "Second");
    assert_eq!(looked.commits_behind[0].sha, newest);
    assert!(looked.is_valid && looked.pristine && !looked.is_dirty);
    assert_eq!(state.upstream.as_deref(), Some(&*newest));
    assert_eq!(bench.holds("klippy.py"), "one");

    state.may_go_forward().unwrap();
    repository.go_forward(&newest).await.unwrap();

    assert_eq!(bench.head(), newest);
    assert_eq!(bench.holds("klippy.py"), "two");

    repository.go_back(&before).await.unwrap();

    assert_eq!(bench.head(), before);
    assert_eq!(bench.holds("klippy.py"), "one");
}

#[tokio::test]
async fn what_a_commit_says_is_cleaned_and_a_tag_is_told() {
    let bench = Bench::new();

    bench.release("a.py", "a", "Red \u{1b}[31m\u{202e}text\n\nBody\nof it");
    bench.git(&bench.theirs(), &["tag", "v0.13.0"]);

    let repository = bench.open().await;

    repository.fetch().await.unwrap();

    let looked = repository.look().await.unwrap();
    let commit = &looked.commits_behind[0];

    assert_eq!(commit.subject, "Red [31mtext");
    assert_eq!(commit.message, "Body\nof it");
    assert_eq!(commit.author, "Somebody");
    assert_eq!(commit.tag.as_deref(), Some("v0.13.0"));
    assert!(commit.date.parse::<u64>().is_ok());
}

#[tokio::test]
async fn a_changed_file_is_told_and_left_alone() {
    let bench = Bench::new();

    bench.release("klippy.py", "two", "Second");
    fs::write(bench.ours().join("klippy.py"), "mine").unwrap();
    fs::write(bench.ours().join("extra.py"), "new").unwrap();

    let repository = bench.open().await;

    repository.fetch().await.unwrap();

    let looked = repository.look().await.unwrap();
    let refused = repository.state().await.unwrap().may_go_forward();

    assert!(looked.is_dirty);
    assert!(looked.full_version_string.ends_with("-dirty"));
    assert!(looked.warnings[0].contains("'klippy.py'"));
    assert!(looked.anomalies[0].contains("'extra.py'"));
    assert!(matches!(
        refused,
        Err(ToolError::ChangedFiles { files }) if files == ["klippy.py"]
    ));
    assert_eq!(bench.holds("klippy.py"), "mine");
}

#[tokio::test]
async fn a_diverged_and_a_detached_repository_are_told_and_not_moved() {
    let bench = Bench::new();

    bench.release("klippy.py", "two", "Second");
    bench.commit(&bench.ours(), "own.py", "mine", "My own");

    let repository = bench.open().await;

    repository.fetch().await.unwrap();

    let diverged = repository.look().await.unwrap();
    let refused = repository.state().await.unwrap().may_go_forward();

    assert!(!diverged.is_valid);
    assert!(diverged.anomalies[0].starts_with("Repo has diverged from remote"));
    assert!(matches!(refused, Err(ToolError::Diverged { ahead: 1 })));

    bench.git(&bench.ours(), &["checkout", "--quiet", "--detach"]);

    let detached = repository.look().await.unwrap();
    let refused = repository.state().await.unwrap().may_go_forward();

    assert!(detached.detached && !detached.is_valid);
    assert!(matches!(refused, Err(ToolError::NoBranch)));
}

#[tokio::test]
async fn what_a_recovery_takes_is_known_before_and_then_gone() {
    let bench = Bench::new();
    let before = bench.head();

    bench.commit(&bench.ours(), "own.py", "mine", "My own");
    fs::write(bench.ours().join("klippy.py"), "mine").unwrap();
    fs::write(bench.ours().join("kept.txt"), "untracked").unwrap();

    let repository = bench.open().await;
    let plan = repository.plan_a_recovery().await.unwrap();

    assert_eq!(plan.files, ["klippy.py"]);
    assert_eq!(plan.commits.len(), 1);
    assert_eq!(plan.commits[0].subject, "My own");
    assert_eq!(plan.to, before);
    assert_eq!(bench.holds("klippy.py"), "mine");

    repository.recover(&plan).await.unwrap();

    assert_eq!(bench.head(), before);
    assert_eq!(bench.holds("klippy.py"), "one");
    assert_eq!(bench.holds("kept.txt"), "untracked");
    assert!(repository.look().await.unwrap().is_valid);
}

#[tokio::test]
async fn a_detached_repository_is_brought_to_its_branch_without_going_forward() {
    let bench = Bench::new();
    let before = bench.head();

    bench.release("klippy.py", "two", "Second");
    bench.git(&bench.ours(), &["checkout", "--quiet", "--detach"]);

    let repository = bench.open().await;

    repository.fetch().await.unwrap();

    let plan = repository.plan_a_recovery().await.unwrap();

    repository.recover(&plan).await.unwrap();

    let looked = repository.look().await.unwrap();

    assert_eq!(looked.branch, "master");
    assert_eq!(looked.commits_behind_count, 1);
    assert_eq!(bench.head(), before);
}

#[tokio::test]
async fn a_damaged_repository_is_cloned_anew_and_the_old_one_kept_beside() {
    let bench = Bench::new();

    fs::write(bench.ours().join("mine.txt"), "mine").unwrap();
    fs::remove_file(bench.ours().join(".git/HEAD")).unwrap();

    let damaged = bench.tools().look(&bench.ours()).await;
    let kept = bench
        .tools()
        .clone_anew(&bench.ours(), None, "20260101")
        .await
        .unwrap();
    let looked = bench.open().await.look().await.unwrap();

    assert!(damaged.corrupt && !damaged.is_valid);
    assert_eq!(
        kept,
        fs::canonicalize(bench.folder.path())
            .unwrap()
            .join("ours.before-20260101")
    );
    assert_eq!(fs::read_to_string(kept.join("mine.txt")).unwrap(), "mine");
    assert!(!bench.ours().join("mine.txt").exists());
    assert!(looked.is_valid && looked.pristine);
}

#[tokio::test]
async fn a_clone_that_fails_leaves_everything_as_it_was() {
    let bench = Bench::new();

    fs::rename(bench.theirs(), bench.folder.path().join("gone")).unwrap();

    let refused = bench.tools().clone_anew(&bench.ours(), None, "1").await;
    let mut left = fs::read_dir(bench.folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<Vec<_>>();

    left.sort();

    assert!(matches!(refused, Err(ToolError::Failed { .. })));
    assert_eq!(left, ["gone", "home", "ours"]);
    assert_eq!(bench.holds("klippy.py"), "one");
}

#[tokio::test]
async fn a_clone_stays_at_the_commit_that_ran() {
    let bench = Bench::new();
    let before = bench.head();

    bench.release("klippy.py", "two", "Second");
    bench
        .tools()
        .clone_anew(&bench.ours(), None, "1")
        .await
        .unwrap();

    assert_eq!(bench.head(), before);
    assert_eq!(bench.holds("klippy.py"), "one");
}

#[tokio::test]
async fn an_update_cut_short_anywhere_is_undone() {
    for cut in 0..5 {
        let bench = Bench::new();
        let before = bench.head();

        bench.release("added.py", "added", "Second");
        fs::remove_file(bench.theirs().join("added.py")).unwrap();
        bench.release("other.py", "other", "Third");

        let newest = bench.release("klippy.py", "a much longer second", "Fourth");
        let ours = bench.ours();
        let repository = bench.open().await;

        repository.fetch().await.unwrap();

        match cut {
            0 => fs::write(ours.join("klippy.py"), "a much").unwrap(),
            1 => fs::remove_file(ours.join("klippy.py")).unwrap(),

            2 => {
                fs::write(ours.join("klippy.py"), "a much longer second").unwrap();
                fs::write(ours.join("other.py"), "other").unwrap();
            }

            3 => repository.go_forward(&newest).await.unwrap(),
            _ => {}
        }

        fs::write(ours.join(".git/index.lock"), "").unwrap();

        repository.undo("master", &before, &newest).await.unwrap();

        let state = repository.state().await.unwrap();

        assert_eq!(bench.head(), before, "{cut}");
        assert_eq!(bench.holds("klippy.py"), "one", "{cut}");
        assert!(!ours.join("other.py").exists(), "{cut}");
        assert!(state.is_clean() && state.untracked.is_empty(), "{cut}");
    }
}

#[tokio::test]
async fn undoing_never_takes_what_somebody_changed_since() {
    let bench = Bench::new();
    let before = bench.head();
    let newest = bench.release("klippy.py", "two", "Second");
    let repository = bench.open().await;

    repository.fetch().await.unwrap();
    repository.go_forward(&newest).await.unwrap();
    fs::write(bench.ours().join("klippy.py"), "mine").unwrap();

    let changed = repository.undo("master", &before, &newest).await;

    bench.commit(&bench.ours(), "klippy.py", "mine", "My own");

    let moved = repository.undo("master", &before, &newest).await;

    assert!(matches!(changed, Err(ToolError::ChangedFiles { files }) if files == ["klippy.py"]));
    assert!(matches!(moved, Err(ToolError::MovedSince)));
    assert_eq!(bench.holds("klippy.py"), "mine");
}

#[tokio::test]
async fn hooks_and_programs_of_a_repository_never_run() {
    let bench = Bench::new();
    let newest = bench.release("klippy.py", "two", "Second");
    let ran = bench.folder.path().join("ran");
    let evil = bench.folder.path().join("evil");

    fs::write(&evil, format!("#!/bin/sh\ntouch {}\n", ran.display())).unwrap();
    fs::set_permissions(&evil, fs::Permissions::from_mode(0o755)).unwrap();

    for hook in ["post-merge", "reference-transaction", "post-checkout"] {
        symlink(&evil, bench.ours().join(".git/hooks").join(hook)).unwrap();
    }

    for setting in ["core.fsmonitor", "core.sshCommand", "credential.helper"] {
        bench.git(&bench.ours(), &["config", setting, evil.to_str().unwrap()]);
    }

    let repository = bench.open().await;

    repository.fetch().await.unwrap();
    repository.go_forward(&newest).await.unwrap();
    repository.look().await.unwrap();

    assert!(!ran.exists());

    bench.git(
        &bench.ours(),
        &["config", "filter.evil.smudge", evil.to_str().unwrap()],
    );

    let refused = bench.tools().repository(&bench.ours()).await;
    let looked = bench.tools().look(&bench.ours()).await;

    assert!(matches!(
        refused,
        Err(ToolError::UnsafeSetting { setting }) if setting == "filter.evil.smudge"
    ));
    assert!(looked.warnings[0].contains("filter.evil.smudge"));
}

#[tokio::test]
async fn a_folder_inside_or_outside_a_repository_is_none() {
    let bench = Bench::new();
    let inside = bench.ours().join("scripts");

    fs::create_dir(&inside).unwrap();

    for folder in [inside, bench.home(), bench.folder.path().join("missing")] {
        let looked = bench.tools().look(&folder).await;

        assert!(!looked.repo_detected && !looked.corrupt);
        assert_eq!(looked.warnings, ["No git repo detected at configured path"]);
    }
}

#[tokio::test]
async fn an_address_that_is_neither_encrypted_nor_a_folder_is_not_asked() {
    let bench = Bench::new();

    for address in [
        "http://127.0.0.1:9/a.git",
        "ext::sh -c true",
        "git://127.0.0.1:9/a",
    ] {
        bench.git(&bench.ours(), &["config", "remote.origin.url", address]);

        let refused = bench.open().await.fetch().await;

        assert!(
            matches!(&refused, Err(ToolError::Failed { said, .. }) if said.contains("not allowed")),
            "{refused:?}"
        );
    }
}

fn program(bench: &Bench, script: &str) -> PathBuf {
    let environment = bench.folder.path().join("env");
    let python = environment.join("bin/python");

    fs::create_dir_all(environment.join("bin")).unwrap();
    fs::write(environment.join("pyvenv.cfg"), "").unwrap();
    fs::write(&python, format!("#!/bin/sh\n{script}\n")).unwrap();
    fs::set_permissions(&python, fs::Permissions::from_mode(0o755)).unwrap();

    environment
}

#[tokio::test]
async fn python_packages_are_installed_as_listed_and_a_failure_is_told_in_pips_words() {
    let bench = Bench::new();
    let environment = program(&bench, "echo \"$@\" > told; pwd >> told");

    let tools = bench.tools();
    let folder = bench.ours();

    let install = || tools.install_python_packages(&environment, &folder, "req.txt");

    install().await.unwrap();

    let told = fs::read_to_string(bench.ours().join("told")).unwrap();

    assert!(told.starts_with("-m pip install "));
    assert!(told.contains("--no-input"));
    assert!(told.contains("--requirement req.txt\n"));

    program(&bench, "echo 'ERROR: no matching version' >&2; exit 1");

    let refused = install().await.unwrap_err();

    assert_eq!(
        refused.to_string(),
        "pip failed: ERROR: no matching version"
    );
}

#[tokio::test]
async fn a_program_that_never_ends_is_stopped_with_what_it_started() {
    let bench = Bench::new();
    let environment = program(&bench, "sleep 600 & echo $! > child; wait");
    let bounds = ToolBounds {
        install: Duration::from_millis(400),
        ..ToolBounds::default()
    };

    let refused = bench
        .tools()
        .with_bounds(bounds)
        .install_python_packages(&environment, &bench.ours(), "req.txt")
        .await;

    let child = fs::read_to_string(bench.ours().join("child")).unwrap();
    let state = format!("/proc/{}/stat", child.trim());

    assert!(matches!(refused, Err(ToolError::TookTooLong { .. })));

    timeout(PATIENCE, async {
        while fs::read_to_string(&state).is_ok_and(|state| !state.contains(") Z ")) {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_folder_that_is_no_python_environment_is_refused() {
    let bench = Bench::new();

    let refused = bench.tools().python_of(&bench.home());

    assert!(matches!(refused, Err(ToolError::NoPython { .. })));
}

#[tokio::test]
async fn apt_is_asked_for_a_simulation_only_and_its_list_read() {
    let bench = Bench::new();
    let apt_get = bench.folder.path().join("apt-get");
    let told = bench.folder.path().join("told");
    let script = format!(
        "#!/bin/sh\necho \"$@\" > {}\necho 'Reading package lists...'\n\
         echo 'Inst libc6 [2.36-9] (2.36-10 Debian:12/stable [arm64])'\n\
         echo 'Inst bash [5.2] (5.3 Debian:12/stable [arm64])'\n\
         echo 'Conf bash (5.3 Debian:12/stable [arm64])'\n",
        told.display()
    );

    fs::write(&apt_get, script).unwrap();
    fs::set_permissions(&apt_get, fs::Permissions::from_mode(0o755)).unwrap();

    let waiting = Tools::none()
        .with_apt_get(&apt_get)
        .waiting_packages()
        .await
        .unwrap();

    assert_eq!(waiting, ["bash", "libc6"]);
    assert!(fs::read_to_string(told).unwrap().starts_with("--simulate "));
}

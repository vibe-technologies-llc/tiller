use std::time::Duration;

use axum::http::HeaderValue;
use futures_util::FutureExt as _;
use tempfile::TempDir;
use tiller_config::Network;
use tiller_store::{BackupName, Bounds};
use tokio::time::timeout;

use super::*;

const HOUR: Duration = Duration::from_hours(1);
const SECOND: Duration = Duration::from_secs(1);
const PATIENCE: Duration = Duration::from_secs(20);

const HOME: &str = "192.168.1.7:4711";
const ELSEWHERE: &str = "203.0.113.7:4711";

const SOME_CALL: Purpose<'_> = Purpose::Call("server.info");
const STOP: Purpose<'_> = Purpose::Call(EmergencyStop::METHOD);

struct Door {
    access: Access,
    store: Store,
    now: Moment,
    home: TempDir,
}

impl Door {
    fn new() -> Self {
        Self::with(AccessSection::default(), &Limits::default())
    }

    fn with(rules: AccessSection, limits: &Limits) -> Self {
        let home = tempfile::tempdir().unwrap();
        let store = Store::open(home.path(), Bounds::default()).unwrap();

        Self {
            access: Access::open(rules, &store, limits).unwrap(),
            store,
            now: Moment::now(),
            home,
        }
    }

    fn pass_time(&mut self, time: Duration) {
        self.now.clock += time;
        self.now.steady += time;
    }

    fn comes(&self, from: &str, header: Option<(&'static str, &str)>, query: &str) -> Visitor {
        let headers = header
            .into_iter()
            .map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_str(value).unwrap()))
            .collect();

        self.access
            .visitor(from.parse().unwrap(), &headers, query, None, self.now)
    }

    fn comes_with_token(&self, from: &str, token: &Secret) -> Visitor {
        let header = format!("Bearer {}", token.reveal());

        self.comes(from, Some(("authorization", &header)), "")
    }

    fn comes_with_key(&self, from: &str, key: &str) -> Visitor {
        self.comes(from, Some(("x-api-key", key)), "")
    }

    fn comes_with_ticket(&self, from: &str, ticket: &Secret) -> Visitor {
        self.comes(from, None, &format!("token={}", ticket.reveal()))
    }

    fn create(&mut self, name: &str) -> Session {
        self.access
            .create(
                &mut self.store,
                name,
                format!("hash of {name}"),
                self.now.clock,
            )
            .unwrap()
    }

    fn verified(name: &str) -> Verified {
        Verified {
            name: name.to_owned(),
            password_hash: format!("hash of {name}"),
        }
    }

    fn sign_in(&mut self, name: &str) -> Session {
        self.access
            .sign_in(&mut self.store, &Self::verified(name), self.now.clock)
            .unwrap()
    }

    fn sign_out(&mut self, name: &str) {
        self.access.sign_out(&mut self.store, name, || {}).unwrap();
    }

    fn delete(&mut self, name: &str) {
        self.access.delete(&mut self.store, name, || {}).unwrap();
    }

    fn back_up(&self) -> BackupName {
        let name = BackupName::parse("one.db").unwrap();

        self.store.back_up(&name).unwrap();
        name
    }

    fn restore(&mut self, backup: &BackupName) {
        self.store.restore(backup).unwrap();
        self.access.follow_a_restore(&mut self.store).unwrap();
    }

    fn admits(&self, visitor: &Visitor) -> bool {
        self.access.admit(visitor, SOME_CALL).is_ok()
    }

    fn refusal(&self, visitor: &Visitor) -> Refusal {
        match self.access.admit(visitor, SOME_CALL) {
            Err(AccessError::Refused(refusal)) => refusal,
            other => panic!("a refusal was expected, not {other:?}"),
        }
    }
}

#[test]
fn whoever_is_at_home_comes_in_and_a_stranger_only_gets_to_sign_in() {
    let door = Door::new();
    let at_home = door.comes(HOME, None, "");
    let stranger = door.comes(ELSEWHERE, None, "");

    for purpose in [
        SOME_CALL,
        STOP,
        Purpose::Bridge,
        Purpose::Identify,
        Purpose::Listen,
    ] {
        assert!(door.access.admit(&at_home, purpose).is_ok(), "{purpose:?}");
        assert!(
            door.access.admit(&stranger, purpose).is_err(),
            "{purpose:?}"
        );
    }

    assert!(door.access.admit(&stranger, Purpose::Connect).is_ok());

    for method in [
        "access.info",
        "tiller.access.prove_identity",
        "access.login",
        "access.refresh_jwt",
        "server.connection.identify",
    ] {
        assert!(
            door.access.admit(&stranger, Purpose::Call(method)).is_ok(),
            "{method}"
        );
    }

    assert_eq!(door.refusal(&stranger), Refusal::Unknown);
}

#[test]
fn only_the_networks_in_the_configuration_are_trusted() {
    let rules = AccessSection {
        trusted_networks: vec![Network::try_from("203.0.113.0/24".to_owned()).unwrap()],
        ..AccessSection::default()
    };
    let door = Door::with(rules, &Limits::default());

    assert!(door.admits(&door.comes(ELSEWHERE, None, "")));
    assert!(!door.admits(&door.comes(HOME, None, "")));
}

#[test]
fn a_proxy_does_not_lend_its_address_to_those_behind_it() {
    let door = Door::new();
    let forwarded = |from, address| door.comes(from, Some(("x-forwarded-for", address)), "");

    assert!(door.admits(&forwarded("127.0.0.1:9", "192.168.1.7")));
    assert!(!door.admits(&forwarded("127.0.0.1:9", "203.0.113.7")));
    assert!(!door.admits(&forwarded("192.168.1.9:9", "192.168.1.7")));
}

#[test]
fn an_access_token_lets_a_user_in_for_an_hour_and_a_refresh_token_gets_the_next() {
    let mut door = Door::new();

    let session = door.create("ada");

    let user = door.comes_with_token(ELSEWHERE, &session.access_token);

    assert!(door.admits(&user));
    assert_eq!(door.access.name_of(&user).unwrap(), "ada");

    door.pass_time(HOUR);

    let late = door.comes_with_token(ELSEWHERE, &session.access_token);
    let (name, token) = door
        .access
        .refresh(&session.refresh_token, door.now)
        .unwrap();

    assert_eq!(door.refusal(&late), Refusal::InvalidToken);
    assert!(door.admits(&user));
    assert_eq!(name, "ada");
    assert!(door.admits(&door.comes_with_token(ELSEWHERE, &token)));

    door.pass_time(HOUR * 24 * 90);

    for useless in [&session.refresh_token, &session.access_token] {
        assert!(matches!(
            door.access.refresh(useless, door.now),
            Err(AccessError::InvalidRefreshToken)
        ));
    }
}

#[test]
fn a_refresh_token_lets_nobody_in() {
    let mut door = Door::new();

    let session = door.create("ada");
    let visitor = door.comes_with_token(ELSEWHERE, &session.refresh_token);

    assert_eq!(door.refusal(&visitor), Refusal::InvalidToken);
}

#[test]
fn a_token_of_another_printer_lets_nobody_in() {
    let mut door = Door::new();
    let mut another = Door::new();

    let session = another.create("ada");

    door.create("ada");

    let visitor = door.comes_with_token(ELSEWHERE, &session.access_token);

    assert_eq!(door.refusal(&visitor), Refusal::InvalidToken);
    assert!(
        door.access
            .refresh(&session.refresh_token, door.now)
            .is_err()
    );
}

#[test]
fn a_wrong_credential_is_refused_even_at_home_but_never_the_emergency_stop() {
    let door = Door::new();
    let wrong_token = door.comes_with_token(HOME, &Secret::new("nonsense"));
    let wrong_key = door.comes_with_key(HOME, "nonsense");
    let stranger = door.comes_with_token(ELSEWHERE, &Secret::new("nonsense"));

    assert_eq!(door.refusal(&wrong_token), Refusal::InvalidToken);
    assert_eq!(door.refusal(&wrong_key), Refusal::InvalidApiKey);
    assert!(door.access.admit(&wrong_token, STOP).is_ok());
    assert!(door.access.admit(&wrong_key, STOP).is_ok());
    assert!(door.access.admit(&stranger, STOP).is_err());
}

#[test]
fn whoever_cloudflare_vouched_for_may_stop_the_printer_whatever_stale_credential_came_along() {
    let mut door = Door::with(
        AccessSection {
            force_logins: true,
            ..AccessSection::default()
        },
        &Limits::default(),
    );

    let voucher = Voucher::new("ada@example.com".to_owned(), door.now.steady + HOUR);
    let comes = |door: &Door, header: Option<(&'static str, &str)>| {
        let headers = header
            .into_iter()
            .map(|(name, value)| (name.parse().unwrap(), HeaderValue::from_str(value).unwrap()))
            .collect();

        door.access.visitor(
            ELSEWHERE.parse().unwrap(),
            &headers,
            "",
            Some(voucher.clone()),
            door.now,
        )
    };

    door.create("grace");

    let known = comes(&door, None);
    let stale = comes(&door, Some(("x-api-key", "nonsense")));
    let backup = door.back_up();

    door.restore(&backup);

    assert!(door.admits(&known));
    assert_eq!(door.refusal(&stale), Refusal::InvalidApiKey);
    assert!(door.access.admit(&stale, STOP).is_ok());
    assert!(!format!("{known:?}").contains("ada"));
}

#[test]
fn the_api_key_lets_in_until_it_is_renewed_and_whoever_came_with_it_stays() {
    let mut door = Door::new();

    let key = door.access.api_key();
    let holder = door.comes_with_key(ELSEWHERE, key.reveal());

    let renewed = door.access.renew_api_key(&mut door.store).unwrap();
    let late = door.comes_with_key(ELSEWHERE, key.reveal());

    assert_eq!(key.reveal().len(), 32);
    assert_ne!(key.reveal(), renewed.reveal());
    assert!(door.admits(&holder));
    assert_eq!(door.refusal(&late), Refusal::InvalidApiKey);
    assert!(door.admits(&door.comes_with_key(ELSEWHERE, renewed.reveal())));
    assert_eq!(
        door.store.api_key().unwrap().as_deref(),
        Some(renewed.reveal())
    );
}

#[test]
fn a_one_shot_token_is_good_once_for_five_seconds_and_at_one_address() {
    let mut door = Door::new();

    let key = door.access.api_key();
    let holder = door.comes_with_key(ELSEWHERE, key.reveal());
    let ticket = |door: &Door| door.access.issue_one_shot_token(&holder, door.now).unwrap();

    let used = ticket(&door);
    let stolen = ticket(&door);
    let expired = ticket(&door);
    let kept_long = ticket(&door);

    assert_eq!(used.reveal().len(), 32);
    assert!(door.admits(&door.comes_with_ticket(ELSEWHERE, &used)));
    assert!(!door.admits(&door.comes_with_ticket(ELSEWHERE, &used)));
    assert!(!door.admits(&door.comes_with_ticket("203.0.113.8:1", &stolen)));

    door.pass_time(Duration::from_millis(4_999));

    assert!(door.admits(&door.comes_with_ticket(ELSEWHERE, &kept_long)));

    door.pass_time(Duration::from_millis(1));

    assert!(!door.admits(&door.comes_with_ticket(ELSEWHERE, &expired)));
    assert!(!door.admits(&door.comes_with_ticket(ELSEWHERE, &Secret::new(""))));
}

#[test]
fn a_one_shot_token_is_worth_no_more_than_whoever_asked_for_it() {
    let mut door = Door::new();

    let session = door.create("ada");
    let user = door.comes_with_token(ELSEWHERE, &session.access_token);
    let ticket = door.access.issue_one_shot_token(&user, door.now).unwrap();
    let stranger = door.comes(ELSEWHERE, None, "");

    door.sign_out("ada");

    assert!(!door.admits(&door.comes_with_ticket(ELSEWHERE, &ticket)));
    assert!(
        door.access
            .issue_one_shot_token(&stranger, door.now)
            .is_err()
    );
}

#[test]
fn a_camera_token_opens_its_camera_until_a_day_has_passed_and_nothing_else() {
    let mut door = Door::new();

    let session = door.create("ada-lovelace");

    let user = door.comes_with_token(ELSEWHERE, &session.access_token);
    let token = door
        .access
        .camera_token(&user, CameraSeen::Ours("bed"), door.now.clock)
        .unwrap();
    let opens = |door: &Door, token: &Secret, camera| {
        door.access
            .camera_pass(token, CameraSeen::Ours(camera), door.now)
            .is_some()
    };

    assert!(opens(&door, &token, "bed"));
    assert!(opens(&door, &token, "bed"));
    assert!(!opens(&door, &token, "door"));
    assert!(!token.reveal().contains("lovelace"));

    for visitor in [
        door.comes_with_token(ELSEWHERE, &token),
        door.comes_with_key(ELSEWHERE, token.reveal()),
        door.comes_with_ticket(ELSEWHERE, &token),
        door.comes(ELSEWHERE, None, &format!("camera_token={}", token.reveal())),
    ] {
        assert!(!door.admits(&visitor), "{visitor:?}");
    }

    assert!(door.access.refresh(&token, door.now).is_err());

    door.pass_time((HOUR * 24).checked_sub(SECOND).unwrap());

    assert!(opens(&door, &token, "bed"));

    door.pass_time(SECOND);

    assert!(!opens(&door, &token, "bed"));
}

#[test]
fn nothing_but_an_unaltered_camera_token_opens_a_camera() {
    let mut door = Door::new();
    let mut another = Door::new();

    let session = door.create("ada");
    let elsewhere = another.create("ada");

    let user = door.comes_with_token(ELSEWHERE, &session.access_token);
    let user_elsewhere = another.comes_with_token(ELSEWHERE, &elsewhere.access_token);
    let ticket = door.access.issue_one_shot_token(&user, door.now).unwrap();
    let token = door
        .access
        .camera_token(&user, CameraSeen::Ours("bed"), door.now.clock)
        .unwrap();
    let foreign = another
        .access
        .camera_token(&user_elsewhere, CameraSeen::Ours("bed"), door.now.clock)
        .unwrap();

    let (key_id, rest) = token.reveal().split_once('.').unwrap();
    let (until, signature) = rest.split_once('.').unwrap();
    let later = until.parse::<u64>().unwrap() + 1;
    let (_, of_an_access_token) = session.access_token.reveal().rsplit_once('.').unwrap();

    for useless in [
        String::new(),
        "..".to_owned(),
        format!("{key_id}.{until}."),
        format!("{key_id}.{later}.{signature}"),
        format!("{key_id}.{until}.{of_an_access_token}"),
        format!("{}.{signature}", token.reveal()),
        "a".repeat(100_000),
        door.access.api_key().reveal().to_owned(),
        session.access_token.reveal().to_owned(),
        ticket.reveal().to_owned(),
        foreign.reveal().to_owned(),
    ] {
        let pass =
            door.access
                .camera_pass(&Secret::new(&useless), CameraSeen::Ours("bed"), door.now);

        assert!(pass.is_none(), "{useless}");
    }
}

#[test]
fn only_a_user_whose_pictures_would_be_refused_is_given_camera_tokens() {
    let forced = AccessSection {
        force_logins: true,
        ..AccessSection::default()
    };
    let mut door = Door::new();
    let mut strict_door = Door::with(forced, &Limits::default());

    let session = door.create("ada");
    let strict_session = strict_door.create("ada");

    let bearer = format!("Bearer {}", strict_session.access_token.reveal());
    let voucher = Voucher::new("ada@example.com".to_owned(), strict_door.now.steady + HOUR);

    let through_cloudflare = strict_door.access.visitor(
        ELSEWHERE.parse().unwrap(),
        &HeaderMap::from_iter([(
            "authorization".parse().unwrap(),
            HeaderValue::from_str(&bearer).unwrap(),
        )]),
        "",
        Some(voucher),
        strict_door.now,
    );

    let away = door.comes_with_token(ELSEWHERE, &session.access_token);
    let at_home = door.comes_with_token(HOME, &session.access_token);
    let trusted = door.comes(HOME, None, "");
    let stranger = door.comes(ELSEWHERE, None, "");
    let key_holder = door.comes_with_key(ELSEWHERE, door.access.api_key().reveal());
    let at_a_strict_home = strict_door.comes_with_token(HOME, &strict_session.access_token);

    assert!(strict_door.admits(&through_cloudflare));
    assert!(door.access.needs_camera_tokens(&away));
    assert!(strict_door.access.needs_camera_tokens(&at_a_strict_home));

    for (door, visitor) in [
        (&door, at_home),
        (&door, trusted),
        (&door, stranger),
        (&door, key_holder),
        (&strict_door, through_cloudflare),
    ] {
        assert!(!door.access.needs_camera_tokens(&visitor), "{visitor:?}");
        assert!(
            door.access
                .camera_token(&visitor, CameraSeen::Ours("bed"), door.now.clock)
                .is_none()
        );
    }
}

#[tokio::test]
async fn a_camera_token_ends_with_the_login_it_was_given_to() {
    let mut door = Door::new();

    let first = door.create("ada");

    let opens = |door: &Door, token: &Secret| {
        door.access
            .camera_pass(token, CameraSeen::Ours("bed"), door.now)
    };
    let given = |door: &Door, session: &Session| {
        let user = door.comes_with_token(ELSEWHERE, &session.access_token);

        door.access
            .camera_token(&user, CameraSeen::Ours("bed"), door.now.clock)
            .unwrap()
    };
    let nobody = door.comes(ELSEWHERE, None, "");

    let before_signing_out = given(&door, &first);
    let watching = opens(&door, &before_signing_out).unwrap();

    assert!(
        door.access
            .no_longer_honours(&watching, &nobody)
            .now_or_never()
            .is_none()
    );

    door.sign_out("ada");

    assert!(opens(&door, &before_signing_out).is_none());

    let second = door.sign_in("ada");
    let before_the_deletion = given(&door, &second);
    let backup = door.back_up();

    assert!(opens(&door, &before_signing_out).is_none());
    assert!(
        door.access
            .no_longer_honours(&watching, &nobody)
            .now_or_never()
            .is_some()
    );

    door.delete("ada");

    assert!(opens(&door, &before_the_deletion).is_none());

    let third = door.create("ada");
    let after_the_backup = given(&door, &third);

    assert!(opens(&door, &before_the_deletion).is_none());

    door.restore(&backup);

    assert!(opens(&door, &after_the_backup).is_none());
    assert!(opens(&door, &before_the_deletion).is_none());
}

#[tokio::test]
async fn whoever_is_watching_with_a_camera_token_is_cut_off_when_its_time_is_up() {
    let mut door = Door::new();

    let session = door.create("ada");
    let user = door.comes_with_token(ELSEWHERE, &session.access_token);
    let nobody = door.comes(ELSEWHERE, None, "");
    let token = door
        .access
        .camera_token(&user, CameraSeen::Ours("bed"), door.now.clock)
        .unwrap();

    door.now.steady = door.now.steady.checked_sub(SECOND).unwrap();
    door.now.clock += HOUR * 24;
    door.now.clock -= SECOND;

    let pass = door
        .access
        .camera_pass(&token, CameraSeen::Ours("bed"), door.now)
        .unwrap();

    timeout(PATIENCE, door.access.no_longer_honours(&pass, &nobody))
        .await
        .unwrap();
}

#[test]
fn one_shot_tokens_do_not_pile_up() {
    let limits = Limits {
        one_shot_tokens: 2,
        ..Limits::default()
    };
    let door = Door::with(AccessSection::default(), &limits);
    let holder = door.comes_with_key(ELSEWHERE, door.access.api_key().reveal());

    let [first, second, third] =
        [(); 3].map(|()| door.access.issue_one_shot_token(&holder, door.now).unwrap());

    assert!(!door.admits(&door.comes_with_ticket(ELSEWHERE, &first)));
    assert!(door.admits(&door.comes_with_ticket(ELSEWHERE, &second)));
    assert!(door.admits(&door.comes_with_ticket(ELSEWHERE, &third)));
}

#[test]
fn signing_out_ends_every_session_of_the_user_and_of_nobody_else() {
    let mut door = Door::new();

    let ada = door.create("ada");
    let bob = door.create("bob");
    let second = door.sign_in("ada");
    let at = |door: &Door, session: &Session| door.comes_with_token(HOME, &session.access_token);

    let inside = [at(&door, &ada), at(&door, &second)];
    let other = at(&door, &bob);

    door.sign_out("ada");

    for visitor in &inside {
        assert_eq!(door.refusal(visitor), Refusal::Unknown);
        assert!(door.access.admit(visitor, STOP).is_ok());
    }

    assert!(door.admits(&other));
    assert_eq!(door.refusal(&at(&door, &ada)), Refusal::InvalidToken);
    assert!(door.access.refresh(&ada.refresh_token, door.now).is_err());

    let again = door.sign_in("ada");

    assert!(door.admits(&at(&door, &again)));
    assert!(!door.admits(&at(&door, &ada)));
    assert!(!door.admits(&inside[0]));
}

#[test]
fn a_deleted_user_is_out_even_if_the_name_is_taken_again() {
    let mut door = Door::new();

    let session = door.create("ada");
    let visitor = door.comes_with_token(ELSEWHERE, &session.access_token);

    door.delete("ada");

    assert!(!door.admits(&visitor));

    door.create("ada");

    assert!(!door.admits(&visitor));
    assert!(!door.admits(&door.comes_with_token(ELSEWHERE, &session.access_token)));
}

#[test]
fn a_password_checked_before_it_changed_opens_nothing_after() {
    let mut door = Door::new();

    door.create("ada");
    door.access
        .change_password(&mut door.store, &Door::verified("ada"), "new".to_owned())
        .unwrap();

    let late = door
        .access
        .sign_in(&mut door.store, &Door::verified("ada"), door.now.clock);

    assert!(matches!(
        late,
        Err(ApiError::Access(AccessError::WrongCredentials))
    ));
}

#[test]
fn forced_logins_count_once_there_is_a_user_to_log_in() {
    let rules = AccessSection {
        force_logins: true,
        ..AccessSection::default()
    };
    let mut door = Door::with(rules, &Limits::default());

    let before = door.comes(HOME, None, "");

    assert!(!door.access.needs_a_login());
    assert!(door.admits(&before));

    let session = door.create("ada");
    let after = door.comes(HOME, None, "");
    let key = door.access.api_key();

    assert!(door.access.needs_a_login());
    assert!(door.access.is_trusted(&after));
    assert_eq!(door.refusal(&after), Refusal::LoginsForced);
    assert!(door.access.admit(&after, STOP).is_err());
    assert!(door.admits(&before));
    assert!(door.admits(&door.comes_with_token(HOME, &session.access_token)));
    assert!(door.admits(&door.comes_with_key(HOME, key.reveal())));
}

#[test]
fn after_a_restore_everybody_is_judged_again() {
    let rules = AccessSection {
        force_logins: true,
        ..AccessSection::default()
    };
    let mut door = Door::with(rules, &Limits::default());

    let trusted = door.comes(HOME, None, "");
    let old_key = door.access.api_key();
    let stays = door.create("stays");
    let leaves = door.create("leaves");
    let backup = door.back_up();

    let new_key = door.access.renew_api_key(&mut door.store).unwrap();
    let newer = door.create("newer");

    door.sign_out("leaves");

    let came_with =
        |door: &Door, session: &Session| door.comes_with_token(ELSEWHERE, &session.access_token);
    let staying = came_with(&door, &stays);
    let too_new = came_with(&door, &newer);
    let holder = door.comes_with_key(ELSEWHERE, new_key.reveal());

    assert_eq!(
        [&trusted, &staying, &too_new, &holder].map(|visitor| door.admits(visitor)),
        [true; 4]
    );

    door.restore(&backup);

    assert!(door.admits(&staying));
    assert!(!door.admits(&trusted));
    assert!(!door.admits(&too_new));
    assert!(!door.admits(&holder));
    assert!(!door.admits(&came_with(&door, &leaves)));
    assert!(door.admits(&door.comes_with_key(ELSEWHERE, old_key.reveal())));

    let back = door.sign_in("leaves");

    assert!(door.admits(&came_with(&door, &back)));
}

#[tokio::test]
async fn whoever_waits_for_rights_to_end_hears_of_it() {
    let mut door = Door::new();

    let ada = door.create("ada");

    door.create("bob");

    let visitor = door.comes_with_token(ELSEWHERE, &ada.access_token);

    let Door { access, store, .. } = &mut door;

    let end = access.no_longer_admits(&visitor, Purpose::Bridge);

    tokio::pin!(end);

    assert!((&mut end).now_or_never().is_none());

    access.sign_out(store, "bob", || {}).unwrap();

    assert!((&mut end).now_or_never().is_none());

    access.sign_out(store, "ada", || {}).unwrap();
    end.await;
}

#[tokio::test]
async fn guessing_is_slowed_down_and_only_where_it_comes_from() {
    let mut door = Door::new();

    let guesser = door.comes(ELSEWHERE, None, "");
    let owner = door.comes("198.51.100.1:9", None, "");
    let hash = door
        .access
        .hash(&owner, Secret::new("right"))
        .await
        .unwrap();

    door.access
        .create(&mut door.store, "ada", hash, door.now.clock)
        .unwrap();

    let tries = async |door: &Door, visitor: &Visitor, name: &str, password: &str| {
        door.access
            .verify(visitor, name.to_owned(), Secret::new(password), door.now)
            .await
            .map(|verified| verified.name)
    };

    for name in ["ada", "ada", "ada", "nobody", "nobody", "nobody"] {
        assert!(matches!(
            tries(&door, &guesser, name, "wrong").await,
            Err(AccessError::WrongCredentials)
        ));
    }

    assert!(matches!(
        tries(&door, &guesser, "ada", "right").await,
        Err(AccessError::SlowDown { seconds: 1 })
    ));
    assert_eq!(tries(&door, &owner, "ada", "right").await.unwrap(), "ada");

    door.pass_time(SECOND);

    assert_eq!(tries(&door, &guesser, "ada", "right").await.unwrap(), "ada");
}

#[test]
fn users_have_names_that_can_be_told_apart() {
    let mut door = Door::new();

    door.create("ada");

    for name in ["", " ", "a\nb", "a\0", &"a".repeat(256)] {
        assert!(matches!(
            door.access.may_be_created(name),
            Err(AccessError::UnfitUsername { .. })
        ));
    }

    for name in ["_TRUSTED_USER_", "_API_KEY_USER_"] {
        assert!(matches!(
            door.access.may_be_created(name),
            Err(AccessError::ReservedUser(_))
        ));
        assert!(door.access.delete(&mut door.store, name, || {}).is_err());
    }

    assert!(matches!(
        door.access.may_be_created("ada"),
        Err(AccessError::UserExists(_))
    ));
}

#[test]
fn nothing_secret_is_printed() {
    let mut door = Door::new();

    let session = door.create("ada");
    let key = door.access.api_key();

    let user = door.comes_with_token(HOME, &session.access_token);
    let holder = door.comes_with_key(HOME, key.reveal());

    let printed = format!("{session:?} {user:?} {holder:?}");

    for secret in [&session.access_token, &session.refresh_token, &key] {
        assert!(!printed.contains(secret.reveal()));
    }
}

#[tokio::test]
async fn the_printer_proof_survives_a_restart_and_opens_neither_an_account_nor_a_camera() {
    let mut door = Door::new();
    let limits = Limits::default();
    let asked = ProveIdentity::new([7; 32]);
    let session = door.create("ada");
    let visitor = door.comes(ELSEWHERE, None, "");

    let user = door.comes_with_token(ELSEWHERE, &session.access_token);
    let camera = door
        .access
        .camera_token(&user, CameraSeen::Ours("bed"), door.now.clock)
        .unwrap();
    let (camera_message, _) = camera.reveal().rsplit_once('.').unwrap();
    let (access_message, _) = session.access_token.reveal().rsplit_once('.').unwrap();

    let store = crate::StoreWork::new(door.store, &limits);
    let proof = door
        .access
        .prove_identity(&store, &limits, &visitor, &asked, door.now)
        .await
        .unwrap();

    for value in [&proof.public_key, &proof.signature] {
        for token in [
            Secret::new(value),
            Secret::new(format!("{camera_message}.{value}")),
            Secret::new(format!("{access_message}.{value}")),
        ] {
            let bearer = format!("Bearer {}", token.reveal());
            let mut headers = axum::http::HeaderMap::new();

            headers.insert("authorization", HeaderValue::from_str(&bearer).unwrap());

            let sent =
                door.access
                    .visitor(ELSEWHERE.parse().unwrap(), &headers, "", None, door.now);

            assert!(door.access.admit(&sent, SOME_CALL).is_err());
            assert!(door.access.refresh(&token, door.now).is_err());
            assert!(
                door.access
                    .camera_pass(&token, CameraSeen::Ours("bed"), door.now)
                    .is_none()
            );
        }
    }

    drop(store);
    drop(door.access);

    let reopened = Store::open(door.home.path(), Bounds::default()).unwrap();
    let access = Access::open(AccessSection::default(), &reopened, &limits).unwrap();
    let store = crate::StoreWork::new(reopened, &limits);

    let again = access
        .prove_identity(&store, &limits, &visitor, &asked, door.now)
        .await
        .unwrap();

    assert_eq!(again, proof);
}

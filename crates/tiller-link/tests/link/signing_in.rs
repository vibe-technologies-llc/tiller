use std::time::Duration;

use tiller_client::{CloudflareError, CloudflarePass, GoodFor};
use tiller_link::{LinkError, SignIn, WayBack};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::TcpStream,
    time::{sleep, timeout},
};

use crate::{pretend::PATIENCE, pretend_access::PretendAccess};

const A_PERSON: &str = "Sec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: document\r\n";
const A_PAGES_SCRIPT: &str = "Sec-Fetch-Mode: no-cors\r\nSec-Fetch-Dest: empty\r\n";
const A_PAGES_FRAME: &str = "Sec-Fetch-Mode: navigate\r\nSec-Fetch-Dest: iframe\r\n";

fn taken_apart(url: &str) -> (&str, &str) {
    let named = url.strip_prefix("http://").unwrap();

    named.split_at(named.find('/').unwrap())
}

fn beside(url: &str, path: &str) -> String {
    format!("http://{}{path}", taken_apart(url).0)
}

async fn say(authority: &str, request: &str) -> String {
    let mut browser = TcpStream::connect(authority).await.unwrap();
    let mut answer = String::new();

    browser.write_all(request.as_bytes()).await.unwrap();
    timeout(PATIENCE, browser.read_to_string(&mut answer))
        .await
        .unwrap()
        .unwrap();
    answer
}

async fn open(url: &str, sent_by: &str) -> String {
    let (authority, target) = taken_apart(url);

    say(
        authority,
        &format!("GET {target} HTTP/1.1\r\nHost: {authority}\r\n{sent_by}\r\n"),
    )
    .await
}

pub async fn a_person_opens(url: &str) {
    assert!(open(url, A_PERSON).await.starts_with("HTTP/1.1 303"));
    assert!(
        open(&beside(url, "/thanks"), A_PERSON)
            .await
            .starts_with("HTTP/1.1 200")
    );
}

async fn finish(sign_in: SignIn) -> Result<CloudflarePass, LinkError> {
    timeout(PATIENCE, sign_in.finish()).await.unwrap()
}

#[tokio::test]
async fn whoever_signs_in_in_the_browser_gets_a_pass_and_a_page_without_secrets() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let landed = open(&back, A_PERSON).await;
    let thanked = open(&beside(&back, "/thanks"), A_PERSON).await;

    assert!(landed.starts_with("HTTP/1.1 303"));
    assert!(landed.contains("\r\nLocation: /thanks\r\n"));
    assert!(landed.contains("Referrer-Policy: no-referrer"));
    assert!(landed.contains("Cache-Control: no-store"));
    assert!(!landed.contains("code-0"));
    assert!(thanked.starts_with("HTTP/1.1 200"));

    let pass = finish(sign_in).await.unwrap();
    let token = access.set(|state| state.good_token.clone());

    assert_eq!(pass.token().reveal(), token);
    assert!(pass.is_renewable());
    assert_eq!(pass.good_for(Duration::ZERO), GoodFor::Now);
    assert!(!format!("{pass:?}").contains(&token));
}

#[tokio::test]
async fn an_answer_with_another_state_is_refused_and_the_right_one_still_counts() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let (before_the_state, _) = back.split_once("&state=").unwrap();

    for forged in [
        format!("{before_the_state}&state=guessed"),
        before_the_state.to_owned(),
        format!("{back}&state=guessed"),
        beside(&back, "/signed-in"),
    ] {
        assert!(open(&forged, A_PERSON).await.starts_with("HTTP/1.1 403"));
    }

    a_person_opens(&back).await;

    assert!(finish(sign_in).await.is_ok());
}

#[tokio::test]
async fn an_answer_counts_once() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let first = open(&back, A_PERSON).await;
    let second = open(&back, A_PERSON).await;

    assert!(first.starts_with("HTTP/1.1 303"));
    assert!(second.starts_with("HTTP/1.1 410"));
    assert!(finish(sign_in).await.is_ok());
    assert!(TcpStream::connect(taken_apart(&back).0).await.is_err());
}

#[tokio::test]
async fn an_answer_that_comes_too_late_finds_nobody() {
    let access = PretendAccess::start().await;
    let lasts = Duration::from_millis(100);

    let sign_in = SignIn::start(access.address(), WayBack::Loopback, lasts).unwrap();
    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let ended = finish(sign_in).await;

    assert!(matches!(
        ended,
        Err(LinkError::Cloudflare(CloudflareError::NobodyCame(waited))) if waited == lasts
    ));
    assert!(TcpStream::connect(taken_apart(&back).0).await.is_err());
}

#[tokio::test]
async fn an_answer_from_elsewhere_than_a_page_a_person_opened_is_refused() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let (authority, target) = taken_apart(&back);
    let port = authority.split_once(':').unwrap().1;

    for refused in [
        open(&back, A_PAGES_SCRIPT).await,
        open(&back, A_PAGES_FRAME).await,
        say(authority, &format!("GET {target} HTTP/1.1\r\n\r\n")).await,
        say(
            authority,
            &format!("GET {target} HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"),
        )
        .await,
        say(
            authority,
            &format!("POST {target} HTTP/1.1\r\nHost: {authority}\r\n\r\n"),
        )
        .await,
    ] {
        assert!(refused.starts_with("HTTP/1.1 403"), "{refused}");
    }

    a_person_opens(&back).await;

    assert!(finish(sign_in).await.is_ok());
}

#[tokio::test]
async fn whoever_does_not_let_tiller_in_is_told_so() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let refused = back.replace("code=code-0", "error=access_denied");

    open(&refused, A_PERSON).await;

    assert!(matches!(
        finish(sign_in).await,
        Err(LinkError::Cloudflare(CloudflareError::NotOnTheList))
    ));
}

#[tokio::test]
async fn nobody_signs_in_over_an_address_others_can_read_along() {
    let sign_in = SignIn::start(
        "http://voron.local".parse().unwrap(),
        WayBack::Loopback,
        SignIn::LASTS,
    )
    .unwrap();

    assert_eq!(sign_in.page().await, None);
    assert!(matches!(
        finish(sign_in).await,
        Err(LinkError::Cloudflare(CloudflareError::Unprotected))
    ));
}

#[tokio::test]
async fn a_sign_in_that_is_dropped_waits_for_no_browser() {
    let access = PretendAccess::start().await;
    let sign_in = access.sign_in();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let is_open = async || TcpStream::connect(taken_apart(&back).0).await.is_ok();

    assert!(is_open().await);

    drop(sign_in);

    timeout(PATIENCE, async {
        while is_open().await {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn an_apps_own_link_grants_a_pass_and_refuses_wrong_or_second_callbacks() {
    let access = PretendAccess::start().await;
    let app_link = "tiller.phone://signed-in";

    let sign_in = access.sign_in_by_app_link(app_link);

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);
    let (before_the_state, _) = back.split_once("&state=").unwrap();

    assert!(back.starts_with(app_link));
    assert_eq!(
        sign_in.answer(&format!("{before_the_state}&state=wrong")),
        Err(CloudflareError::AnotherSignIn)
    );
    assert_eq!(
        sign_in.answer(&back.replace(app_link, "other.app://signed-in")),
        Err(CloudflareError::AnotherSignIn)
    );

    sign_in.answer(&back).unwrap();

    assert_eq!(sign_in.answer(&back), Err(CloudflareError::AlreadyAnswered));

    let pass = finish(sign_in).await.unwrap();
    let token = access.set(|state| state.good_token.clone());

    assert_eq!(pass.token().reveal(), token);
    assert!(pass.is_renewable());
}

#[tokio::test]
async fn an_apps_callback_that_arrives_too_late_is_refused() {
    let access = PretendAccess::start().await;
    let lasts = Duration::from_millis(80);
    let app_link = "tiller.phone://signed-in";

    let sign_in = SignIn::start(
        access.address(),
        WayBack::AppLink(app_link.to_owned()),
        lasts,
    )
    .unwrap();

    let page = sign_in.page().await.unwrap();
    let back = access.somebody_signs_in(&page);

    timeout(PATIENCE, async {
        while sign_in.answer("not-the-right-link") != Err(CloudflareError::NobodyCame(lasts)) {
            sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .unwrap();

    assert_eq!(
        sign_in.answer(&back),
        Err(CloudflareError::NobodyCame(lasts))
    );

    assert!(matches!(
        finish(sign_in).await,
        Err(LinkError::Cloudflare(CloudflareError::NobodyCame(waited))) if waited == lasts
    ));
}

#[tokio::test]
async fn an_unusable_app_link_is_refused_with_its_own_error() {
    let access = PretendAccess::start().await;

    for unusable in [
        "",
        "not-a-link",
        "http://example.com/signed-in",
        "tiller.phone://signed-in?extra=1",
        "tiller.phone://signed-in#frag",
    ] {
        let sign_in = access.sign_in_by_app_link(unusable);

        assert_eq!(sign_in.page().await, None, "{unusable:?}");
        assert!(
            matches!(
                finish(sign_in).await,
                Err(LinkError::Cloudflare(CloudflareError::UnfitAppLink))
            ),
            "{unusable:?}"
        );
    }
}

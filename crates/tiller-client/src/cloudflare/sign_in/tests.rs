use serde_json::Value;

use super::*;
use crate::GoodFor;

const NOW: Duration = Duration::from_hours(500_000);
const HOUR: Duration = Duration::from_hours(1);
const BACK: &str = "http://127.0.0.1:41234/cloudflare";

fn entrance() -> Entrance {
    let metadata = json!({
        "issuer": "https://workshop.cloudflareaccess.com",
        "authorization_endpoint": "https://workshop.cloudflareaccess.com/authorize?app=1",
        "token_endpoint": "https://workshop.cloudflareaccess.com/token",
        "registration_endpoint": "https://workshop.cloudflareaccess.com/register",
        "code_challenge_methods_supported": ["S256"]
    });

    Entrance::read(200, metadata.to_string().as_bytes()).unwrap()
}

fn errand() -> Errand {
    Errand::new(
        entrance(),
        "client-1".to_owned(),
        "https://printer.example.com".to_owned(),
        BACK.to_owned(),
        [[1; 32], [2; 32]],
    )
}

fn pass(granted: &Value) -> Result<CloudflarePass, CloudflareError> {
    errand().granted(200, granted.to_string().as_bytes(), NOW)
}

fn read_back(form: &str, name: &str) -> String {
    parse(form.as_bytes())
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .unwrap()
}

#[test]
fn the_page_carries_a_proof_that_only_the_app_can_complete() {
    let errand = errand();

    let page = errand.page();
    let (start, query) = page.split_once('&').unwrap();
    let exchange = errand.exchange(&Secret::new("code-1"));
    let verifier = read_back(&exchange.body, "code_verifier");

    assert_eq!(
        start,
        "https://workshop.cloudflareaccess.com/authorize?app=1"
    );
    assert_eq!(read_back(query, "redirect_uri"), BACK);
    assert_eq!(read_back(query, "resource"), "https://printer.example.com");
    assert_eq!(read_back(query, "code_challenge_method"), "S256");
    assert_eq!(
        read_back(query, "code_challenge"),
        BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier))
    );
    assert!(!page.contains(&verifier));
    assert_eq!(read_back(&exchange.body, "redirect_uri"), BACK);
}

#[test]
fn only_an_answer_to_this_very_sign_in_counts() {
    let errand = errand();
    let ours = read_back(&errand.page(), "state");

    let answers = [
        (String::new(), CloudflareError::AnotherSignIn),
        ("code=c".to_owned(), CloudflareError::AnotherSignIn),
        ("code=c&state=".to_owned(), CloudflareError::AnotherSignIn),
        (
            "code=c&state=guess".to_owned(),
            CloudflareError::AnotherSignIn,
        ),
        (
            format!("code=c&state={ours}&state={ours}"),
            CloudflareError::AnotherSignIn,
        ),
        (
            "error=access_denied&state=guess".to_owned(),
            CloudflareError::AnotherSignIn,
        ),
        (
            format!("code=c&state={ours}&iss=https://evil.example"),
            CloudflareError::AnotherIssuer,
        ),
        (format!("state={ours}"), CloudflareError::Unreadable),
        (format!("code=&state={ours}"), CloudflareError::Unreadable),
        (
            format!("error=access_denied&state={ours}"),
            CloudflareError::NotOnTheList,
        ),
        (
            format!("error=server_error&error_description=Try+later&state={ours}"),
            CloudflareError::Refused {
                words: "Try later".to_owned(),
            },
        ),
    ];

    for (query, problem) in answers {
        assert_eq!(
            errand.is_answered_by(&query).err(),
            Some(problem),
            "{query}"
        );
    }

    let code = errand
        .is_answered_by(&format!(
            "code=c%2F1&state={ours}&iss=https://workshop.cloudflareaccess.com"
        ))
        .unwrap();

    assert_eq!(code.reveal(), "c/1");
}

#[test]
fn an_apps_own_link_has_to_match_before_its_query_counts() {
    let app_link = "tiller.phone://signed-in";
    let errand = Errand::new(
        entrance(),
        "client-1".to_owned(),
        "https://printer.example.com".to_owned(),
        app_link.to_owned(),
        [[1; 32], [2; 32]],
    );
    let ours = read_back(&errand.page(), "state");

    for wrong in [
        app_link.to_owned(),
        format!("other.app://signed-in?code=c&state={ours}"),
        format!("{app_link}/extra?code=c&state={ours}"),
        format!("{app_link}?code=c&state=guess"),
    ] {
        assert_eq!(
            errand.is_answered_by_link(&wrong).err(),
            Some(CloudflareError::AnotherSignIn),
            "{wrong}"
        );
    }

    let code = errand
        .is_answered_by_link(&format!("{app_link}?code=c%2F1&state={ours}#fragment"))
        .unwrap();

    assert_eq!(code.reveal(), "c/1");
}

#[test]
fn a_pass_is_renewed_before_it_ends_and_keeps_what_the_answer_leaves_out() {
    let first = pass(&json!({
        "access_token": "oauth:one", "token_type": "Bearer", "expires_in": 3600,
        "refresh_token": "again-1"
    }))
    .unwrap();

    assert_eq!(first.good_for(NOW), GoodFor::Now);
    assert_eq!(first.good_for(NOW + HOUR), GoodFor::Renewing);
    assert_eq!(first.warning(NOW + HOUR), None);

    let (endpoint, post) = first.renewal().unwrap();

    assert_eq!(endpoint, "https://workshop.cloudflareaccess.com/token");
    assert_eq!(read_back(&post.body, "refresh_token"), "again-1");
    assert_eq!(read_back(&post.body, "client_id"), "client-1");

    let answer = json!({"access_token": "oauth:two", "token_type": "bearer", "expires_in": 60});
    let second = first
        .renewed(200, answer.to_string().as_bytes(), NOW + HOUR)
        .unwrap();

    assert_eq!(second.token().reveal(), "oauth:two");
    assert_eq!(
        read_back(&second.renewal().unwrap().1.body, "refresh_token"),
        "again-1"
    );
}

#[test]
fn a_pass_that_cannot_be_renewed_says_when_it_ends_and_is_then_good_for_nothing() {
    let pass = pass(&json!({
        "access_token": "oauth:one", "token_type": "Bearer", "expires_in": 3600
    }))
    .unwrap();

    assert_eq!(pass.warning(NOW), None);
    assert_eq!(
        pass.warning(NOW + Duration::from_mins(50)).unwrap(),
        "The sign-in at Cloudflare ends in 10 min."
    );
    assert_eq!(pass.good_for(NOW + Duration::from_secs(3590)), GoodFor::Now);
    assert_eq!(pass.good_for(NOW + HOUR), GoodFor::Nothing);
    assert!(pass.renewal().is_none());
}

#[test]
fn a_kept_pass_comes_back_whole_and_no_secret_is_ever_printed() {
    let pass = pass(&json!({
        "access_token": "oauth:hunter2", "token_type": "Bearer", "expires_in": 3600,
        "refresh_token": "hunter2-again"
    }))
    .unwrap();

    let kept = pass.to_be_kept().unwrap();
    let back = CloudflarePass::from_what_was_kept(&kept).unwrap();

    assert_eq!(back.to_be_kept().unwrap(), kept);

    let printed = format!(
        "{pass:?} {:?} {:?} {:?}",
        errand(),
        errand().exchange(&Secret::new("hunter2")),
        pass.renewal()
    );

    assert!(!printed.contains("hunter2"));
}

#[test]
fn what_cannot_be_sent_as_a_token_is_no_token() {
    for (token, kind) in [
        ("", "Bearer"),
        ("a b", "Bearer"),
        ("a\r\nb", "Bearer"),
        ("a", "mac"),
    ] {
        let answered = pass(&json!({"access_token": token, "token_type": kind}));

        assert_eq!(
            answered.err(),
            Some(CloudflareError::Unreadable),
            "{token:?}"
        );
    }
}

#[test]
fn each_refusal_says_what_the_owner_can_do() {
    let page_of_the_website = Entrance::read(200, b"<!doctype html>");
    let refused = Entrance::registered(
        400,
        br#"{"error":"invalid_redirect_uri","error_description":"Loopback is not allowed"}"#,
    );

    assert_eq!(page_of_the_website, Err(CloudflareError::NotOffered));
    assert_eq!(Entrance::read(404, b"{}"), Err(CloudflareError::NotOffered));
    assert_eq!(
        refused.unwrap_err().to_string(),
        "Cloudflare does not take this app, which has to be allowed for loopback clients: Loopback \
         is not allowed"
    );
}

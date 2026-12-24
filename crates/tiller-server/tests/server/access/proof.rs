use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::json;
use tiller_config::Config;
use tiller_protocol::calls::access::{PrinterProof, ProveIdentity};
use tiller_server::Limits;

use super::bench::{KEY, Printer};

const METHOD: &str = "tiller.access.prove_identity";

#[tokio::test]
async fn a_stranger_gets_a_printer_proof_even_where_logins_are_forced() {
    let mut config = Config::default();

    config.access.force_logins = true;

    let printer = Printer::start(config, Limits::default()).await;

    printer.create("ada").await;

    let mut stranger = printer.connect().await;
    let params = json!({"challenge":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"});

    assert!(stranger.ask("server.info", json!({})).await.is_err());

    let reply = stranger.ask(METHOD, params.clone()).await.unwrap();
    let proof: PrinterProof = serde_json::from_value(reply.clone()).unwrap();
    let public = BASE64_URL_SAFE_NO_PAD.decode(&proof.public_key).unwrap();
    let key = VerifyingKey::from_bytes(&public.try_into().unwrap()).unwrap();
    let bytes = BASE64_URL_SAFE_NO_PAD.decode(&proof.signature).unwrap();
    let signature = Signature::from_slice(&bytes).unwrap();
    let message = [b"tiller printer proof v1\0".as_slice(), &[0; 32]].concat();

    assert_eq!(
        reply,
        json!({"public_key":proof.public_key, "signature":proof.signature})
    );
    assert!(key.verify_strict(&message, &signature).is_ok());
    assert!(key.verify_strict(&[0; 32], &signature).is_err());
    assert!(
        key.verify_strict(&ProveIdentity::new([1; 32]).message().unwrap(), &signature)
            .is_err()
    );
    assert!(stranger.ask("server.info", json!({})).await.is_err());

    let (status, answer) = printer
        .ask("POST /tiller/access/prove_identity", &[], params)
        .await;
    let listed = printer
        .with_key("GET /server/database/list", json!({}))
        .await;

    assert_eq!(status, 200);
    assert_eq!(answer["result"], reply);
    assert_eq!(listed["namespaces"], json!([]));

    for method in ["GET", "POST", "DELETE"] {
        let path =
            format!("{method} /server/database/item?namespace=tiller_identity&key=seed&value=x");

        assert_eq!(printer.send(&path, &[("x-api-key", KEY)], "").await.0, 403);
    }
}

#[tokio::test]
async fn bad_challenges_make_no_key_and_proofs_are_limited_separately_from_logins() {
    let printer = Printer::start(
        Config::default(),
        Limits {
            proofs_per_address: 0,
            ..Limits::default()
        },
    )
    .await;
    let mut stranger = printer.connect().await;

    assert_eq!(
        stranger.ask(METHOD, json!({})).await,
        Err((400, "No data for argument: challenge".to_owned()))
    );

    for bad in [
        String::new(),
        "x".repeat(42),
        "!".repeat(43),
        "A".repeat(44),
    ] {
        assert_eq!(
            stranger.ask(METHOD, json!({"challenge":bad})).await,
            Err((
                400,
                "Invalid challenge, expected 32 bytes in unpadded base64url".to_owned()
            ))
        );
    }

    assert!(
        printer
            .app
            .store()
            .read(|store| Ok(store.printer_seed()?.is_none()))
            .await
            .unwrap()
    );

    let params = json!(ProveIdentity::new([42; 32]));

    assert_eq!(stranger.ask(METHOD, params).await.unwrap_err().0, 429);

    stranger.ask("access.info", json!({})).await.unwrap();
}

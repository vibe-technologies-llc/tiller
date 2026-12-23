use serde_json::json;

use crate::printer::bench::Bench;

#[tokio::test]
async fn there_are_no_announcements_and_none_are_fetched() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let nothing = json!({"entries": [], "feeds": []});

    let (code, words) = client
        .ask("server.announcements.update", json!({}))
        .await
        .unwrap_err();

    assert_eq!(
        client
            .ask(
                "server.announcements.list",
                json!({"include_dismissed": false})
            )
            .await,
        Ok(nothing.clone())
    );
    assert_eq!(
        bench
            .get("/server/announcements/list?include_dismissed=false")
            .await,
        (200, json!({"result": nothing}))
    );
    assert_eq!(code, 501);
    assert!(words.starts_with("announcements are not fetched"));
    assert_eq!(
        client
            .ask(
                "server.announcements.update",
                json!({"subscriptions": ["klipper"]})
            )
            .await,
        Err((400, "No subscription for klipper".to_owned()))
    );
    assert_eq!(
        client
            .ask(
                "server.announcements.dismiss",
                json!({"entry_id": "example/issue/1", "wake_time": 600})
            )
            .await,
        Err((400, "No key matching entry id: example/issue/1".to_owned()))
    );
}

#[tokio::test]
async fn a_feed_is_kept_where_moonraker_keeps_it_until_it_is_removed() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let feed = "/server/announcements/feed";

    assert_eq!(
        client
            .ask("server.announcements.post_feed", json!({"name": "My_Feed"}))
            .await,
        Ok(json!({"feed": "my_feed", "action": "added"}))
    );
    assert_eq!(
        bench.post(feed, &json!({"name": "my_feed"})).await,
        (
            200,
            json!({"result": {"feed": "my_feed", "action": "skipped"}})
        )
    );
    assert_eq!(
        bench.get("/server/announcements/feeds").await,
        (200, json!({"result": {"feeds": ["my_feed"]}}))
    );
    assert_eq!(
        client
            .ask(
                "server.database.get_item",
                json!({"namespace": "moonraker", "key": "announcements.stored_feeds"})
            )
            .await
            .unwrap()["value"],
        json!(["my_feed"])
    );
    assert_eq!(
        bench.delete(&format!("{feed}?name=my_feed")).await,
        (
            200,
            json!({"result": {"feed": "my_feed", "action": "removed"}})
        )
    );
    assert_eq!(
        client
            .ask(
                "server.announcements.delete_feed",
                json!({"name": "my_feed"})
            )
            .await,
        Err((400, "Feed 'my_feed' not stored".to_owned()))
    );
}

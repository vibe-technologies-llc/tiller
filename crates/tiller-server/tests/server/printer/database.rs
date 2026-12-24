use std::{collections::BTreeSet, ffi::OsString, fs, os::unix::fs::symlink, path::Path};

use serde_json::{Value, json};
use tiller_protocol::objects::JobState;
use tiller_server::Limits;
use tiller_sim::Arrival;
use tiller_store::{Bounds, KeyPath, Namespace};

use crate::printer::bench::{Bench, Client};

const LIST: &str = "server.database.list";
const GET: &str = "server.database.get_item";
const POST: &str = "server.database.post_item";
const DELETE: &str = "server.database.delete_item";
const COMPACT: &str = "server.database.compact";
const BACK_UP: &str = "server.database.post_backup";
const DELETE_BACKUP: &str = "server.database.delete_backup";
const RESTORE: &str = "server.database.restore";
const SETTINGS_CHANGED: &str = "notify_tiller_settings_changed";

async fn put(client: &mut Client, namespace: &str, key: Value, value: Value) {
    let item = json!({"namespace": namespace, "key": key, "value": value});

    assert_eq!(client.ask(POST, item.clone()).await, Ok(item));
}

async fn whole(client: &mut Client, namespace: &str) -> Value {
    client
        .ask(GET, json!({"namespace": namespace}))
        .await
        .unwrap()["value"]
        .take()
}

fn fields_of(value: &Value) -> BTreeSet<&str> {
    value
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

fn files_in(folder: &Path) -> BTreeSet<OsString> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

fn message_of(answer: &Value) -> &str {
    answer["error"]["message"].as_str().unwrap()
}

async fn is_told_of(client: &mut Client, namespace: &str) {
    assert_eq!(
        client.hears(SETTINGS_CHANGED).await,
        json!([{"namespace": namespace}])
    );
}

#[tokio::test]
async fn clients_hear_of_a_write_into_what_the_apps_keep_and_of_no_other() {
    let bench = Bench::ready().await;
    let mut writer = bench.connect().await;
    let mut other = bench.connect().await;
    let theme = json!({"namespace": "tiller_settings", "key": "theme"});

    other.ask("server.info", json!({})).await.unwrap();
    put(&mut writer, "mainsail", json!("theme"), json!("dark")).await;
    put(
        &mut writer,
        "tiller_settings",
        json!("theme"),
        json!("nord"),
    )
    .await;

    is_told_of(&mut other, "tiller_settings").await;
    is_told_of(&mut writer, "tiller_settings").await;

    put(&mut writer, "tiller_prices", json!("filament"), json!({})).await;

    is_told_of(&mut other, "tiller_prices").await;

    writer.ask(DELETE, theme.clone()).await.unwrap();

    is_told_of(&mut other, "tiller_settings").await;

    writer.ask(DELETE, theme).await.unwrap_err();
    put(&mut writer, "tiller_prices", json!("filament"), json!({})).await;

    is_told_of(&mut other, "tiller_prices").await;
}

#[tokio::test]
async fn clients_hear_of_what_a_restore_brought_back_before_they_are_hung_up_on() {
    let bench = Bench::ready().await;
    let mut writer = bench.connect().await;
    let backup = json!({"filename": "as_it_was"});

    put(
        &mut writer,
        "tiller_settings",
        json!("theme"),
        json!("nord"),
    )
    .await;
    writer.ask(BACK_UP, backup.clone()).await.unwrap();

    let mut other = bench.connect().await;

    other.ask("server.info", json!({})).await.unwrap();
    writer.ask(RESTORE, backup).await.unwrap();

    is_told_of(&mut other, "tiller_settings").await;
    is_told_of(&mut other, "tiller_prices").await;
}

#[tokio::test]
async fn the_documented_calls_work_over_http() {
    let bench = Bench::ready().await;
    let item = "/server/database/item?namespace=test&key=settings.some_count";
    let some_count = json!({
        "result": {"namespace": "test", "key": "settings.some_count", "value": 9001}
    });

    let posted = bench
        .post(
            "/server/database/item",
            &json!({"namespace": "test", "key": "settings.some_count", "value": 9001}),
        )
        .await;

    assert_eq!(posted, (200, some_count.clone()));
    assert_eq!(bench.get(item).await, (200, some_count.clone()));
    assert_eq!(
        bench.get("/server/database/item?namespace=test").await,
        (
            200,
            json!({"result": {
                "namespace": "test",
                "key": null,
                "value": {"settings": {"some_count": 9001}}
            }})
        )
    );
    assert_eq!(
        bench.get("/server/database/list").await,
        (
            200,
            json!({"result": {"namespaces": ["test"], "backups": []}})
        )
    );

    let made = bench
        .post(
            "/server/database/backup",
            &json!({"filename": "sql-db-backup.db"}),
        )
        .await;
    let path = bench.data("backup/database/sql-db-backup.db");
    let at_the_path = json!({"result": {"backup_path": path}});

    assert_eq!(made, (200, at_the_path.clone()));
    assert!(path.is_file());

    assert_eq!(bench.delete(item).await, (200, some_count.clone()));
    assert_eq!(bench.get(item).await.0, 404);

    let restored = bench
        .post(
            "/server/database/restore",
            &json!({"filename": "sql-db-backup.db"}),
        )
        .await;

    assert_eq!(
        restored,
        (
            200,
            json!({"result": {
                "restored_tables": [
                    "items",
                    "gcode_files",
                    "gcode_checks",
                    "imported_items",
                    "lights",
                    "jobs",
                    "job_details",
                    "job_totals",
                    "last_job",
                    "newest_job_of_file",
                    "imported_jobs",
                    "imported_totals",
                    "users",
                    "access"
                ],
                "restored_namespaces": ["test"]
            }})
        )
    );
    assert_eq!(bench.get(item).await, (200, some_count));

    let (status, compacted) = bench.post("/server/database/compact", &json!({})).await;

    assert_eq!(status, 200);
    assert_eq!(
        fields_of(&compacted["result"]),
        BTreeSet::from(["previous_size", "new_size"])
    );
    assert!(compacted["result"]["new_size"].as_u64().unwrap() > 0);

    let deleted = bench
        .delete("/server/database/backup?filename=sql-db-backup.db")
        .await;

    assert_eq!(deleted, (200, at_the_path));
    assert!(!path.exists());
    assert_eq!(
        bench
            .delete("/server/database/backup?filename=sql-db-backup.db")
            .await
            .0,
        404
    );
}

#[tokio::test]
async fn a_value_in_the_query_takes_its_type_from_the_hint() {
    let bench = Bench::ready().await;

    for (pair, stored) in [
        ("value:int=100", json!(100)),
        ("value:json=%7B%22a%22%3A%5B1%5D%7D", json!({"a": [1]})),
        ("value=100", json!("100")),
    ] {
        let target = format!("/server/database/item?namespace=test&key=a&{pair}");
        let (status, answer) = bench.post(&target, &json!({})).await;

        assert_eq!(status, 200, "{answer}");
        assert_eq!(answer["result"]["value"], stored);
    }
}

#[tokio::test]
async fn a_key_is_a_dotted_text_or_a_list_and_comes_back_as_it_was_sent() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(
        &mut client,
        "app",
        json!("settings.console"),
        json!({"a": 1}),
    )
    .await;
    put(
        &mut client,
        "app",
        json!(["settings", "console", "b.c"]),
        json!(null),
    )
    .await;
    put(
        &mut client,
        "app",
        json!(["benchy.gcode"]),
        json!([1.5, true]),
    )
    .await;

    assert_eq!(
        whole(&mut client, "app").await,
        json!({
            "settings": {"console": {"a": 1, "b.c": null}},
            "benchy.gcode": [1.5, true]
        })
    );
    assert_eq!(
        client
            .ask(GET, json!({"namespace": "app", "key": ["benchy.gcode"]}))
            .await,
        Ok(json!({"namespace": "app", "key": ["benchy.gcode"], "value": [1.5, true]}))
    );
    assert_eq!(
        client
            .ask(
                DELETE,
                json!({"namespace": "app", "key": ["settings", "console", "a"]})
            )
            .await,
        Ok(json!({"namespace": "app", "key": ["settings", "console", "a"], "value": 1}))
    );
}

async fn refuses(client: &mut Client, method: &str, params: Value, code: i64, words: &str) {
    let (found, message) = client.ask(method, params.clone()).await.unwrap_err();

    assert_eq!(found, code, "{method} {params} {message}");
    assert!(message.starts_with(words), "{method} {params} {message}");
}

#[tokio::test]
async fn what_is_missing_is_named_in_moonrakers_words() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(&mut client, "app", json!("plain"), json!(5)).await;
    put(&mut client, "app", json!("a.b"), json!(5)).await;

    for (method, params, code, words) in [
        (
            GET,
            json!({"namespace": "none"}),
            -32601,
            "Namespace none not found",
        ),
        (
            GET,
            json!({"namespace": "app", "key": "a.c"}),
            -32601,
            "Key 'a.c' in namespace 'app' not found",
        ),
        (
            DELETE,
            json!({"namespace": "app", "key": "plain.x"}),
            -32601,
            "Key 'plain.x' in namespace 'app' not found",
        ),
        (
            DELETE_BACKUP,
            json!({"filename": "none.db"}),
            -32601,
            "Backup file none.db does not exist",
        ),
        (
            RESTORE,
            json!({"filename": "none.db"}),
            400,
            "Restoration File none.db does not exist",
        ),
    ] {
        refuses(&mut client, method, params, code, words).await;
    }
}

#[tokio::test]
async fn a_malformed_item_is_refused_and_changes_nothing() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(&mut client, "app", json!("a.b"), json!(5)).await;

    for (key, words) in [
        (json!("a.b.c"), "Item at key 'a.b' in namespace 'app'"),
        (json!("a..b"), "Invalid Key Format: 'a..b'"),
        (json!([]), "Invalid Key Format"),
        (json!(5), "Value for argument 'key' is an invalid type"),
        (
            json!(["a", 5]),
            "Value for argument 'key' is an invalid type",
        ),
        (json!(null), "Value for argument 'key' is an invalid type"),
    ] {
        let item = json!({"namespace": "app", "key": key, "value": 1});

        refuses(&mut client, POST, item, 400, words).await;
    }

    for (params, words) in [
        (
            json!({"namespace": "app", "value": 1}),
            "No data for argument: key",
        ),
        (
            json!({"namespace": "app", "key": "a"}),
            "No data for argument: value",
        ),
        (
            json!({"key": "a", "value": 1}),
            "No data for argument: namespace",
        ),
        (
            json!({"namespace": "", "key": "a", "value": 1}),
            "a namespace needs a name",
        ),
    ] {
        refuses(&mut client, POST, params, 400, words).await;
    }

    assert_eq!(whole(&mut client, "app").await, json!({"a": {"b": 5}}));
}

#[tokio::test]
async fn protected_namespaces_are_only_read_and_forbidden_ones_not_even_seen() {
    let bench = Bench::start_with_store(|store| {
        for namespace in [
            "moonraker",
            "tiller",
            "database",
            "authorized_users",
            "mainsail",
        ] {
            store
                .insert(
                    &Namespace::parse(namespace).unwrap(),
                    &KeyPath::dotted("secret").unwrap(),
                    &json!(namespace),
                )
                .unwrap();
        }
    })
    .await;
    let mut client = bench.connect().await;

    for namespace in ["moonraker", "tiller"] {
        let forbidden = Err((
            403,
            format!("Write access to namespace '{namespace}' is forbidden"),
        ));

        for (method, params) in [
            (
                POST,
                json!({"namespace": namespace, "key": "secret", "value": 1}),
            ),
            (DELETE, json!({"namespace": namespace, "key": "secret"})),
        ] {
            assert_eq!(client.ask(method, params).await, forbidden);
        }

        assert_eq!(
            whole(&mut client, namespace).await,
            json!({"secret": namespace})
        );
    }

    for namespace in ["database", "authorized_users", "simplyprint"] {
        let forbidden = Err((
            403,
            format!("Read/Write access to namespace '{namespace}' is forbidden"),
        ));

        for (method, params) in [
            (GET, json!({"namespace": namespace})),
            (GET, json!({"namespace": namespace, "key": "secret"})),
            (
                POST,
                json!({"namespace": namespace, "key": "secret", "value": 1}),
            ),
            (DELETE, json!({"namespace": namespace, "key": "secret"})),
        ] {
            assert_eq!(client.ask(method, params).await, forbidden);
        }
    }

    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["namespaces"],
        json!(["mainsail", "moonraker", "tiller"])
    );
    assert_eq!(
        bench
            .get("/server/database/item?namespace=database")
            .await
            .0,
        403
    );
}

#[tokio::test]
async fn writes_land_in_the_order_they_were_sent() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut last = 0;

    for turn in 0..300 {
        last = client
            .call(
                POST,
                json!({"namespace": "app", "key": "slider.at", "value": turn}),
            )
            .await;
    }

    let read = client
        .call(GET, json!({"namespace": "app", "key": "slider.at"}))
        .await;

    client.reply_to(last).await.unwrap();

    assert_eq!(client.reply_to(read).await.unwrap()["value"], 299);
}

#[tokio::test]
async fn clients_writing_to_one_record_keep_each_others_fields() {
    let bench = Bench::ready().await;

    let writing = (0..6).map(|writer| {
        let bench = &bench;

        async move {
            let mut client = bench.connect().await;

            for turn in 0..15 {
                put(
                    &mut client,
                    "app",
                    json!(format!("shared.w{writer}t{turn}")),
                    json!(turn),
                )
                .await;
            }
        }
    });

    futures_util::future::join_all(writing).await;

    let mut client = bench.connect().await;

    assert_eq!(
        fields_of(&whole(&mut client, "app").await["shared"]).len(),
        90
    );
}

#[tokio::test]
async fn a_backup_is_named_by_nothing_but_a_file_name() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let long = "a".repeat(5000);
    let secret = bench.data("secret.db");

    put(&mut client, "app", json!("a"), json!(1)).await;
    client
        .ask(BACK_UP, json!({"filename": "good.db"}))
        .await
        .unwrap();
    fs::copy(bench.data("backup/database/good.db"), &secret).unwrap();
    symlink(&secret, bench.data("backup/database/link.db")).unwrap();

    let before = fs::read(&secret).unwrap();

    for name in [
        "../x",
        "../../secret.db",
        "/tmp/x",
        "a/b",
        "..\\x",
        "x\0.db",
        "x\n.db",
        "",
        ".",
        "..",
        ".hidden",
        &long,
    ] {
        for method in [BACK_UP, DELETE_BACKUP, RESTORE] {
            let (code, message) = client
                .ask(method, json!({"filename": name}))
                .await
                .unwrap_err();

            assert_eq!(code, 400, "{method} {name:?} {message}");
            assert!(message.len() < 200, "{method}");
        }
    }

    for method in [DELETE_BACKUP, RESTORE] {
        assert!(
            client
                .ask(method, json!({"filename": "link.db"}))
                .await
                .is_err()
        );
    }

    assert_eq!(
        client.ask(LIST, json!({})).await.unwrap()["backups"],
        json!(["good.db"])
    );
    assert_eq!(fs::read(&secret).unwrap(), before);
    assert_eq!(whole(&mut client, "app").await, json!({"a": 1}));
}

#[tokio::test]
async fn a_backup_without_a_name_is_given_one() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let made = client.ask(BACK_UP, json!({})).await.unwrap();
    let listed = client.ask(LIST, json!({})).await.unwrap();
    let name = listed["backups"][0].as_str().unwrap();

    assert_eq!(listed["backups"].as_array().unwrap().len(), 1);
    assert!(name.starts_with("sqldb-backup-"), "{name}");
    assert_eq!(
        made["backup_path"],
        json!(bench.data("backup/database").join(name))
    );
}

#[tokio::test]
async fn a_file_that_is_no_backup_is_refused_and_changes_nothing() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(&mut client, "app", json!("a"), json!(1)).await;
    client
        .ask(BACK_UP, json!({"filename": "good.db"}))
        .await
        .unwrap();
    fs::write(
        bench.data("backup/database/moonraker.db"),
        "SQLite format 3\0",
    )
    .unwrap();

    assert_eq!(
        client
            .ask(RESTORE, json!({"filename": "moonraker.db"}))
            .await,
        Err((
            400,
            "moonraker.db is damaged or was not made by tiller".to_owned()
        ))
    );
    assert_eq!(whole(&mut client, "app").await, json!({"a": 1}));
}

async fn settings_read_on_opening(bench: &Bench) -> (Client, Value) {
    let mut client = bench.connect().await;

    let settings = whole(&mut client, "app").await;

    (client, settings)
}

#[tokio::test]
async fn a_restore_has_every_client_connect_and_read_again() {
    let bench = Bench::ready().await;
    let (mut asking, _) = {
        let mut client = bench.connect().await;

        put(&mut client, "app", json!("theme"), json!("old")).await;
        settings_read_on_opening(&bench).await
    };

    asking
        .ask(BACK_UP, json!({"filename": "one.db"}))
        .await
        .unwrap();
    put(&mut asking, "app", json!("theme"), json!("new")).await;

    let (mut other, before) = settings_read_on_opening(&bench).await;
    let mut bridge = bench.connect_to("/klippysocket").await.unwrap();

    asking
        .ask(RESTORE, json!({"filename": "one.db"}))
        .await
        .unwrap();

    assert_eq!(before, json!({"theme": "new"}));
    assert_eq!(asking.next_frame().await, None);

    is_told_of(&mut other, "tiller_settings").await;
    is_told_of(&mut other, "tiller_prices").await;

    assert_eq!(other.next_frame().await, None);

    let (mut again, after) = settings_read_on_opening(&bench).await;

    assert_eq!(after, json!({"theme": "old"}));

    bridge
        .send(&json!({"id": 1, "method": "info", "params": {}}))
        .await;

    assert_eq!(bridge.receive().await["id"], 1);

    let (status, _) = bench
        .post("/server/database/restore", &json!({"filename": "one.db"}))
        .await;

    assert_eq!(status, 200);

    is_told_of(&mut again, "tiller_settings").await;
    is_told_of(&mut again, "tiller_prices").await;

    assert_eq!(again.next_frame().await, None);
}

#[tokio::test]
async fn a_restore_that_was_refused_leaves_every_client_where_it_is() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    let refused = client.ask(RESTORE, json!({"filename": "none.db"})).await;

    assert!(refused.is_err());
    assert!(client.ask(LIST, json!({})).await.is_ok());
}

#[tokio::test]
async fn hostile_names_are_only_data() {
    let bench = Bench::ready().await;
    let files_before = files_in(&bench.data(""));
    let mut client = bench.connect().await;
    let names = ["../x", "a\0b", "/etc/passwd", "..", " "];

    for name in names {
        put(&mut client, name, json!([name]), json!(name)).await;
    }

    for name in names {
        let mut expected = serde_json::Map::new();

        expected.insert(name.to_owned(), json!(name));

        assert_eq!(whole(&mut client, name).await, Value::Object(expected));
    }

    let long = "a".repeat(100_000);

    for params in [
        json!({"namespace": long, "key": "a", "value": 1}),
        json!({"namespace": "app", "key": long, "value": 1}),
        json!({"namespace": "app", "key": vec!["a"; 100_000], "value": 1}),
        json!({"namespace": "app", "key": vec![""; 100_000], "value": 1}),
        json!({"namespace": "app", "key": vec!["a"; 2000], "value": 1}),
    ] {
        let (code, message) = client.ask(POST, params).await.unwrap_err();

        assert_eq!(code, 400, "{message}");
        assert!(message.len() < 200);
    }

    assert_eq!(files_in(&bench.data("")), files_before);
}

#[tokio::test]
async fn values_and_namespaces_are_bounded() {
    let limits = Limits {
        store: Bounds {
            record_bytes: 100,
            namespaces: 2,
        },
        ..Limits::default()
    };
    let bench = Bench::start(Arrival::Ready, limits).await;
    let mut client = bench.connect().await;

    let large = json!({"namespace": "a", "key": "x", "value": "x".repeat(200)});

    put(&mut client, "a", json!("x"), json!(1)).await;
    put(&mut client, "b", json!("x"), json!(1)).await;

    let (status, answer) = bench.post("/server/database/item", &large).await;
    let refused = client
        .ask(POST, json!({"namespace": "c", "key": "x", "value": 1}))
        .await;

    assert_eq!(status, 413);
    assert!(message_of(&answer).contains("larger than 100 bytes"));
    assert_eq!(refused.unwrap_err().0, 400);
    assert_eq!(whole(&mut client, "a").await, json!({"x": 1}));
}

#[tokio::test]
async fn during_a_print_items_are_served_and_the_store_itself_is_left_alone() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    put(&mut client, "app", json!("a"), json!(1)).await;
    client
        .ask(BACK_UP, json!({"filename": "one.db"}))
        .await
        .unwrap();
    client
        .ask(BACK_UP, json!({"filename": "two.db"}))
        .await
        .unwrap();
    put(&mut client, "app", json!("a"), json!(2)).await;

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;

    for (method, params) in [
        (RESTORE, json!({"filename": "one.db"})),
        (BACK_UP, json!({"filename": "three.db"})),
        (COMPACT, json!({})),
    ] {
        assert_eq!(
            client.ask(method, params).await,
            Err((
                400,
                "Refused during a print: long.gcode is printing".to_owned()
            )),
            "{method}"
        );
    }

    assert_eq!(whole(&mut client, "app").await, json!({"a": 2}));

    put(&mut client, "app", json!("a"), json!(3)).await;
    client
        .ask(DELETE_BACKUP, json!({"filename": "two.db"}))
        .await
        .unwrap();

    assert_eq!(
        client.ask(LIST, json!({})).await,
        Ok(json!({"namespaces": ["app"], "backups": ["one.db"]}))
    );
}

#[tokio::test]
async fn the_database_is_among_the_components() {
    let bench = Bench::ready().await;

    let (_, info) = bench.get("/server/info").await;
    let components = info["result"]["components"].as_array().unwrap();

    assert!(components.contains(&json!("database")));
}

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tiller_protocol::{
    Notification, Secret,
    calls::{
        access::{AccessInfo, LogIn, LoggedIn, TokenRefreshed, UserChanged, UserInfo, Users},
        server::Identify,
    },
};

fn survives<T: DeserializeOwned + Serialize>(documented: &Value) {
    let read: T = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(&serde_json::to_value(read).unwrap(), documented);
}

#[test]
fn the_documented_replies_are_read_and_written_alike() {
    survives::<LoggedIn>(&json!({
        "username": "my_user",
        "token": "header.payload.signature",
        "refresh_token": "header.refresh.signature",
        "action": "user_logged_in",
        "source": "moonraker"
    }));
    survives::<LoggedIn>(&json!({
        "username": "my_user",
        "token": "header.payload.signature",
        "refresh_token": "header.refresh.signature",
        "source": "moonraker",
        "action": "user_created"
    }));
    survives::<TokenRefreshed>(&json!({
        "username": "my_user",
        "token": "header.payload.signature",
        "source": "moonraker",
        "action": "user_jwt_refresh"
    }));

    for action in ["user_logged_out", "user_deleted", "user_password_reset"] {
        survives::<UserChanged>(&json!({"username": "my_user", "action": action}));
    }

    survives::<UserInfo>(&json!({
        "username": "my_user",
        "source": "moonraker",
        "created_on": 1_618_876_783.891_671_6
    }));
    survives::<Users>(&json!({
        "users": [
            {"username": "testuser", "source": "moonraker", "created_on": 1_618_771_331.168_503_5},
            {"username": "testuser2", "source": "ldap", "created_on": 1_620_943_153.019_123_3}
        ]
    }));
    survives::<AccessInfo>(&json!({
        "default_source": "moonraker",
        "available_sources": ["moonraker", "ldap"],
        "login_required": false,
        "trusted": true
    }));
    survives::<Secret>(&json!("APDBEGHUTBUD6SOAYBPF3KE5BRMO7YSL"));
}

#[test]
fn the_documented_notifications_are_read_and_written_alike() {
    for method in [
        "notify_user_created",
        "notify_user_deleted",
        "notify_user_logged_out",
    ] {
        let params = json!([{"username": "somebody"}]);
        let read = Notification::read(method, params.clone()).unwrap();

        assert!(!matches!(read, Notification::Unrecognised { .. }));
        assert_eq!(read.method(), method);
        assert_eq!(read.params(), params);
    }
}

#[test]
fn what_carries_a_secret_does_not_print_it() {
    let login: LogIn =
        serde_json::from_value(json!({"username": "ada", "password": "hunter2"})).unwrap();
    let identify: Identify = serde_json::from_value(json!({
        "client_name": "moontest",
        "version": "0.0.1",
        "type": "web",
        "url": "http://moontest.example",
        "access_token": "hunter2",
        "api_key": "hunter2"
    }))
    .unwrap();

    let printed = format!("{login:?} {identify:?}");

    assert!(printed.contains("moontest"));
    assert!(!printed.contains("hunter2"));
}

use serde_json::json;
use tiller_server::Limits;

use crate::files::printer::{Printer, no_computer};

#[tokio::test]
async fn a_camera_from_a_client_survives_a_restart() {
    let printer = Printer::start().await;

    let added = printer
        .json(
            "POST /server/webcams/item",
            json!({"name": "bed", "stream_url": "/webcam/?action=stream", "rotation": 180}),
        )
        .await
        .json();

    let printer = printer
        .started_anew_on(no_computer(), Limits::default())
        .await;
    let listed = printer.get("/server/webcams/list").await.json();

    assert_eq!(
        listed["result"]["webcams"],
        json!([added["result"]["webcam"]])
    );
}

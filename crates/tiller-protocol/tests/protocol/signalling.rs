use serde_json::{Value, json};
use tiller_protocol::calls::webcams::{
    FromAStreamer, FromAViewer, Signalling, SignallingError, WebRtcSession,
};

const RECEIVES: &str = "v=0\r\no=- 1 1 IN IP4 0.0.0.0\r\ns=-\r\nt=0 0\r\na=sendrecv\r\n\
                        m=video 9 UDP/TLS/RTP/SAVPF 96\r\na=recvonly\r\n";

fn offer_saying(sdp: &str) -> String {
    json!({"type": "offer", "sdp": sdp}).to_string()
}

#[test]
fn a_streamer_is_spoken_to_at_the_address_its_kind_listens_at() {
    use Signalling::{CameraStreamer, Go2Rtc, Whep};

    for (signalling, stream, address) in [
        (CameraStreamer, "/webcam/webrtc", "/webcam/webrtc"),
        (
            CameraStreamer,
            "http://a.lan/webrtc#x",
            "http://a.lan/webrtc",
        ),
        (
            Go2Rtc,
            "http://a.lan:1984/stream.html?src=bed&mode=webrtc&dst=other",
            "http://a.lan:1984/api/webrtc?src=bed",
        ),
        (
            Go2Rtc,
            "http://a.lan:1984/api/ws?src=bed",
            "http://a.lan:1984/api/webrtc?src=bed",
        ),
        (Go2Rtc, "/go/api/webrtc?src=bed", "/go/api/webrtc?src=bed"),
        (Go2Rtc, "http://a.lan:1984", "http://a.lan:1984/api/webrtc"),
        (Go2Rtc, "go/?src=bed", "go/api/webrtc?src=bed"),
        (Whep, "http://a.lan:8889/bed/", "http://a.lan:8889/bed/whep"),
        (Whep, "/cam/bed?x=1", "/cam/bed/whep?x=1"),
        (Whep, "/cam/bed/whep", "/cam/bed/whep"),
    ] {
        assert_eq!(signalling.address(stream), address, "{stream}");
    }

    let session = WebRtcSession::located("http://a.lan/bed/whep/3f-1?x").unwrap();

    assert_eq!(
        Whep.address_of("/cam/bed/whep?x=1", &session),
        "/cam/bed/whep/3f-1?x=1"
    );
}

#[test]
fn only_what_makes_a_connection_is_kept_of_a_message() {
    let asked = json!({
        "type": "request", "iceServers": [{"urls": "turn:elsewhere.lan"}], "timeout_s": 5
    });
    let answered = json!({"type": "answer", "id": "a1", "sdp": RECEIVES, "keepAlive": true});

    let request = FromAViewer::read(Signalling::CameraStreamer, &asked.to_string()).unwrap();
    let answer = FromAViewer::read(Signalling::CameraStreamer, &answered.to_string()).unwrap();
    let written = |said: &FromAViewer| {
        serde_json::from_str::<Value>(&said.written(Signalling::CameraStreamer)).unwrap()
    };

    assert_eq!(written(&request), json!({"type": "request"}));
    assert_eq!(
        written(&answer),
        json!({"type": "answer", "id": "a1", "sdp": RECEIVES})
    );

    let told = json!({
        "type": "offer", "id": "a1", "sdp": RECEIVES, "iceServers": [{"urls": "stun:x"}]
    });
    let offer =
        FromAStreamer::read(Signalling::CameraStreamer, &request, &told.to_string()).unwrap();

    assert_eq!(
        serde_json::from_str::<Value>(&offer.written(Signalling::CameraStreamer)).unwrap(),
        json!({"type": "offer", "id": "a1", "sdp": RECEIVES})
    );
}

#[test]
fn a_viewer_that_would_send_or_says_something_else_is_not_understood() {
    let refused = |body: &str| FromAViewer::read(Signalling::Go2Rtc, body).unwrap_err();
    let would_send = |sdp: &str| {
        assert!(
            matches!(refused(&offer_saying(sdp)), SignallingError::WouldSend),
            "{sdp}"
        );
        assert!(FromAViewer::read(Signalling::Whep, sdp).is_err());
    };

    assert!(FromAViewer::read(Signalling::Go2Rtc, &offer_saying(RECEIVES)).is_ok());
    assert!(FromAViewer::read(Signalling::Whep, RECEIVES).is_ok());

    would_send(&RECEIVES.replace("recvonly", "sendonly"));
    would_send(&RECEIVES.replace("recvonly", "SendRecv "));
    would_send(&RECEIVES.replace("a=recvonly\r\n", ""));
    would_send(&format!("{RECEIVES}a=sendonly\r\n"));
    would_send(&format!("{RECEIVES}m=audio 9 UDP/TLS/RTP/SAVPF 0\r\n"));
    would_send(&RECEIVES.replace("m=video", "m=application"));
    would_send("v=0\r\n");

    for unreadable in [
        "",
        "v=0\r\n\r\nm=video 9\r\na=recvonly",
        "v=0\r\nm=video 9\r\na=recvonly\ra=sendonly",
        "v=0\r\n m=video 9\r\na=recvonly",
        &format!("{RECEIVES}a={}", "x".repeat(Signalling::LARGEST_MESSAGE)),
    ] {
        assert!(
            matches!(
                refused(&offer_saying(unreadable)),
                SignallingError::UnfitDescription
            ),
            "{unreadable:.40}"
        );
    }

    assert!(matches!(
        refused(r#"{"type": "request"}"#),
        SignallingError::OutOfTurn(kind) if kind == "request"
    ));
    assert!(matches!(
        refused(r#"{"type": "offer"}"#),
        SignallingError::NoDescription
    ));
    assert!(matches!(refused("7"), SignallingError::NotAMessage(_)));
}

#[test]
fn a_session_is_named_only_with_what_stays_one_name_in_an_address() {
    for name in ["", "..", "a/b", "a%2fb", "a?b", "a b", &"a".repeat(129)] {
        assert!(WebRtcSession::named(name).is_err(), "{name}");
    }

    assert!(WebRtcSession::located("/bed/whep/").is_err());
}

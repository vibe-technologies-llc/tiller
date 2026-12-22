use std::convert::Infallible;

use axum::http::HeaderValue;
use futures_util::stream;

use super::*;

const LIMIT: u64 = 1024 * 1024;

type Contents = Vec<(Part, Vec<u8>)>;

async fn read(body: &[u8], portion: usize, limit: u64) -> Result<Contents, MultipartError> {
    let headers = HeaderMap::from_iter([(
        header::CONTENT_TYPE,
        HeaderValue::from_static("multipart/form-data; boundary=\"X-Y\""),
    )]);
    let portions = body
        .chunks(portion)
        .map(|portion| Ok::<_, Infallible>(Bytes::copy_from_slice(portion)));

    let mut form = Multipart::new(
        &headers,
        stream::iter(portions),
        limit,
        Duration::from_secs(1),
    )?;
    let mut read = Vec::new();

    while let Some(part) = form.next_part().await? {
        let mut contents = Vec::new();

        while let Some(piece) = form.next_piece().await? {
            contents.extend(piece);
        }

        read.push((part, contents));
    }

    Ok(read)
}

fn part(name: &str, filename: Option<&str>) -> Part {
    Part {
        name: name.to_owned(),
        filename: filename.map(str::to_owned),
    }
}

#[tokio::test]
async fn a_form_reads_the_same_however_it_is_cut() {
    let contents = b"G28\r\n--X-\r\n\r--X-Y\n\r\n".as_slice();
    let body = [
        b"a preamble\r\n--X-Y  \r\nContent-Disposition: form-data; name=\"root\"\r\n\r\ngcodes"
            .as_slice(),
        b"\r\n--X-Y\r\ncontent-type: text/plain\r\n\
            content-disposition: form-data; name=file; filename=\"a \\\"b\\\"; c.gcode\"\r\n\r\n",
        contents,
        b"\r\n--X-Y\r\nContent-Disposition: form-data; name=\"empty\"\r\n\r\n\r\n--X-Y--\r\nrest",
    ]
    .concat();

    for portion in 1..=body.len() {
        assert_eq!(
            read(&body, portion, LIMIT).await.unwrap(),
            [
                (part("root", None), b"gcodes".to_vec()),
                (part("file", Some("a \"b\"; c.gcode")), contents.to_vec()),
                (part("empty", None), Vec::new()),
            ],
            "{portion}"
        );
    }
}

#[tokio::test]
async fn a_name_outside_ascii_is_read_in_both_spellings() {
    let body = "--X-Y\r\nContent-Disposition: form-data; name=\"file\"; filename=\"łódka.gcode\"\
        \r\n\r\n\r\n--X-Y\r\nContent-Disposition: form-data; name=\"file\"; filename=\"_\"; \
        filename*=UTF-8''%C5%82%C3%B3dka.gcode\r\n\r\n\r\n--X-Y--";

    let read = read(body.as_bytes(), 7, LIMIT).await.unwrap();

    assert_eq!(read[0].0, part("file", Some("łódka.gcode")));
    assert_eq!(read[1].0, part("file", Some("łódka.gcode")));
}

#[tokio::test]
async fn a_form_cut_off_anywhere_is_told_from_a_whole_one() {
    let body = b"--X-Y\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\ntext\r\n--X-Y--";

    for length in 0..body.len() {
        assert!(
            matches!(
                read(&body[..length], 5, LIMIT).await,
                Err(MultipartError::CutOff)
            ),
            "{length}"
        );
    }

    assert!(read(body, 5, LIMIT).await.is_ok());
}

#[tokio::test]
async fn an_endless_head_and_an_endless_body_are_refused() {
    let head = [b"--X-Y\r\nX: ".as_slice(), &vec![b'a'; 64 * 1024]].concat();
    let body = [
        b"--X-Y\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n".as_slice(),
        &vec![b'a'; 64 * 1024],
    ]
    .concat();

    assert!(matches!(
        read(&head, 1024, LIMIT).await,
        Err(MultipartError::Malformed)
    ));
    assert!(matches!(
        read(&body, 1024, 32 * 1024).await,
        Err(MultipartError::TooLarge { limit: 32768 })
    ));
}

#[tokio::test]
async fn a_sender_gone_silent_is_not_waited_for() {
    let headers = HeaderMap::from_iter([(
        header::CONTENT_TYPE,
        HeaderValue::from_static("multipart/form-data; boundary=x"),
    )]);
    let mut form = Multipart::new(
        &headers,
        stream::pending::<Result<Bytes, Infallible>>(),
        LIMIT,
        Duration::from_millis(1),
    )
    .unwrap();

    assert!(matches!(
        form.next_part().await,
        Err(MultipartError::Stalled)
    ));
}

#[test]
fn only_a_form_with_a_boundary_is_taken() {
    for kind in [
        "application/json",
        "multipart/form-data",
        "multipart/form-data; boundary=",
        "multipart/mixed; boundary=x",
    ] {
        let headers =
            HeaderMap::from_iter([(header::CONTENT_TYPE, HeaderValue::from_static(kind))]);

        assert_eq!(boundary(&headers), None, "{kind}");
    }
}

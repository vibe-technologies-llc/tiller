use std::fs;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::files::printer::{Form, Printer};

const MIB: usize = 1024 * 1024;
const SIZE: usize = 200 * MIB;
const ALLOWED_GROWTH: usize = 48 * MIB;

fn most_memory_ever_held() -> usize {
    fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("VmHWM:"))
        .and_then(|held| held.trim().strip_suffix(" kB"))
        .map(|held| held.trim().parse::<usize>().unwrap() * 1024)
        .unwrap()
}

#[tokio::test]
async fn two_hundred_megabytes_pass_both_ways_in_constant_memory() {
    let printer = Printer::start().await;
    let block = (0..MIB)
        .map(|position| b"G1 X10 Y20\r\n--"[position % 14])
        .collect::<Vec<_>>();
    let mut stream = printer.stream().await;

    let head = Form::file_head("large.gcode");
    let tail = format!("\r\n--{}--\r\n", Form::BOUNDARY);

    let request = format!(
        "POST /server/files/upload HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\
         content-type: {}\r\ncontent-length: {}\r\n\r\n",
        Form::KIND,
        head.len() + SIZE + tail.len()
    );

    let before = most_memory_ever_held();

    stream.write_all(request.as_bytes()).await.unwrap();
    stream.write_all(head.as_bytes()).await.unwrap();

    for _ in 0..SIZE / MIB {
        stream.write_all(&block).await.unwrap();
    }

    stream.write_all(tail.as_bytes()).await.unwrap();

    let mut answer = String::new();

    stream.read_to_string(&mut answer).await.unwrap();

    assert!(answer.starts_with("HTTP/1.1 201"), "{answer}");

    let mut stream = printer.stream().await;
    let mut received = Vec::with_capacity(4 * MIB);
    let mut head_seen = false;
    let mut size = 0;

    stream
        .write_all(
            b"GET /server/files/gcodes/large.gcode HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\r\n",
        )
        .await
        .unwrap();

    while stream.read_buf(&mut received).await.unwrap() > 0 {
        if !head_seen {
            let Some(end) = received.windows(4).position(|window| window == b"\r\n\r\n") else {
                continue;
            };

            received.drain(..end + 4);
            head_seen = true;
        }

        let mut unchecked = received.as_slice();

        while !unchecked.is_empty() {
            let expected = &block[size % MIB..];
            let (here, later) = unchecked.split_at(expected.len().min(unchecked.len()));

            assert!(here == &expected[..here.len()], "at {size}");

            size += here.len();
            unchecked = later;
        }

        received.clear();
    }

    let grown = most_memory_ever_held() - before;

    assert_eq!(size, SIZE);
    assert!(grown < ALLOWED_GROWTH, "{grown}");
}

use std::{
    fmt::Write as _,
    io, mem,
    num::NonZeroU32,
    time::{Duration, Instant},
};

use rustix::{
    io::Errno,
    net::{
        AddressFamily, Protocol, RecvFlags, SendFlags, SocketFlags, SocketType,
        addr::{SocketAddrArg, SocketAddrLen, SocketAddrOpaque},
        bind, recv, send, socket_with,
        sockopt::{Timeout, set_socket_timeout},
    },
};
use tiller_protocol::calls::machine::CanNode;

const RAW: Protocol = Protocol::from_raw(NonZeroU32::MIN);
const FAMILY: u16 = 29;
const PATIENCE: Duration = Duration::from_secs(2);

const QUESTIONS: u32 = 0x3f0;
const ANSWERS: u32 = 0x3f1;
const WITHOUT_FLAGS: u32 = 0x1fff_ffff;
const WHO_HAS_NO_NUMBER: u8 = 0;
const I_NEED_A_NUMBER: u8 = 0x20;

const FRAME: usize = 16;
const DATA: usize = 8;

#[repr(C)]
#[derive(Clone, Copy)]
struct Interface {
    family: u16,
    padding: u16,
    index: u32,
    unused: [u32; 4],
}

#[allow(unsafe_code)]
unsafe impl SocketAddrArg for Interface {
    unsafe fn with_sockaddr<R>(
        &self,
        f: impl FnOnce(*const SocketAddrOpaque, SocketAddrLen) -> R,
    ) -> R {
        const LENGTH: SocketAddrLen = 24;

        const { assert!(mem::size_of::<Interface>() == LENGTH as usize) };

        f((&raw const *self).cast(), LENGTH)
    }
}

pub fn unassigned_nodes(interface: u32) -> io::Result<Vec<CanNode>> {
    let socket = socket_with(
        AddressFamily::CAN,
        SocketType::RAW,
        SocketFlags::CLOEXEC,
        Some(RAW),
    )?;

    bind(
        &socket,
        &Interface {
            family: FAMILY,
            padding: 0,
            index: interface,
            unused: [0; 4],
        },
    )?;
    send(&socket, &question(), SendFlags::empty())?;

    let deadline = Instant::now() + PATIENCE;
    let mut nodes = Vec::new();
    let mut frame = [0; FRAME];

    loop {
        let left = deadline.saturating_duration_since(Instant::now());

        if left.is_zero() {
            return Ok(nodes);
        }

        set_socket_timeout(&socket, Timeout::Recv, Some(left))?;

        match recv(&socket, &mut frame[..], RecvFlags::empty()) {
            Ok(_) => nodes.extend(answer(frame).filter(|node| !nodes.contains(node))),
            Err(Errno::AGAIN | Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}

fn question() -> [u8; FRAME] {
    let mut frame = [0; FRAME];

    frame[..4].copy_from_slice(&QUESTIONS.to_ne_bytes());
    frame[4] = 1;
    frame[DATA] = WHO_HAS_NO_NUMBER;

    frame
}

fn answer(frame: [u8; FRAME]) -> Option<CanNode> {
    let [a, b, c, d, length, _, _, _, data @ ..] = frame;

    let from = u32::from_ne_bytes([a, b, c, d]) & WITHOUT_FLAGS;
    let data = data.get(..usize::from(length))?;

    let [I_NEED_A_NUMBER, uuid @ ..] = data else {
        return None;
    };
    let (uuid, application) = uuid.split_at_checked(6)?;

    (from == ANSWERS).then(|| CanNode {
        uuid: in_hex(uuid),
        application: match application {
            [0x01] => "Klipper",
            [0x11] => "Katapult",
            _ => "Unknown",
        }
        .to_owned(),
    })
}

fn in_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");

        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(from: u32, data: &[u8]) -> [u8; FRAME] {
        let mut frame = [0; FRAME];

        frame[..4].copy_from_slice(&from.to_ne_bytes());
        frame[4] = u8::try_from(data.len()).unwrap();
        frame[DATA..DATA + data.len()].copy_from_slice(data);

        frame
    }

    #[test]
    fn a_node_without_a_number_tells_its_uuid_and_what_runs_on_it() {
        let told = |data: &[u8]| answer(frame(ANSWERS, data));
        let node = |application: &str| {
            Some(CanNode {
                uuid: "11aabbccdd22".to_owned(),
                application: application.to_owned(),
            })
        };

        assert_eq!(
            told(&[0x20, 0x11, 0xaa, 0xbb, 0xcc, 0xdd, 0x22, 0x01]),
            node("Klipper")
        );
        assert_eq!(
            told(&[0x20, 0x11, 0xaa, 0xbb, 0xcc, 0xdd, 0x22, 0x11]),
            node("Katapult")
        );
        assert_eq!(
            told(&[0x20, 0x11, 0xaa, 0xbb, 0xcc, 0xdd, 0x22]),
            node("Unknown")
        );
    }

    #[test]
    fn other_traffic_is_no_node() {
        let answered = [0x20, 0x11, 0xaa, 0xbb, 0xcc, 0xdd, 0x22, 0x01];

        assert_eq!(answer(frame(0x105, &answered)), None);
        assert_eq!(answer(frame(ANSWERS, &[0x20, 0x11])), None);
        assert_eq!(answer(frame(ANSWERS, &[0x21, 0, 0, 0, 0, 0, 0, 1])), None);
        assert_eq!(answer([0xff; FRAME]), None);
    }
}

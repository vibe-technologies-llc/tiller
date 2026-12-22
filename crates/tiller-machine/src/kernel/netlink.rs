use std::{collections::BTreeMap, io, net::IpAddr, time::Duration};

use rustix::net::{
    AddressFamily, RecvFlags, SendFlags, SocketFlags, SocketType,
    netlink::SocketAddrNetlink,
    recv, sendto, socket_with,
    sockopt::{Timeout, set_socket_timeout},
};

use super::Address;

const PATIENCE: Duration = Duration::from_secs(2);
const LONGEST_MESSAGE: usize = 64 * 1024;
const THE_KERNEL: SocketAddrNetlink = SocketAddrNetlink::new(0, 0);

const HEADER: usize = 16;
const REQUEST: u16 = 1;
const DUMP: u16 = 0x300;
const FAILED: u16 = 2;
const DONE: u16 = 3;

const LIST_LINKS: u16 = 18;
const LINK: u16 = 16;
const ABOUT_A_LINK: usize = 16;
const LIST_ADDRESSES: u16 = 22;
const ADDRESS: u16 = 20;
const ABOUT_AN_ADDRESS: usize = 8;

const KIND_OF_ATTRIBUTE: u16 = 0x3fff;
const ADDRESS_OF_THE_PREFIX: u16 = 1;
const ADDRESS_OF_OURS: u16 = 2;
const WITHIN_THE_LINK: u8 = 253;
const LINK_INFO: u16 = 18;
const LINK_INFO_KIND: u16 = 1;
const LINK_INFO_DATA: u16 = 2;
const CAN_BIT_TIMING: u16 = 1;

struct Received {
    kind: u16,
    body: Vec<u8>,
}

pub fn addresses() -> io::Result<Vec<Address>> {
    let received = list(LIST_ADDRESSES, ABOUT_AN_ADDRESS)?;

    Ok(received
        .iter()
        .filter(|message| message.kind == ADDRESS)
        .filter_map(|message| address(&message.body))
        .collect())
}

pub fn can_bitrates() -> io::Result<BTreeMap<u32, u32>> {
    let received = list(LIST_LINKS, ABOUT_A_LINK)?;

    Ok(received
        .iter()
        .filter(|message| message.kind == LINK)
        .filter_map(|message| can_bitrate(&message.body))
        .collect())
}

fn list(what: u16, about: usize) -> io::Result<Vec<Received>> {
    let socket = socket_with(
        AddressFamily::NETLINK,
        SocketType::RAW,
        SocketFlags::CLOEXEC,
        None,
    )?;

    set_socket_timeout(&socket, Timeout::Recv, Some(PATIENCE))?;
    sendto(
        &socket,
        &request(what, about),
        SendFlags::empty(),
        &THE_KERNEL,
    )?;

    let mut buffer = vec![0; LONGEST_MESSAGE];
    let mut received = Vec::new();

    loop {
        let (length, _) = recv(&socket, &mut buffer[..], RecvFlags::empty())?;

        for message in messages(&buffer[..length]) {
            match message.kind {
                DONE => return Ok(received),
                FAILED => return Err(io::ErrorKind::Other.into()),
                _ => received.push(message),
            }
        }
    }
}

fn request(what: u16, about: usize) -> Vec<u8> {
    let length = HEADER + about;
    let mut request = Vec::with_capacity(length);

    request.extend(u32::try_from(length).unwrap_or(u32::MAX).to_ne_bytes());
    request.extend(what.to_ne_bytes());
    request.extend((REQUEST | DUMP).to_ne_bytes());
    request.resize(length, 0);

    request
}

fn messages(mut bytes: &[u8]) -> impl Iterator<Item = Received> {
    std::iter::from_fn(move || {
        let length = usize::try_from(number(bytes, 0)?).ok()?;
        let message = bytes.get(..length).filter(|_| length >= HEADER)?;
        let received = Received {
            kind: short(message, 4)?,
            body: message[HEADER..].to_vec(),
        };

        bytes = bytes.get(aligned(length)..).unwrap_or_default();

        Some(received)
    })
}

fn attributes(mut bytes: &[u8]) -> impl Iterator<Item = (u16, &[u8])> {
    std::iter::from_fn(move || {
        let length = usize::from(short(bytes, 0)?);
        let attribute = bytes.get(..length).filter(|_| length >= 4)?;
        let kind = short(attribute, 2)? & KIND_OF_ATTRIBUTE;

        bytes = bytes.get(aligned(length)..).unwrap_or_default();

        Some((kind, &attribute[4..]))
    })
}

fn attribute(bytes: &[u8], wanted: u16) -> Option<&[u8]> {
    attributes(bytes)
        .find(|(kind, _)| *kind == wanted)
        .map(|(_, value)| value)
}

fn address(body: &[u8]) -> Option<Address> {
    let scope = *body.get(3)?;
    let interface = number(body, 4)?;
    let attributes = body.get(ABOUT_AN_ADDRESS..)?;
    let bytes = attribute(attributes, ADDRESS_OF_OURS)
        .or_else(|| attribute(attributes, ADDRESS_OF_THE_PREFIX))?;

    let ip = match bytes.len() {
        4 => IpAddr::from(<[u8; 4]>::try_from(bytes).ok()?),
        16 => IpAddr::from(<[u8; 16]>::try_from(bytes).ok()?),
        _ => return None,
    };

    Some(Address {
        interface,
        ip,
        is_link_local: scope == WITHIN_THE_LINK,
    })
}

fn can_bitrate(body: &[u8]) -> Option<(u32, u32)> {
    let interface = number(body, 4)?;
    let info = attribute(body.get(ABOUT_A_LINK..)?, LINK_INFO)?;

    if attribute(info, LINK_INFO_KIND)?.strip_suffix(b"\0")? != b"can" {
        return None;
    }

    let timing = attribute(attribute(info, LINK_INFO_DATA)?, CAN_BIT_TIMING)?;

    Some((interface, number(timing, 0)?))
}

fn number(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..at + 4)?;

    Some(u32::from_ne_bytes(bytes.try_into().ok()?))
}

fn short(bytes: &[u8], at: usize) -> Option<u16> {
    let bytes = bytes.get(at..at + 2)?;

    Some(u16::from_ne_bytes(bytes.try_into().ok()?))
}

fn aligned(length: usize) -> usize {
    length.next_multiple_of(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attribute_of(kind: u16, value: &[u8]) -> Vec<u8> {
        let length = 4 + value.len();
        let mut bytes = u16::try_from(length).unwrap().to_ne_bytes().to_vec();

        bytes.extend(kind.to_ne_bytes());
        bytes.extend(value);
        bytes.resize(aligned(length), 0);

        bytes
    }

    fn message(kind: u16, about: &[u8], attributes: &[Vec<u8>]) -> Vec<u8> {
        let body = [about, &attributes.concat()].concat();
        let length = u32::try_from(HEADER + body.len()).unwrap();

        [
            &length.to_ne_bytes()[..],
            &kind.to_ne_bytes(),
            &[0; 10],
            &body,
        ]
        .concat()
    }

    #[test]
    fn our_own_address_is_taken_before_the_peers() {
        let bytes = message(
            ADDRESS,
            &[2, 24, 0, 0, 3, 0, 0, 0],
            &[
                attribute_of(ADDRESS_OF_THE_PREFIX, &[10, 0, 0, 1]),
                attribute_of(ADDRESS_OF_OURS, &[192, 168, 1, 7]),
            ],
        );
        let received = messages(&bytes).next().unwrap();

        assert_eq!(received.kind, ADDRESS);
        assert_eq!(
            address(&received.body),
            Some(Address {
                interface: u32::from_ne_bytes([3, 0, 0, 0]),
                ip: "192.168.1.7".parse().unwrap(),
                is_link_local: false,
            })
        );
    }

    #[test]
    fn a_can_interface_tells_its_bitrate() {
        let about = [&[0; 4][..], &5_u32.to_ne_bytes(), &[0; 8]].concat();
        let timing = [&500_000_u32.to_ne_bytes()[..], &[0; 28]].concat();
        let info = |kind: &[u8]| {
            [
                attribute_of(LINK_INFO_KIND, kind),
                attribute_of(LINK_INFO_DATA, &attribute_of(CAN_BIT_TIMING, &timing)),
            ]
            .concat()
        };

        let link = |kind| message(LINK, &about, &[attribute_of(LINK_INFO, &info(kind))]);
        let bitrate = |bytes: &[u8]| can_bitrate(&messages(bytes).next().unwrap().body);

        assert_eq!(bitrate(&link(b"can\0")), Some((5, 500_000)));
        assert_eq!(bitrate(&link(b"bridge\0")), None);
    }

    #[test]
    fn what_is_cut_off_ends_the_reading() {
        let whole = message(LINK, &[0; ABOUT_A_LINK], &[]);

        assert_eq!(messages(&whole[..whole.len() - 1]).count(), 0);
        assert_eq!(messages(&[0; 64]).count(), 0);
        assert_eq!(attributes(&[0; 8]).count(), 0);
        assert_eq!(address(&[2, 24]), None);
    }

    #[test]
    fn this_computer_knows_its_own_loopback() {
        let known = addresses().unwrap();

        assert!(known.iter().any(|address| address.ip.is_loopback()));
    }
}

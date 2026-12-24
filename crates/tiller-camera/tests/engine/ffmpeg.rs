use std::{fs, os::unix::fs::PermissionsExt, path::Path};

const PRETEND_FFMPEG: &str = include_str!("ffmpeg.sh");
const PICTURE: [u8; 21] = [
    0xff, 0xd8, 0xff, 0xc4, 0, 2, 0xff, 0xc0, 0, 8, 8, 0, 240, 1, 64, 0, 0xff, 0xda, 0, 2, 5,
];
const ENCODERS: &str = " V....D libx264              libx264 H.264\n \
                         V....D h264_nvenc           NVIDIA NVENC H.264 encoder\n";

fn part(kind: [u8; 4], inside: &[u8]) -> Vec<u8> {
    let length = u32::try_from(8 + inside.len()).unwrap();

    [&length.to_be_bytes(), &kind[..], inside].concat()
}

pub fn install_ffmpeg(folder: &Path) {
    let head = [
        part(*b"ftyp", b"iso5"),
        part(*b"moov", b"....avcC\x01\x64\x00\x1f\xff"),
    ];
    let key = [part(*b"moof", b"1"), part(*b"mdat", &[0, 0, 0, 1, 0x65])];
    let change = [part(*b"moof", b"2"), part(*b"mdat", &[0, 0, 0, 1, 0x41])];

    fs::write(folder.join("head"), head.concat()).unwrap();
    fs::write(folder.join("key"), key.concat()).unwrap();
    fs::write(folder.join("change"), change.concat()).unwrap();
    fs::write(folder.join("picture"), PICTURE).unwrap();
    fs::write(folder.join("encoders"), ENCODERS).unwrap();
    fs::write(folder.join("broken"), "h264_nvenc").unwrap();

    let program = folder.join("ffmpeg");

    fs::write(&program, PRETEND_FFMPEG).unwrap();
    fs::set_permissions(program, fs::Permissions::from_mode(0o755)).unwrap();
}

const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

const ONE_SHOT_TOKEN: usize = 32;
const UNGUESSABLE_NAME: usize = 26;

pub fn bytes<const N: usize>() -> Result<[u8; N], getrandom::Error> {
    let mut bytes = [0; N];

    getrandom::fill(&mut bytes)?;

    Ok(bytes)
}

pub fn hex_key() -> Result<String, getrandom::Error> {
    Ok(format!("{:032x}", u128::from_be_bytes(bytes()?)))
}

pub fn base32_token() -> Result<String, getrandom::Error> {
    base32::<ONE_SHOT_TOKEN>()
}

pub fn unguessable_name() -> Result<String, getrandom::Error> {
    Ok(base32::<UNGUESSABLE_NAME>()?.to_ascii_lowercase())
}

fn base32<const CHARACTERS: usize>() -> Result<String, getrandom::Error> {
    let bytes: [u8; CHARACTERS] = bytes()?;

    Ok(bytes
        .map(|byte| char::from(BASE32[usize::from(byte % 32)]))
        .iter()
        .collect())
}

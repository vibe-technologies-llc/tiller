use std::{
    fmt::{self, Debug, Formatter},
    sync::Arc,
    time::Instant,
};

use aes::{
    Aes128, Aes256,
    cipher::{
        Array, BlockCipherEncrypt, KeyInit, KeyIvInit as _, StreamCipher as _,
        consts::{U12, U16},
    },
};
use aes_gcm::{
    Aes128Gcm, Aes256Gcm, Nonce,
    aead::{Aead, Payload},
};
use ctr::Ctr128BE;
use dimpl::{Config, Dtls, DtlsCertificate, Error as DtlsError, Output, ProtocolVersion};
use hmac::{Hmac, Mac as _};
use rcgen::{CertificateParams, KeyPair};
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use str0m::crypto::{
    AeadAes128GcmCipher, AeadAes256GcmCipher, Aes128CmSha1_80Cipher, CryptoError, CryptoProvider,
    Sha1HmacProvider, Sha1Provider, Sha256Provider, SrtpProvider, SupportedAeadAes128Gcm,
    SupportedAeadAes256Gcm, SupportedAes128CmSha1_80,
    dtls::{DtlsCert, DtlsInstance, DtlsProvider, DtlsVersion},
};

const BLOCK: usize = 16;
const A_BLOCK_OF_PADDING: [u8; BLOCK] = [16; BLOCK];

#[derive(Debug)]
struct RustCrypto;

struct Stream([u8; 16]);

struct Sealing<C>(C);

struct Handshake(Dtls);

pub fn provider() -> CryptoProvider {
    CryptoProvider {
        srtp_provider: &RustCrypto,
        sha1_hmac_provider: &RustCrypto,
        sha1_provider: &RustCrypto,
        sha256_provider: &RustCrypto,
        dtls_provider: &RustCrypto,
    }
}

impl Sha1Provider for RustCrypto {
    fn sha1(&self, data: &[u8]) -> [u8; 20] {
        Sha1::digest(data).into()
    }
}

impl Sha256Provider for RustCrypto {
    fn sha256(&self, data: &[u8]) -> [u8; 32] {
        Sha256::digest(data).into()
    }
}

impl Sha1HmacProvider for RustCrypto {
    fn sha1_hmac(&self, key: &[u8], payloads: &[&[u8]]) -> [u8; 20] {
        let mut signing =
            Hmac::<Sha1>::new_from_slice(key).expect("a key of any length signs with HMAC");

        for payload in payloads {
            signing.update(payload);
        }

        signing.finalize().into_bytes().into()
    }
}

impl SrtpProvider for RustCrypto {
    fn aes_128_cm_sha1_80(&self) -> &'static dyn SupportedAes128CmSha1_80 {
        &Self
    }

    fn aead_aes_128_gcm(&self) -> &'static dyn SupportedAeadAes128Gcm {
        &Self
    }

    fn aead_aes_256_gcm(&self) -> &'static dyn SupportedAeadAes256Gcm {
        &Self
    }

    fn srtp_aes_128_ecb_round(&self, key: &[u8], input: &[u8], output: &mut [u8]) {
        a_block_and_its_padding::<Aes128>(key, input, output);
    }

    fn srtp_aes_256_ecb_round(&self, key: &[u8], input: &[u8], output: &mut [u8]) {
        a_block_and_its_padding::<Aes256>(key, input, output);
    }
}

impl SupportedAes128CmSha1_80 for RustCrypto {
    fn create_cipher(&self, key: [u8; 16], _encrypt: bool) -> Box<dyn Aes128CmSha1_80Cipher> {
        Box::new(Stream(key))
    }
}

impl SupportedAeadAes128Gcm for RustCrypto {
    fn create_cipher(&self, key: [u8; 16], _encrypt: bool) -> Box<dyn AeadAes128GcmCipher> {
        Box::new(Sealing(Aes128Gcm::new(&key.into())))
    }
}

impl SupportedAeadAes256Gcm for RustCrypto {
    fn create_cipher(&self, key: [u8; 32], _encrypt: bool) -> Box<dyn AeadAes256GcmCipher> {
        Box::new(Sealing(Aes256Gcm::new(&key.into())))
    }
}

impl Debug for Stream {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Stream")
    }
}

impl Aes128CmSha1_80Cipher for Stream {
    fn encrypt(
        &mut self,
        iv: &[u8; 16],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<(), CryptoError> {
        let output = room_for(input, output)?;

        output.copy_from_slice(input);
        Ctr128BE::<Aes128>::new(&self.0.into(), iv.into()).apply_keystream(output);
        Ok(())
    }

    fn decrypt(
        &mut self,
        iv: &[u8; 16],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<(), CryptoError> {
        self.encrypt(iv, input, output)
    }
}

impl<C> Debug for Sealing<C> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Sealing")
    }
}

impl AeadAes128GcmCipher for Sealing<Aes128Gcm> {
    fn encrypt(
        &mut self,
        iv: &[u8; 12],
        aad: &[u8],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<(), CryptoError> {
        seal(&self.0, iv, aad, input, output)
    }

    fn decrypt(
        &mut self,
        iv: &[u8; 12],
        aads: &[&[u8]],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<usize, CryptoError> {
        open(&self.0, iv, &aads.concat(), input, output)
    }
}

impl AeadAes256GcmCipher for Sealing<Aes256Gcm> {
    fn encrypt(
        &mut self,
        iv: &[u8; 12],
        aad: &[u8],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<(), CryptoError> {
        seal(&self.0, iv, aad, input, output)
    }

    fn decrypt(
        &mut self,
        iv: &[u8; 12],
        aads: &[&[u8]],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<usize, CryptoError> {
        open(&self.0, iv, &aads.concat(), input, output)
    }
}

impl DtlsProvider for RustCrypto {
    fn generate_certificate(&self) -> Option<DtlsCert> {
        let key = KeyPair::generate().ok()?;
        let certificate = CertificateParams::default().self_signed(&key).ok()?;

        Some(DtlsCert {
            certificate: certificate.der().to_vec(),
            private_key: key.serialize_der(),
        })
    }

    fn new_dtls(
        &self,
        cert: &DtlsCert,
        now: Instant,
        version: DtlsVersion,
        mtu: Option<usize>,
    ) -> Result<Box<dyn DtlsInstance>, CryptoError> {
        let own = DtlsCertificate {
            certificate: cert.certificate.clone(),
            private_key: cert.private_key.clone(),
        };
        let config = Config::builder().use_server_cookie(false);
        let config = match mtu {
            Some(mtu) => config.mtu(mtu),
            None => config,
        };
        let config = Arc::new(config.build().map_err(CryptoError::DtlsImpl)?);

        Ok(Box::new(Handshake(match version {
            DtlsVersion::Dtls13 => Dtls::new_13(config, own, now),
            DtlsVersion::Auto => Dtls::new_auto(config, own, now),
            _ => Dtls::new_12(config, own, now),
        })))
    }
}

impl Debug for Handshake {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("Handshake")
    }
}

impl DtlsInstance for Handshake {
    fn set_active(&mut self, active: bool) {
        self.0.set_active(active);
    }

    fn handle_packet(&mut self, packet: &[u8]) -> Result<(), DtlsError> {
        self.0.handle_packet(packet)
    }

    fn poll_output<'a>(&mut self, buf: &'a mut [u8]) -> Output<'a> {
        self.0.poll_output(buf)
    }

    fn handle_timeout(&mut self, now: Instant) -> Result<(), DtlsError> {
        self.0.handle_timeout(now)
    }

    fn send_application_data(&mut self, data: &[u8]) -> Result<usize, DtlsError> {
        self.0.send_application_data(data)
    }

    fn is_active(&self) -> bool {
        self.0.is_active()
    }

    fn protocol_version(&self) -> Option<ProtocolVersion> {
        self.0.protocol_version()
    }

    fn is_closing(&self) -> bool {
        self.0.is_closing()
    }

    fn is_closed(&self) -> bool {
        self.0.is_closed()
    }

    fn close(&mut self) -> Result<(), DtlsError> {
        self.0.close()
    }
}

fn seal(
    cipher: &impl Aead<NonceSize = U12>,
    iv: &[u8; 12],
    aad: &[u8],
    msg: &[u8],
    output: &mut [u8],
) -> Result<(), CryptoError> {
    let sealed = cipher.encrypt(&Nonce::from(*iv), Payload { msg, aad });

    written(sealed, output).map(drop)
}

fn open(
    cipher: &impl Aead<NonceSize = U12>,
    iv: &[u8; 12],
    aad: &[u8],
    msg: &[u8],
    output: &mut [u8],
) -> Result<usize, CryptoError> {
    let opened = cipher.decrypt(&Nonce::from(*iv), Payload { msg, aad });

    written(opened, output)
}

fn a_block_and_its_padding<C>(key: &[u8], input: &[u8], output: &mut [u8])
where
    C: BlockCipherEncrypt<BlockSize = U16> + KeyInit,
{
    let cipher = C::new_from_slice(key).expect("a key of SRTP has the length of its cipher");

    for (block, into) in [input, &A_BLOCK_OF_PADDING]
        .into_iter()
        .zip(output.as_chunks_mut::<BLOCK>().0)
    {
        let mut block = Array::try_from(block).expect("a key is derived from one block");

        cipher.encrypt_block(&mut block);
        into.copy_from_slice(&block);
    }
}

fn room_for<'a>(input: &[u8], output: &'a mut [u8]) -> Result<&'a mut [u8], CryptoError> {
    output
        .get_mut(..input.len())
        .ok_or_else(|| CryptoError::Other("there is no room for the packet".to_owned()))
}

fn written(made: Result<Vec<u8>, aes_gcm::Error>, output: &mut [u8]) -> Result<usize, CryptoError> {
    let made =
        made.map_err(|_| CryptoError::Other("the packet's seal does not hold".to_owned()))?;

    room_for(&made, output)?.copy_from_slice(&made);
    Ok(made.len())
}

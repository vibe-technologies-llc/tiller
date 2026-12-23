use std::sync::atomic::{AtomicUsize, Ordering};

use rsa::{BoxedUint, PrivateKey};

const BITS: u32 = 1024;
const EXPONENT: u64 = 65_537;

const PRIMES: [&str; 4] = [
    "c1797b6c6ba4dc7c106dbf9f27ed80c5b24a91dd181b6b1a7e51d7d73d6c429f4be0864d6e7dc76fa47d41\
     e390d61655c877aad43b03d12f9ef2795037547587a05d9f8b4b8c4ebf833c3c5a81d1e431dafcb53ec1f2\
     b96806b1baf29344442559c957eeacec364ec5b92cb4735fcb45b9a0e836b159b8c7f8902d060a5a05fb",
    "c5221045b11fa93fa7e91a450a941f5d08e351c7929ac71712de52a65e66d151335fb075c8f6a5b93e860a\
     c06d3453c115199304ecdec689ab409a9613f32b6ca70f4b14179ba6eb9f1cc103b7b0151c635e9c52a92d\
     20ca060e7be2a30a62828cf92bc82ef2279a25fbc6927dd47e8d2f47e8d411f51e23bc2fdad3c5e8d945",
    "dc06cae872541ab591706d41053336eb9150f7e71a18e32ffccb7df80386294c101160fe7b4c3baff52e1f\
     58ae99013952dbc35d5eb0e27e664668cb8fa10120122a4f62b2923db0716bf19d3a9f6ec48254e689fc7c\
     e0428b8723fdc9b1941dc832cdac6d41cc3f7f07695056da7d0c819b1a91d8e0de5d109731f1bbdfd507",
    "d9e7c3e622c9c7b9540bfc561aa372d88968c93057b668d502c65566ff042b15c24e6cc261df3769af06c6\
     cfb32a4fcc6e0097a3a67eef9d2d19aafea875ffa18e4a24f0d32bec096018d8c48b3e415221bf2e4291a1\
     ebe9d8b9c588cc45dd73c97d2f35e3fdae930c5a3d902c97f4a2554541c6c51b0ad155baadf897132ff7",
];
const PAIRS: [[usize; 2]; 6] = [[0, 1], [2, 3], [0, 2], [1, 3], [0, 3], [1, 2]];

static KEYS_MADE: AtomicUsize = AtomicUsize::new(0);

pub fn another_key() -> PrivateKey {
    let pair = PAIRS[KEYS_MADE.fetch_add(1, Ordering::Relaxed)];
    let [p, q] = pair.map(|prime| BoxedUint::from_be_hex(PRIMES[prime], BITS).unwrap());

    PrivateKey::from_p_q(p, q, EXPONENT.into()).unwrap()
}

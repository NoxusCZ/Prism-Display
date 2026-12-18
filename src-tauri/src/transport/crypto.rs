use crate::error::{Error, ResultOf};
use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305},
    agreement::{self, EphemeralPrivateKey, X25519},
    hkdf,
    rand::SystemRandom,
};
fn invalid() -> Error {
    Error::Message("Pairing failed. Reconnect both devices.".into())
}
pub struct Offer {
    private: EphemeralPrivateKey,
    pub public: [u8; 32],
}
impl Offer {
    pub fn new() -> ResultOf<Self> {
        let private =
            EphemeralPrivateKey::generate(&X25519, &SystemRandom::new()).map_err(|_| invalid())?;
        let public = private
            .compute_public_key()
            .map_err(|_| invalid())?
            .as_ref()
            .try_into()
            .map_err(|_| invalid())?;
        Ok(Self { private, public })
    }
    pub fn pair(self, remote: [u8; 32], host: bool, context: &[u8]) -> ResultOf<Cipher> {
        let pk = agreement::UnparsedPublicKey::new(&X25519, remote);
        let (h, r) = if host {
            (self.public, remote)
        } else {
            (remote, self.public)
        };
        let keys = agreement::agree_ephemeral(self.private, &pk, |secret| {
            let mut keys = [0; 72];
            hkdf::Salt::new(hkdf::HKDF_SHA256, b"PrismDisplay v1")
                .extract(secret)
                .expand(&[&h, &r, context], Length)
                .unwrap()
                .fill(&mut keys)
                .unwrap();
            keys
        })
        .map_err(|_| invalid())?;
        let key = |s: &[u8]| LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, s).unwrap());
        let (tx, rx) = (key(&keys[..32]), key(&keys[32..64]));
        let code = format!(
            "{:08}",
            u64::from_be_bytes(keys[64..].try_into().unwrap()) % 100_000_000
        );
        let (tx, rx) = if host { (tx, rx) } else { (rx, tx) };
        Ok(Cipher {
            tx,
            rx,
            code,
            sent: 0,
            top: 0,
            seen: [0; 2048],
        })
    }
}
struct Length;
impl hkdf::KeyType for Length {
    fn len(&self) -> usize {
        72
    }
}
pub struct Cipher {
    tx: LessSafeKey,
    rx: LessSafeKey,
    pub code: String,
    sent: u64,
    top: u64,
    seen: [u64; 2048],
}
fn nonce(n: u64) -> Nonce {
    let mut b = [0; 12];
    b[4..].copy_from_slice(&n.to_be_bytes());
    Nonce::assume_unique_for_key(b)
}
impl Cipher {
    pub fn seal(&mut self, bytes: &[u8]) -> Vec<u8> {
        let mut data = Vec::with_capacity(bytes.len() + 24);
        self.seal_into(bytes, &mut data);
        data
    }
    pub fn seal_into(&mut self, bytes: &[u8], data: &mut Vec<u8>) {
        self.sent += 1;
        data.clear();
        data.extend(self.sent.to_be_bytes());
        data.extend(bytes);
        let tag = self
            .tx
            .seal_in_place_separate_tag(nonce(self.sent), Aad::empty(), &mut data[8..])
            .unwrap();
        data.extend(tag.as_ref());
    }
    pub fn open<'a>(&mut self, data: &'a mut [u8]) -> Option<&'a [u8]> {
        if data.len() < 25 {
            return None;
        }
        let n = u64::from_be_bytes(data[..8].try_into().ok()?);
        let slot = n as usize % 2048;
        if self.seen[slot] >= n || self.top.saturating_sub(n) >= 2048 {
            return None;
        }
        let msg = self
            .rx
            .open_in_place(nonce(n), Aad::empty(), &mut data[8..])
            .ok()?;
        self.top = self.top.max(n);
        self.seen[slot] = n;
        Some(msg)
    }
}
#[test]
fn private_session() {
    let a = Offer::new().unwrap();
    let b = Offer::new().unwrap();
    let p = a.public;
    let mut tx = a.pair(b.public, true, b"mode").unwrap();
    let mut rx = b.pair(p, false, b"mode").unwrap();
    assert_eq!(tx.code, rx.code);
    let mut data = tx.seal(b"abc");
    let mut copy = data.clone();
    let mut replay = data.clone();
    data[9] ^= 1;
    assert!(rx.open(&mut data).is_none());
    assert_eq!(rx.open(&mut copy), Some(b"abc".as_slice()));
    let mut early = tx.seal(b"a");
    let mut late = tx.seal(b"b");
    assert_eq!(rx.open(&mut late), Some(b"b".as_slice()));
    assert_eq!(rx.open(&mut early), Some(b"a".as_slice()));
    assert!(rx.open(&mut replay).is_none());
    let mut stale = tx.seal(b"old");
    let mut packet = Vec::with_capacity(1200);
    for i in 0u32..2048 {
        tx.seal_into(&i.to_be_bytes(), &mut packet);
        assert_eq!(rx.open(&mut packet), Some(i.to_be_bytes().as_slice()));
    }
    assert!(rx.open(&mut stale).is_none());
}

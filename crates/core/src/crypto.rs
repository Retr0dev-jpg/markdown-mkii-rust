//! Keys and ciphers for protected notes.
//!
//! One random master key encrypts every protected record with XChaCha20-Poly1305. The archive stores that key
//! only wrapped: by a key derived from the password, by the recovery code, and optionally by a key that the
//! device keeps behind Windows Hello or the Android Keystore.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use hkdf::Hkdf;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::{Error, Result};

pub type Key = Zeroizing<[u8; 32]>;

const FORMAT: u8 = 1;
const NONCE: usize = 24;
/// Plaintext is padded to this size, so a record does not reveal the exact length of a note.
const PAD: usize = 256;

pub fn random<const N: usize>() -> [u8; N] {
    let mut out = [0; N];
    getrandom::fill(&mut out).expect("the system random generator is available");
    out
}

pub fn new_key() -> Key {
    Zeroizing::new(random())
}

/// Encrypts `plain`. `context` names the record and is authenticated, so records cannot be swapped.
pub fn seal(key: &Key, context: &str, plain: &[u8]) -> Vec<u8> {
    let mut padded = Zeroizing::new(Vec::with_capacity((plain.len() + 8).next_multiple_of(PAD)));
    padded.extend_from_slice(&(plain.len() as u64).to_le_bytes());
    padded.extend_from_slice(plain);
    let size = padded.len().next_multiple_of(PAD);
    padded.resize(size, 0);

    let nonce = random::<NONCE>();
    let sealed = XChaCha20Poly1305::new_from_slice(&key[..])
        .expect("the key is 32 bytes")
        .encrypt(&XNonce::from(nonce), Payload { msg: &padded, aad: context.as_bytes() })
        .expect("the record fits the cipher limits");

    let mut out = Vec::with_capacity(1 + NONCE + sealed.len());
    out.push(FORMAT);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&sealed);
    out
}

pub fn open(key: &Key, context: &str, record: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if record.len() < 1 + NONCE || record[0] != FORMAT {
        return Err(Error::Damaged);
    }
    let nonce: [u8; NONCE] = record[1..=NONCE].try_into().map_err(|_| Error::Damaged)?;
    let mut plain = Zeroizing::new(
        XChaCha20Poly1305::new_from_slice(&key[..])
            .map_err(|_| Error::Damaged)?
            .decrypt(&XNonce::from(nonce), Payload { msg: &record[1 + NONCE..], aad: context.as_bytes() })
            .map_err(|_| Error::Damaged)?,
    );
    let header: [u8; 8] = plain.get(..8).and_then(|b| b.try_into().ok()).ok_or(Error::Damaged)?;
    let size = usize::try_from(u64::from_le_bytes(header)).map_err(|_| Error::Damaged)?;
    if size > plain.len() - 8 {
        return Err(Error::Damaged);
    }
    plain.copy_within(8..8 + size, 0);
    plain.truncate(size);
    Ok(plain)
}

pub fn open_key(key: &Key, context: &str, record: &[u8]) -> Result<Key> {
    let plain = open(key, context, record)?;
    let bytes: [u8; 32] = plain.as_slice().try_into().map_err(|_| Error::Damaged)?;
    Ok(Zeroizing::new(bytes))
}

/// Argon2id parameters, stored next to the wrapped key so they can grow later.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Kdf {
    pub memory_kib: u32,
    pub passes: u32,
    pub salt: [u8; 16],
}

impl Kdf {
    pub fn fresh() -> Self {
        Kdf { memory_kib: 64 * 1024, passes: 3, salt: random() }
    }

    pub fn derive(&self, password: &str) -> Result<Key> {
        // Values come from the archive file: refuse ones that would exhaust the memory of a phone.
        if self.memory_kib > 512 * 1024 || self.passes > 16 {
            return Err(Error::Damaged);
        }
        let params = Params::new(self.memory_kib, self.passes, 1, Some(32)).map_err(|_| Error::Damaged)?;
        let mut out = Zeroizing::new([0; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(password.as_bytes(), &self.salt, &mut out[..])
            .map_err(|_| Error::Damaged)?;
        Ok(out)
    }
}

pub const MIN_PASSWORD: usize = 10;

pub fn check_password(password: &str) -> Result<()> {
    let mut seen: Vec<char> = password.chars().collect();
    let length = seen.len();
    seen.sort_unstable();
    seen.dedup();
    if length < MIN_PASSWORD || seen.len() < 4 { Err(Error::WeakPassword) } else { Ok(()) }
}

/// Crockford's alphabet: no I, L, O or U, so a code copied by hand is hard to misread.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A 160-bit recovery code in eight groups of four characters.
pub fn recovery_code() -> Zeroizing<String> {
    let bytes = Zeroizing::new(random::<20>());
    let mut out = Zeroizing::new(String::with_capacity(39));
    let (mut buffer, mut bits, mut count) = (0u32, 0, 0);
    for &byte in bytes.iter() {
        buffer = buffer << 8 | u32::from(byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            if count > 0 && count % 4 == 0 {
                out.push('-');
            }
            out.push(char::from(ALPHABET[(buffer >> bits & 31) as usize]));
            count += 1;
        }
    }
    out
}

/// Accepts the code with any spacing, case, or the usual misreadings (O for 0, I and L for 1).
pub fn recovery_key(code: &str) -> Result<Key> {
    let mut clean = Zeroizing::new(String::with_capacity(32));
    for c in code.chars().filter(char::is_ascii_alphanumeric) {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !ALPHABET.contains(&(c as u8)) {
            return Err(Error::WrongSecret);
        }
        clean.push(c);
    }
    if clean.len() != 32 {
        return Err(Error::WrongSecret);
    }
    let mut out = Zeroizing::new([0; 32]);
    Hkdf::<Sha256>::new(None, clean.as_bytes()).expand(b"mkii recovery v1", &mut out[..]).map_err(|_| Error::WrongSecret)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_opens_only_with_its_key_and_context() {
        let key = new_key();
        for size in [0, 1, 247, 248, 249, 5000] {
            let plain = vec![7; size];
            let record = seal(&key, "note:a", &plain);
            assert_eq!(*open(&key, "note:a", &record).unwrap(), plain);
            assert!(open(&key, "note:b", &record).is_err());
            assert!(open(&new_key(), "note:a", &record).is_err());
        }
    }

    #[test]
    fn every_changed_byte_is_detected() {
        let key = new_key();
        let record = seal(&key, "x", b"testo");
        for i in 0..record.len() {
            let mut bad = record.clone();
            bad[i] ^= 1;
            assert!(open(&key, "x", &bad).is_err(), "byte {i}");
        }
        assert!(open(&key, "x", &record[..20]).is_err());
        assert!(open(&key, "x", &[]).is_err());
    }

    #[test]
    fn the_length_is_hidden_within_a_block() {
        let key = new_key();
        assert_eq!(seal(&key, "x", b"a").len(), seal(&key, "x", &[0; 200]).len());
    }

    #[test]
    fn a_recovery_code_survives_retyping() {
        let code = recovery_code();
        assert_eq!(code.len(), 39);
        let key = recovery_key(&code).unwrap();
        let typed = code.to_lowercase().replace('-', " ").replace('0', "o").replace('1', "l");
        assert_eq!(*recovery_key(&typed).unwrap(), *key);
        assert!(recovery_key(&code[1..]).is_err());
        assert_ne!(*recovery_key(&recovery_code()).unwrap(), *key);
    }

    #[test]
    fn weak_passwords_are_refused() {
        assert!(check_password("corta").is_err());
        assert!(check_password("aaaaaaaaaaaa").is_err());
        assert!(check_password("cavallo blu").is_ok());
    }

    #[test]
    fn hostile_kdf_parameters_are_refused() {
        let kdf = Kdf { memory_kib: u32::MAX, passes: 3, salt: [0; 16] };
        assert!(kdf.derive("password").is_err());
    }
}

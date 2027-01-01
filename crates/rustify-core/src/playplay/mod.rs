//! PlayPlay audio decryption engine (license response -> key -> stream cipher).
//!
//! PlayPlay v5 token `029e6d79cfb7820ca6c35972d33c442a` is still accepted by
//! the live backend. The Windows Spotify client's key-derivation, context
//! initialization, seek and reseed routines are executed by our own lifted
//! interpreter in `winvm`; the block transform is a clean implementation using
//! the fixed tables in `data/win_tables.bin`. See `data/NOTICE.md`.

mod block;
mod winvm;

use std::fmt;

/// PlayPlay protocol constants accepted by the live backend.
pub const PLAYPLAY_VERSION: i32 = 5;
pub const PLAYPLAY_TOKEN: [u8; 16] = [
    0x02, 0x9e, 0x6d, 0x79, 0xcf, 0xb7, 0x82, 0x0c,
    0xa6, 0xc3, 0x59, 0x72, 0xd3, 0x3c, 0x44, 0x2a,
];

#[derive(Debug, Clone)]
pub struct PlayPlayError(pub String);

impl fmt::Display for PlayPlayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for PlayPlayError {}

impl From<String> for PlayPlayError {
    fn from(s: String) -> Self {
        Self(s)
    }
}

struct Cipher {
    state: [u8; 0x2e8],
    keystream: [u8; 16],
    block: u64,
}

pub struct PlayPlayEngine {
    cipher: Option<Cipher>,
}

/// Start loading the lifted PlayPlay resources before a fetch needs them.
pub(crate) fn preload() {
    winvm::preload();
}

fn parse_license(response: &[u8]) -> Result<([u8; 16], [u8; 4]), PlayPlayError> {
    if response.len() != 24 {
        return Err(PlayPlayError(format!(
            "expected a 24-byte PlayPlay response, got {}",
            response.len()
        )));
    }
    let mut field1 = None;
    let mut field2 = None;
    let mut pos = 0usize;
    while pos < response.len() {
        let tag = response[pos];
        pos += 1;
        let field = tag >> 3;
        let wire = tag & 7;
        if wire != 2 {
            return Err(PlayPlayError("invalid PlayPlay response field".into()));
        }
        let len = *response
            .get(pos)
            .ok_or_else(|| PlayPlayError("truncated PlayPlay response".into()))?
            as usize;
        pos += 1;
        let end = pos
            .checked_add(len)
            .filter(|&end| end <= response.len())
            .ok_or_else(|| PlayPlayError("truncated PlayPlay response".into()))?;
        match field {
            1 if len == 16 && field1.is_none() => {
                field1 = Some(response[pos..end].try_into().unwrap());
            }
            2 if len == 4 && field2.is_none() => {
                field2 = Some(response[pos..end].try_into().unwrap());
            }
            _ => return Err(PlayPlayError("invalid PlayPlay response field".into())),
        }
        pos = end;
    }
    let field1 = field1.ok_or_else(|| PlayPlayError("missing PlayPlay key field".into()))?;
    let field2 = field2.ok_or_else(|| PlayPlayError("missing PlayPlay token field".into()))?;
    Ok((field1, field2))
}

impl Cipher {
    fn seek(&mut self, block: u64) -> Result<(), PlayPlayError> {
        winvm::seek_state(&mut self.state, block).map_err(PlayPlayError)?;
        block::block_transform(&self.state, &mut self.keystream);
        self.block = block;
        Ok(())
    }

    fn next_block(&mut self) -> Result<(), PlayPlayError> {
        if block::advance(&mut self.state) {
            winvm::reseed_state(&mut self.state).map_err(PlayPlayError)?;
        }
        block::block_transform(&self.state, &mut self.keystream);
        self.block = self.block.wrapping_add(1);
        Ok(())
    }

    fn decrypt(&mut self, offset: u64, data: &mut [u8]) -> Result<(), PlayPlayError> {
        if data.is_empty() {
            return Ok(());
        }
        let block = offset >> 4;
        if block != self.block {
            self.seek(block)?;
        }
        let mut position = (offset & 15) as usize;
        let mut pos = 0usize;
        while pos < data.len() {
            let available = 16 - position;
            let count = available.min(data.len() - pos);
            for i in 0..count {
                data[pos + i] ^= self.keystream[position + i];
            }
            pos += count;
            position = 0;
            if pos < data.len() {
                self.next_block()?;
            }
        }
        Ok(())
    }
}

impl PlayPlayEngine {
    pub fn new() -> Result<Self, PlayPlayError> {
        Ok(Self { cipher: None })
    }

    /// Derive the 28-byte PlayPlay key record from the 24-byte license response.
    pub fn derive(&mut self, response: &[u8]) -> Result<[u8; 28], PlayPlayError> {
        let (field1, field2) = parse_license(response)?;
        winvm::derive_record(&field1, &field2).map_err(PlayPlayError)
    }

    pub fn init_cipher(&mut self, key: &[u8; 28]) -> Result<(), PlayPlayError> {
        let state = winvm::init_state(key).map_err(PlayPlayError)?;
        let mut keystream = [0u8; 16];
        block::block_transform(&state, &mut keystream);
        // The initial state is already positioned at block 0.
        self.cipher = Some(Cipher {
            state,
            keystream,
            block: 0,
        });
        Ok(())
    }

    pub fn decrypt(&mut self, offset: u64, data: &mut [u8]) -> Result<(), PlayPlayError> {
        let cipher = self
            .cipher
            .as_mut()
            .ok_or_else(|| PlayPlayError("cipher is not initialized".into()))?;
        cipher.decrypt(offset, data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cipher_hex(s: &str) -> Vec<u8> {
        let b = s.as_bytes();
        (0..b.len() / 2)
            .map(|i| u8::from_str_radix(std::str::from_utf8(&b[i * 2..i * 2 + 2]).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn engine_reference_vector() {
        let response = cipher_hex("0a10000102030405060708090a0b0c0d0e0f120401000000");
        let mut engine = PlayPlayEngine::new().unwrap();
        let key = engine.derive(&response).unwrap();
        assert_eq!(
            key.to_vec(),
            cipher_hex("ba3c57099cac756d38a07cbce1b51b2b6575815b81cc0fc601000000")
        );
        engine.init_cipher(&key).unwrap();
        let mut data: Vec<u8> = (0..64).map(|i| (i * 3) as u8).collect();
        engine.decrypt(0, &mut data).unwrap();
        assert_eq!(
            data,
            cipher_hex("bd0a1db18d9fd3189a40238c5ea0fef492355b6a234cd1ab8488cf0f897c0825816a19cb5b11c9373bd60eb185fa9ee9f6516ccec33fcdcd4409b3b7f5a1eb40")
        );
    }

    #[test]
    fn seek_and_piecewise_match_sequential() {
        let response = cipher_hex("0a10000102030405060708090a0b0c0d0e0f120401000000");
        let total = 1_100_000usize;
        let original: Vec<u8> = (0..total).map(|i| ((i * 31 + 7) & 0xff) as u8).collect();

        let mut e1 = PlayPlayEngine::new().unwrap();
        let key1 = e1.derive(&response).unwrap();
        e1.init_cipher(&key1).unwrap();
        let mut whole = original.clone();
        e1.decrypt(0, &mut whole).unwrap();

        let mut e2 = PlayPlayEngine::new().unwrap();
        let key2 = e2.derive(&response).unwrap();
        assert_eq!(key1, key2);
        e2.init_cipher(&key2).unwrap();

        // Random offsets, unaligned lengths, jumping forward and backward, and
        // crossing the block-transform boundary must all match sequential output.
        let plan: Vec<(usize, usize)> = vec![
            (900_000, 13_337),
            (17, 500),
            (1_099_000, 999),
            (1_000, 500_000),
            (0, 16),
            (1_002, 700_000),
            (500_000, 400_000),
        ];
        for (pos, len) in plan {
            if pos >= total {
                continue;
            }
            let end = (pos + len).min(total);
            let mut buf = original[pos..end].to_vec();
            e2.decrypt(pos as u64, &mut buf).unwrap();
            assert_eq!(buf, whole[pos..end], "mismatch at offset {pos} len {}", end - pos);
        }
    }

    #[test]
    fn empty_decrypt_and_invalid_inputs() {
        let mut engine = PlayPlayEngine::new().unwrap();
        assert!(engine.decrypt(0, &mut []).is_err());
        assert!(engine.derive(&[0u8; 23]).is_err());
        assert!(engine.derive(&[0u8; 24]).is_err());
        let response = cipher_hex("0a10000102030405060708090a0b0c0d0e0f120401000000");
        let key = engine.derive(&response).unwrap();
        engine.init_cipher(&key).unwrap();
        engine.decrypt(12345, &mut []).unwrap();
    }

    #[test]
    fn live_playplay_vector() {
        let field1: [u8; 16] = cipher_hex("811d2d23806c69f38632ac23c4014dd2")
            .try_into()
            .unwrap();
        let record = winvm::derive_record(&field1, &[0, 0, 0, 0]).unwrap();
        assert_eq!(
            record.to_vec(),
            cipher_hex("ba3c57099cac756d7955ddfd44af683526107de96ec8cf3b01000000")
        );
        let state = winvm::init_state(&record).unwrap();
        assert_eq!(
            &state[..16],
            cipher_hex("0359497501dca72e0287c28ade296cdd").as_slice()
        );
        let mut out = [0u8; 16];
        block::block_transform(&state, &mut out);
        assert_eq!(out.to_vec(), cipher_hex("1e28e62da2708d0963be8b62ba0bfe4e"));
    }

    #[test]
    fn live_record_stream_vector() {
        let response = cipher_hex("0a10811d2d23806c69f38632ac23c4014dd21204b91876be");
        let mut engine = PlayPlayEngine::new().unwrap();
        let record = engine.derive(&response).unwrap();
        assert_eq!(
            record.to_vec(),
            cipher_hex("ba3c57099cac756d7955ddfd44af683526107de96ec8cf3b01000000")
        );
        engine.init_cipher(&record).unwrap();
        let mut data: Vec<u8> = (0..64).map(|i| (i * 3) as u8).collect();
        engine.decrypt(0, &mut data).unwrap();
        assert_eq!(
            data,
            cipher_hex("1e2be024ae7f9f1c7ba595439e2cd463b626e232e8dd57469424f4f4d5aec46bbf54ca077664bbd9e30c838f5b4b2dc77250f49ab36f68ad435f883d41828c43")
        );
    }
}

/// Default 8-byte rolling XOR key shared by server (`StreamProcessor.KEY`) and client (`ByteSocket.KEY`).
pub const DEFAULT_KEY: [u8; 8] = [174, 191, 86, 120, 171, 205, 239, 241];

/// Rolling XOR stream cipher used by DDTank's game socket.
///
/// Each direction (send / receive) maintains an independent 8-byte key that mutates
/// on every byte encrypted/decrypted. Calling [`CipherState::set_key`] resets both keys
/// (used right after sending the RSA-encrypted `LOGIN` packet).
#[derive(Debug, Clone)]
pub struct CipherState {
    pub send_key: [u8; 8],
    pub recv_key: [u8; 8],
    pub encrypted: bool,
}

impl Default for CipherState {
    fn default() -> Self {
        Self::new(true)
    }
}

impl CipherState {
    pub fn new(encrypted: bool) -> Self {
        Self {
            send_key: DEFAULT_KEY,
            recv_key: DEFAULT_KEY,
            encrypted,
        }
    }

    pub fn reset_key(&mut self) {
        self.send_key = DEFAULT_KEY;
        self.recv_key = DEFAULT_KEY;
    }

    pub fn set_key(&mut self, key: [u8; 8]) {
        self.send_key = key;
        self.recv_key = key;
    }

    /// Encrypts a full packet buffer in-place, updating `send_key`.
    pub fn encrypt_in_place(&mut self, buf: &mut [u8]) {
        if !self.encrypted || buf.is_empty() {
            return;
        }
        encrypt_with_key(buf, &mut self.send_key);
    }

    /// Decrypts a full packet slice into a new `Vec<u8>`, updating `recv_key`.
    pub fn decrypt_packet(&mut self, src: &[u8]) -> Vec<u8> {
        if !self.encrypted {
            return src.to_vec();
        }
        decrypt_with_key(src, &mut self.recv_key)
    }

    /// Peeks the first 4 bytes (magic + length) without mutating `recv_key`.
    pub fn peek_header(&self, src: &[u8]) -> Option<(u16, u16)> {
        if src.len() < 4 {
            return None;
        }
        let h = if self.encrypted {
            let mut key_copy = self.recv_key;
            decrypt_with_key(&src[..4], &mut key_copy)
        } else {
            src[..4].to_vec()
        };
        let magic = u16::from_be_bytes([h[0], h[1]]);
        let len = u16::from_be_bytes([h[2], h[3]]);
        Some((magic, len))
    }
}

/// Encrypts `buf` in-place matching `ByteSocket.as` / `PacketIn.CopyTo3`.
pub fn encrypt_with_key(buf: &mut [u8], key: &mut [u8; 8]) {
    if buf.is_empty() {
        return;
    }
    buf[0] ^= key[0];
    for i in 1..buf.len() {
        let prev = buf[i - 1];
        key[i % 8] = key[i % 8].wrapping_add(prev) ^ (i as u8);
        buf[i] = (buf[i] ^ key[i % 8]).wrapping_add(prev);
    }
}

/// Decrypts `src` matching `StreamProcessor.decryptBytes` / `PacketIn.CopyFrom3`.
pub fn decrypt_with_key(src: &[u8], key: &mut [u8; 8]) -> Vec<u8> {
    let mut dst = vec![0u8; src.len()];
    if src.is_empty() {
        return dst;
    }
    dst[0] = src[0] ^ key[0];
    for i in 1..src.len() {
        let prev = src[i - 1];
        key[i % 8] = key[i % 8].wrapping_add(prev) ^ (i as u8);
        dst[i] = src[i].wrapping_sub(prev) ^ key[i % 8];
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_multiple_packets_and_long_payload() {
        let mut client = CipherState::new(true);
        let mut server = CipherState::new(true);

        for size in [20usize, 37, 255, 256, 300, 1024] {
            let mut plain = vec![0u8; size];
            plain[0..2].copy_from_slice(&29099u16.to_be_bytes());
            plain[2..4].copy_from_slice(&(size as u16).to_be_bytes());
            for (i, b) in plain[4..].iter_mut().enumerate() {
                *b = ((i * 31 + size) & 0xFF) as u8;
            }

            let mut wire = plain.clone();
            client.encrypt_in_place(&mut wire);
            assert_ne!(wire, plain);

            let (magic, len) = server.peek_header(&wire).unwrap();
            assert_eq!(magic, 29099);
            assert_eq!(len as usize, size);

            let decoded = server.decrypt_packet(&wire);
            assert_eq!(decoded, plain);
        }
    }

    #[test]
    fn key_rotation_stays_in_sync() {
        let mut a = CipherState::new(true);
        let mut b = CipherState::new(true);
        let session_key = [11, 22, 33, 44, 55, 66, 77, 88];
        a.set_key(session_key);
        b.set_key(session_key);

        let mut wire = b"hello ddtank rust client!".to_vec();
        a.encrypt_in_place(&mut wire);
        let out = b.decrypt_packet(&wire);
        assert_eq!(out, b"hello ddtank rust client!");
    }
}

use crate::ProtoError;

/// Packet header magic (`PackageOut.HEADER` / `GSPacketIn.HEADER`).
pub const HEADER_MAGIC: u16 = 29099; // 0x71AB

/// Fixed packet header size in bytes.
pub const HEADER_SIZE: usize = 20;

/// Maximum packet size accepted by the server (`StreamProcessor.ReceiveBytes`).
pub const MAX_PACKET_SIZE: usize = 8192;

/// Date/time tuple serialized as 7 bytes: `u16 year, u8 month, u8 day, u8 hour, u8 minute, u8 second`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PacketDateTime {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// Computes DDTank's 16-bit packet checksum over bytes `[6..len]`.
pub fn checksum(buf: &[u8]) -> u16 {
    let mut sum: u16 = 119;
    for &b in buf.get(6..).unwrap_or(&[]) {
        sum = sum.wrapping_add(b as u16);
    }
    sum & 0x7F7F
}

/// Outbound packet builder (equivalent to AS3 `PackageOut`).
#[derive(Debug, Clone)]
pub struct PackageOut {
    pub code: u16,
    pub client_id: i32,
    pub param1: i32,
    pub param2: i32,
    body: Vec<u8>,
}

impl PackageOut {
    pub fn new(code: u16) -> Self {
        Self::with_params(code, 0, 0, 0)
    }

    pub fn with_params(code: u16, client_id: i32, param1: i32, param2: i32) -> Self {
        Self {
            code,
            client_id,
            param1,
            param2,
            body: Vec::with_capacity(64),
        }
    }

    pub fn write_bool(&mut self, v: bool) {
        self.body.push(u8::from(v));
    }

    pub fn write_u8(&mut self, v: u8) {
        self.body.push(v);
    }

    pub fn write_i16(&mut self, v: i16) {
        self.body.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_u16(&mut self, v: u16) {
        self.body.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_i32(&mut self, v: i32) {
        self.body.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_u32(&mut self, v: u32) {
        self.body.extend_from_slice(&v.to_be_bytes());
    }

    pub fn write_bytes(&mut self, data: &[u8]) {
        self.body.extend_from_slice(data);
    }

    /// Writes a length-prefixed UTF-8 string (`u16` BE byte length + bytes), matching AS3 `ByteArray.writeUTF`.
    pub fn write_utf(&mut self, s: &str) {
        let bytes = s.as_bytes();
        self.write_u16(bytes.len() as u16);
        self.body.extend_from_slice(bytes);
    }

    pub fn write_date(&mut self, dt: PacketDateTime) {
        self.write_u16(dt.year);
        self.write_u8(dt.month);
        self.write_u8(dt.day);
        self.write_u8(dt.hour);
        self.write_u8(dt.minute);
        self.write_u8(dt.second);
    }

    /// Serializes header + body with length and checksum filled in (unencrypted).
    pub fn pack(&self) -> Result<Vec<u8>, ProtoError> {
        let total = HEADER_SIZE + self.body.len();
        if total > u16::MAX as usize {
            return Err(ProtoError::PacketTooLarge(total));
        }
        let mut buf = Vec::with_capacity(total);
        buf.extend_from_slice(&HEADER_MAGIC.to_be_bytes());
        buf.extend_from_slice(&(total as u16).to_be_bytes());
        buf.extend_from_slice(&0u16.to_be_bytes()); // checksum placeholder
        buf.extend_from_slice(&self.code.to_be_bytes());
        buf.extend_from_slice(&self.client_id.to_be_bytes());
        buf.extend_from_slice(&self.param1.to_be_bytes());
        buf.extend_from_slice(&self.param2.to_be_bytes());
        buf.extend_from_slice(&self.body);

        let csum = checksum(&buf);
        buf[4..6].copy_from_slice(&csum.to_be_bytes());
        Ok(buf)
    }
}

/// Inbound packet reader (equivalent to AS3 `PackageIn` / C# `GSPacketIn`).
#[derive(Debug, Clone)]
pub struct PackageIn {
    pub length: u16,
    pub checksum: u16,
    pub code: u16,
    pub client_id: i32,
    pub param1: i32,
    pub param2: i32,
    buf: Vec<u8>,
    pos: usize,
}

impl PackageIn {
    /// Parses a decrypted packet buffer (must include the 20-byte header).
    pub fn from_decrypted(buf: Vec<u8>) -> Result<Self, ProtoError> {
        if buf.len() < HEADER_SIZE {
            return Err(ProtoError::UnexpectedEof);
        }
        let magic = u16::from_be_bytes([buf[0], buf[1]]);
        if magic != HEADER_MAGIC {
            return Err(ProtoError::InvalidMagic(magic));
        }
        let length = u16::from_be_bytes([buf[2], buf[3]]);
        let csum = u16::from_be_bytes([buf[4], buf[5]]);
        let code = u16::from_be_bytes([buf[6], buf[7]]);
        let client_id = i32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let param1 = i32::from_be_bytes([buf[12], buf[13], buf[14], buf[15]]);
        let param2 = i32::from_be_bytes([buf[16], buf[17], buf[18], buf[19]]);

        Ok(Self {
            length,
            checksum: csum,
            code,
            client_id,
            param1,
            param2,
            buf,
            pos: HEADER_SIZE,
        })
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    pub fn body(&self) -> &[u8] {
        &self.buf[HEADER_SIZE..]
    }

    pub fn read_bool(&mut self) -> Result<bool, ProtoError> {
        Ok(self.read_u8()? != 0)
    }

    pub fn read_u8(&mut self) -> Result<u8, ProtoError> {
        let b = *self.buf.get(self.pos).ok_or(ProtoError::UnexpectedEof)?;
        self.pos += 1;
        Ok(b)
    }

    pub fn read_i16(&mut self) -> Result<i16, ProtoError> {
        let bytes = self.read_exact(2)?;
        Ok(i16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_u16(&mut self) -> Result<u16, ProtoError> {
        let bytes = self.read_exact(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_i32(&mut self) -> Result<i32, ProtoError> {
        let bytes = self.read_exact(4)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_u32(&mut self) -> Result<u32, ProtoError> {
        let bytes = self.read_exact(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_exact(&mut self, n: usize) -> Result<&[u8], ProtoError> {
        if self.pos + n > self.buf.len() {
            return Err(ProtoError::UnexpectedEof);
        }
        let slice = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(slice)
    }

    /// Reads a `u16` length-prefixed UTF-8 string and strips trailing NULs (matching `PacketIn.WriteString`).
    pub fn read_utf(&mut self) -> Result<String, ProtoError> {
        let len = self.read_u16()? as usize;
        let bytes = self.read_exact(len)?;
        let s = String::from_utf8_lossy(bytes).replace('\0', "");
        Ok(s)
    }

    pub fn read_date(&mut self) -> Result<PacketDateTime, ProtoError> {
        Ok(PacketDateTime {
            year: self.read_u16()?,
            month: self.read_u8()?,
            day: self.read_u8()?,
            hour: self.read_u8()?,
            minute: self.read_u8()?,
            second: self.read_u8()?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_and_parse_roundtrip() {
        let mut out = PackageOut::with_params(4, 123, 7, -1);
        out.write_bool(true);
        out.write_i32(42);
        out.write_utf("xin chào");
        let raw = out.pack().unwrap();

        let mut pkt = PackageIn::from_decrypted(raw).unwrap();
        assert_eq!(pkt.code, 4);
        assert_eq!(pkt.client_id, 123);
        assert_eq!(pkt.param1, 7);
        assert_eq!(pkt.param2, -1);
        assert!(pkt.read_bool().unwrap());
        assert_eq!(pkt.read_i32().unwrap(), 42);
        assert_eq!(pkt.read_utf().unwrap(), "xin chào");
        assert_eq!(pkt.remaining(), 0);
    }
}

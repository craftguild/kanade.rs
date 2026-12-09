//! Versioned raw RTL-SDR I/Q frames shared by the server and browser.
#![forbid(unsafe_code)]

pub const HEADER_LEN: usize = 40;
pub const MAX_SAMPLES: usize = 32_768;
pub const DISCONTINUITY: u16 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    pub flags: u16,
    pub generation: u32,
    pub sample_rate: u32,
    pub center_hz: u64,
    pub sequence: u64,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum FrameError {
    #[error("Invalid IQ frame header or protocol version")]
    Header,
    #[error("Invalid IQ frame length")]
    Length,
    #[error("Unsupported sample rate or center frequency")]
    Configuration,
}

pub struct Frame<'a> {
    pub header: Header,
    pub iq: &'a [u8],
}

impl Header {
    pub fn encode(self, iq: &[u8]) -> Result<Vec<u8>, FrameError> {
        validate(self, iq.len())?;
        let mut out = Vec::with_capacity(HEADER_LEN + iq.len());
        out.extend_from_slice(b"SDR1");
        out.extend_from_slice(&1_u16.to_le_bytes());
        out.extend_from_slice(&self.flags.to_le_bytes());
        out.extend_from_slice(&self.generation.to_le_bytes());
        out.extend_from_slice(&self.sample_rate.to_le_bytes());
        out.extend_from_slice(&self.center_hz.to_le_bytes());
        out.extend_from_slice(&self.sequence.to_le_bytes());
        out.extend_from_slice(&((iq.len() / 2) as u32).to_le_bytes());
        out.extend_from_slice(&0_u32.to_le_bytes());
        out.extend_from_slice(iq);
        Ok(out)
    }
}

impl<'a> Frame<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Self, FrameError> {
        if bytes.len() < HEADER_LEN || &bytes[..4] != b"SDR1" || u16_at(bytes, 4) != 1 {
            return Err(FrameError::Header);
        }
        if u32_at(bytes, 36) != 0 || u16_at(bytes, 6) & !DISCONTINUITY != 0 {
            return Err(FrameError::Header);
        }
        let header = Header {
            flags: u16_at(bytes, 6),
            generation: u32_at(bytes, 8),
            sample_rate: u32_at(bytes, 12),
            center_hz: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
            sequence: u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
        };
        let iq = &bytes[HEADER_LEN..];
        validate(header, iq.len())?;
        if u32_at(bytes, 32) as usize != iq.len() / 2 {
            return Err(FrameError::Length);
        }
        Ok(Self { header, iq })
    }
}

fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

fn validate(header: Header, len: usize) -> Result<(), FrameError> {
    if len == 0 || !len.is_multiple_of(2) || len / 2 > MAX_SAMPLES {
        return Err(FrameError::Length);
    }
    if !(900_001..=2_400_000).contains(&header.sample_rate)
        || !(100_000..=1_766_000_000).contains(&header.center_hz)
    {
        return Err(FrameError::Configuration);
    }
    Ok(())
}

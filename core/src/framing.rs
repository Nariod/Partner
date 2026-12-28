use crate::{model::Document, Error, Result};
use std::io::Read;
use zeroize::Zeroizing;

pub const MAGIC: &[u8; 7] = b"PARTNER";
pub const FORMAT_VERSION: u8 = 1;

const ZSTD_LEVEL: i32 = 6;

/// Defense-in-depth cap on the decompressed payload (the plaintext is
/// AEAD-authenticated by age before we get here; this guards runaway allocs).
const MAX_PAYLOAD: u64 = 512 * 1024 * 1024;

pub fn frame(doc: &Document) -> Result<Vec<u8>> {
    let plain = Zeroizing::new(postcard::to_allocvec(doc)?);
    let mut out = Vec::with_capacity(plain.len() / 2 + 16);
    out.extend_from_slice(MAGIC);
    out.push(FORMAT_VERSION);
    out.extend_from_slice(&zstd::encode_all(&plain[..], ZSTD_LEVEL)?);
    Ok(out)
}

pub fn unframe(bytes: &[u8]) -> Result<Document> {
    if bytes.len() < 8 || &bytes[..7] != MAGIC {
        return Err(Error::Format("not a Partner payload (bad magic)".into()));
    }
    let version = bytes[7];
    if version != FORMAT_VERSION {
        return Err(Error::Format(format!(
            "unsupported payload version {version}"
        )));
    }
    let decoder = zstd::stream::read::Decoder::new(&bytes[8..])?;
    let mut raw = Vec::new();
    decoder.take(MAX_PAYLOAD + 1).read_to_end(&mut raw)?;
    if raw.len() as u64 > MAX_PAYLOAD {
        return Err(Error::Format("payload too large".into()));
    }
    let plain = Zeroizing::new(raw);
    let doc: Document = postcard::from_bytes(&plain)?;
    Ok(doc)
}

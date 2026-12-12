//! Chrome native messaging's framing: a 4-byte length in this machine's byte order, then UTF-8 JSON.
//! The local socket between the two processes uses the same framing.
use serde_json::Value;
use std::io::{self, Read, Write};

/// Chrome → helper messages may be up to 64 MiB (helper → Chrome: 1 MB; paged answers stay far below).
pub const MAX_MESSAGE: u32 = 64 * 1024 * 1024;

pub fn write(w: &mut impl Write, msg: &Value) -> io::Result<()> {
    let body = serde_json::to_vec(msg)?;
    let len = u32::try_from(body.len()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "message too large"))?;
    let mut buf = Vec::with_capacity(4 + body.len());
    buf.extend_from_slice(&len.to_ne_bytes());
    buf.extend_from_slice(&body);
    w.write_all(&buf)?; // one write: concurrent writers are serialised by their callers' locks
    w.flush()
}

/// The next message; `None` when the other side closed cleanly between messages.
pub fn read(r: &mut impl Read) -> io::Result<Option<Value>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        other => other?,
    }
    let n = u32::from_ne_bytes(len);
    if n > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("message too large ({n} bytes)")));
    }
    let mut body = vec![0u8; n as usize];
    r.read_exact(&mut body)?;
    Ok(Some(serde_json::from_slice(&body)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Hands out its bytes a few at a time, as a pipe may.
    struct Trickle(Vec<u8>, usize);
    impl Read for Trickle {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let n = buf.len().min(3).min(self.0.len() - self.1);
            buf[..n].copy_from_slice(&self.0[self.1..self.1 + n]);
            self.1 += n;
            Ok(n)
        }
    }

    #[test]
    fn round_trip_split_reads_and_limits() {
        let mut bytes = Vec::new();
        write(&mut bytes, &json!({"id": 1, "query": "räte"})).unwrap();
        write(&mut bytes, &json!({"id": 2})).unwrap();
        assert_eq!(u32::from_ne_bytes(bytes[..4].try_into().unwrap()) as usize, serde_json::to_vec(&json!({"id": 1, "query": "räte"})).unwrap().len());
        let mut r = Trickle(bytes, 0);
        assert_eq!(read(&mut r).unwrap(), Some(json!({"id": 1, "query": "räte"})));
        assert_eq!(read(&mut r).unwrap(), Some(json!({"id": 2})));
        assert_eq!(read(&mut r).unwrap(), None);
        let huge = (MAX_MESSAGE + 1).to_ne_bytes();
        assert!(read(&mut &huge[..]).unwrap_err().to_string().contains("too large"));
        assert!(read(&mut &[5u8, 0, 0, 0, b'{'][..]).is_err()); // cut off mid-message
    }
}

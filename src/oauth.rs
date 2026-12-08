//! OAuth helpers shared by the Google and GitLab sign-ins (spec GLB, design
//! D6): PKCE (RFC 7636), base64url, query parameters, and the loopback
//! listener that receives the authorization code from the default browser
//! (RFC 8252, section 7.3).
//!
//! Self-contained: also compiled by the probes in `examples/`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use windows::Win32::Security::Cryptography::{
    BCRYPT_SHA256_ALG_HANDLE, BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, BCryptHash,
};

/// How long the browser sign-in is waited for.
pub const SIGN_IN_WAIT: Duration = Duration::from_secs(5 * 60);

/// Why no authorization code came back.
#[derive(Debug)]
pub enum CodeError {
    /// No answer from the browser in time.
    TimedOut,
    /// The caller gave up the wait (see `receive_code`).
    Cancelled,
    /// The redirect carried `error=<value>` (e.g. `access_denied`).
    Refused(String),
    Failed(String),
}

impl std::fmt::Display for CodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TimedOut => f.write_str("no answer from the browser"),
            Self::Cancelled => f.write_str("sign-in cancelled"),
            Self::Refused(error) => write!(f, "refused: {error}"),
            Self::Failed(message) => f.write_str(message),
        }
    }
}

/// PKCE verifier and its `S256` challenge, and a random `state`.
pub struct Pkce {
    pub verifier: String,
    pub challenge: String,
    pub state: String,
}

impl Pkce {
    pub fn new() -> Result<Self, String> {
        let verifier = base64url(&random::<32>()?);
        let challenge = base64url(&sha256(verifier.as_bytes())?);
        let state = base64url(&random::<16>()?);
        Ok(Self { verifier, challenge, state })
    }
}

/// Waits on `listener` for the browser's redirect with the matching `state`,
/// answers it with a short page naming the service, and returns the code.
/// `thread`: name of the short-lived thread that ends the wait at
/// `SIGN_IN_WAIT`. `cancel`: once set, the next connection to the listener
/// ends the wait, so that the port is freed (see `wake`).
pub fn receive_code(
    listener: &TcpListener,
    state: &str,
    name: &str,
    thread: &str,
    cancel: &AtomicBool,
) -> Result<String, CodeError> {
    let failed = |error: std::io::Error| CodeError::Failed(error.to_string());
    let deadline = Instant::now() + SIGN_IN_WAIT;
    // `accept` has no timeout: a short-lived thread wakes it up at the
    // deadline, unless the sign-in ends first (the sender is dropped).
    let (stop, stopped) = mpsc::channel::<()>();
    let address = listener.local_addr().map_err(failed)?;
    std::thread::Builder::new()
        .name(thread.into())
        .spawn(move || {
            if let Err(mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(SIGN_IN_WAIT) {
                let _ = TcpStream::connect(address);
            }
        })
        .map_err(failed)?;
    let result = loop {
        let (mut stream, _) = listener.accept().map_err(failed)?;
        if cancel.load(Ordering::Acquire) {
            break Err(CodeError::Cancelled);
        }
        if Instant::now() >= deadline {
            break Err(CodeError::TimedOut);
        }
        let Some(query) = read_query(&mut stream) else { continue };
        let value = |name: &str| parameter(&query, name);
        if value("state").as_deref() != Some(state) {
            continue;
        }
        let result = match (value("code"), value("error")) {
            (Some(code), _) => Ok(code),
            (None, Some(error)) => Err(CodeError::Refused(error)),
            (None, None) => Err(CodeError::Failed("no code".into())),
        };
        let page = match result {
            Ok(_) => format!("Notch is signed in to {name}. You can close this tab and go back to Notch."),
            Err(_) => format!("Notch could not sign in to {name}. You can close this tab."),
        };
        answer(&mut stream, &page);
        break result;
    };
    drop(stop);
    result
}

/// Gives up a `receive_code` wait on the loopback `port`: sets `cancel`, then
/// connects to the port to wake `accept`.
pub fn wake(cancel: &AtomicBool, port: u16) {
    cancel.store(true, Ordering::Release);
    let _ = TcpStream::connect(("127.0.0.1", port));
}

/// Query string of the request line `GET /…?… HTTP/1.1`.
fn read_query(stream: &mut TcpStream) -> Option<String> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut request = Vec::new();
    let mut buffer = [0u8; 2048];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < 16 * 1024 {
        let read = stream.read(&mut buffer).ok().filter(|read| *read > 0)?;
        request.extend_from_slice(&buffer[..read]);
    }
    let text = String::from_utf8(request).ok()?;
    let target = text.lines().next()?.strip_prefix("GET ")?.split(' ').next()?;
    Some(target.split_once('?').map(|(_, query)| query.to_string()).unwrap_or_default())
}

fn answer(stream: &mut TcpStream, message: &str) {
    let page = format!("<!DOCTYPE html><html><head><meta charset=\"utf-8\"><title>Notch</title></head><body><p>{message}</p></body></html>");
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

pub fn random<const N: usize>() -> Result<[u8; N], String> {
    let mut bytes = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok().map_err(|e| e.to_string())?;
    Ok(bytes)
}

pub fn sha256(data: &[u8]) -> Result<[u8; 32], String> {
    let mut hash = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, data, &mut hash) }.ok().map_err(|e| e.to_string())?;
    Ok(hash)
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64url without padding (RFC 4648, section 5), as PKCE requires.
pub fn base64url(data: &[u8]) -> String {
    let mut text = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let bits = chunk.iter().enumerate().fold(0u32, |bits, (i, byte)| bits | u32::from(*byte) << (16 - 8 * i));
        for i in 0..=chunk.len() {
            text.push(ALPHABET[(bits >> (18 - 6 * i) & 0x3F) as usize] as char);
        }
    }
    text
}

/// Decodes base64url with or without padding; `None` on any other character.
pub fn base64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut data = Vec::with_capacity(text.len() * 3 / 4);
    let (mut bits, mut count) = (0u32, 0u32);
    for byte in text.trim_end_matches('=').bytes() {
        let value = ALPHABET.iter().position(|c| *c == byte)? as u32;
        bits = bits << 6 | value;
        count += 6;
        if count >= 8 {
            count -= 8;
            data.push((bits >> count) as u8);
        }
    }
    Some(data)
}

/// Percent-encoding of a query value: everything but the unreserved characters.
pub fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (byte as char).to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

/// Decoded value of `name` in a query string.
pub fn parameter(query: &str, name: &str) -> Option<String> {
    let raw = query.split('&').find_map(|pair| pair.strip_prefix(name)?.strip_prefix('='))?;
    let bytes = raw.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?;
                decoded.push(u8::from_str_radix(hex, 16).ok()?);
                i += 3;
            }
            b'+' => {
                decoded.push(b' ');
                i += 1;
            }
            byte => {
                decoded.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_wait_frees_the_port() {
        // GLB AC31: disabling the component during a browser sign-in frees
        // the loopback port, so that "Add account" can start again at once.
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let cancel = std::sync::Arc::new(AtomicBool::new(false));
        let waiting = {
            let cancel = cancel.clone();
            std::thread::spawn(move || receive_code(&listener, "state", "GitLab", "test-timeout", &cancel))
        };
        wake(&cancel, port);
        assert!(matches!(waiting.join().unwrap(), Err(CodeError::Cancelled)));
        assert!(TcpListener::bind(("127.0.0.1", port)).is_ok());
    }

    #[test]
    fn base64url_without_padding() {
        // RFC 4648, section 10, in the URL-safe alphabet.
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(b"foobar"), "Zm9vYmFy");
        assert_eq!(base64url(&[0xFB, 0xFF]), "-_8");
    }

    #[test]
    fn base64url_round_trip() {
        for data in [&b"f"[..], b"fo", b"foo", b"foobar", &[0xFB, 0xFF]] {
            assert_eq!(base64url_decode(&base64url(data)).as_deref(), Some(data));
        }
        assert_eq!(base64url_decode("Zm8="), Some(b"fo".to_vec()));
        assert_eq!(base64url_decode("Zm+v"), None);
    }

    #[test]
    fn pkce_challenge() {
        // RFC 7636, appendix B.
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(base64url(&sha256(verifier.as_bytes()).unwrap()), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
    }

    #[test]
    fn query_values() {
        let query = "state=abc&code=4%2F0AX-y&scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fgmail.metadata";
        assert_eq!(parameter(query, "code").as_deref(), Some("4/0AX-y"));
        assert_eq!(parameter(query, "state").as_deref(), Some("abc"));
        assert_eq!(parameter(query, "error"), None);
        assert_eq!(encode("http://127.0.0.1:5000"), "http%3A%2F%2F127.0.0.1%3A5000");
    }
}

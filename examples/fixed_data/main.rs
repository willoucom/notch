//! Local HTTPS server of the measurement with a fixed data set (spec SKL,
//! design "Measurement with a fixed data set", D6). Started by
//! `scripts/measure.ps1`: prints its port on its first line of output, serves
//! until its standard input closes, then prints the requests it answered and
//! the ones it could not, deletes its key and exits.

mod tls;

// The data set, shared with the tests of the crate (design D9). The server
// does not use the accounts.
#[path = "../../src/fixed_data/answers.rs"]
#[allow(dead_code)]
mod answers;

use std::io::{self, BufRead, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use answers::DataSet;

fn main() -> io::Result<()> {
    // Built once: every check gets the same bytes (AC55). The version is the
    // one of `notch.exe`, built from the same package: no newer release.
    let launch = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    // `--scale=N`: N times the merge requests of each GitLab column.
    let scale = std::env::args().find_map(|arg| arg.strip_prefix("--scale=")?.parse().ok()).unwrap_or(1);
    let data = DataSet::new(launch, env!("CARGO_PKG_VERSION")).scaled(scale);
    // `--scenario`: GitHub issues answered with the scenario of spec SKL AC67.
    let data = Arc::new(if std::env::args().any(|arg| arg == "--scenario") { data.scenario() } else { data });
    let identity = Arc::new(tls::Identity::new()?);
    // "METHOD path" and whether it was answered, with its count.
    let served: Arc<Mutex<BTreeMap<(bool, String), usize>>> = Arc::default();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    println!("{}", listener.local_addr()?.port());
    io::stdout().flush()?;

    // Stop: standard input closed. `exit` runs no destructor, so the key is
    // deleted first (design D8).
    let stop = Arc::clone(&identity);
    let report = Arc::clone(&served);
    std::thread::spawn(move || {
        for _ in io::stdin().lock().lines() {}
        if let Ok(served) = report.lock() {
            for ((answered, request), count) in served.iter() {
                eprintln!("{} {count} × {request}", if *answered { "answered" } else { "NO ANSWER" });
            }
        }
        stop.delete_key();
        std::process::exit(0);
    });

    for socket in listener.incoming() {
        let Ok(socket) = socket else { continue };
        let identity = Arc::clone(&identity);
        let data = Arc::clone(&data);
        let served = Arc::clone(&served);
        std::thread::spawn(move || {
            match serve(&identity, &data, &served, socket) {
                // The client closed its connection: Notch stopped, or WinHTTP
                // refused the certificate of a request without the D8 flags.
                Err(error) if matches!(error.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted) => {}
                Err(error) => eprintln!("connection: {error}"),
                Ok(()) => {}
            }
        });
    }
    Ok(())
}

fn serve(
    identity: &tls::Identity,
    data: &DataSet,
    served: &Mutex<BTreeMap<(bool, String), usize>>,
    socket: TcpStream,
) -> io::Result<()> {
    let mut stream = identity.accept(socket)?;
    while let Some(request) = read_request(&mut stream)? {
        let body = String::from_utf8_lossy(&request.body);
        let answer = data.answer(&request.method, &request.path, &body, &request.token);
        if let Ok(mut served) = served.lock() {
            *served.entry((answer.is_some(), format!("{} {}", request.method, request.path))).or_default() += 1;
        }
        match answer {
            Some(answer) => write_answer(&mut stream, answer.status, &answer.headers, answer.body.as_bytes())?,
            None => write_answer(&mut stream, 404, "", b"")?,
        }
    }
    Ok(())
}

struct Request {
    method: String,
    /// Without the query.
    path: String,
    /// The bearer token, empty without one.
    token: String,
    body: Vec<u8>,
}

/// One request of a kept-alive connection; `None` when the client closed it.
fn read_request(stream: &mut impl Read) -> io::Result<Option<Request>> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte)? == 0 {
            return Ok(None);
        }
        head.push(byte[0]);
    }
    let head = String::from_utf8_lossy(&head[..head.len() - 4]).into_owned();
    let mut lines = head.split("\r\n");
    let mut first = lines.next().unwrap_or_default().split(' ');
    let method = first.next().unwrap_or_default().to_string();
    let target = first.next().unwrap_or_default().to_string();
    let mut length = 0usize;
    let mut token = String::new();
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        let value = value.trim();
        match name.trim().to_ascii_lowercase().as_str() {
            "content-length" => length = value.parse().unwrap_or(0),
            "authorization" => token = value.strip_prefix("Bearer ").unwrap_or_default().to_string(),
            _ => {}
        }
    }
    let mut body = vec![0u8; length];
    stream.read_exact(&mut body)?;
    let path = target.split('?').next().unwrap_or_default().to_string();
    Ok(Some(Request { method, path, token, body }))
}

fn write_answer(stream: &mut impl Write, status: u16, headers: &str, body: &[u8]) -> io::Result<()> {
    let reason = match status {
        200 => "OK",
        302 => "Found",
        404 => "Not Found",
        _ => "Status",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\n{headers}\r\n",
        body.len()
    );
    let mut answer = head.into_bytes();
    answer.extend_from_slice(body);
    stream.write_all(&answer)?;
    stream.flush()
}

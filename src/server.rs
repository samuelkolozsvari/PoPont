//! The small web server for Stream Deck and Companion buttons.
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

pub struct Request {
    pub method: String,
    pub path: String,
    #[cfg_attr(not(debug_assertions), allow(dead_code))] // only the test bridge reads it
    pub body: String,
}

pub struct Reply {
    pub status: &'static str,
    pub kind: &'static str,
    pub body: Vec<u8>,
}

/// Takes the port, unless another program already answers there. Asking first matters:
/// the system would let us share the port with the old PoPont and half the buttons would vanish.
pub fn bind(port: u16, lan: bool) -> Result<TcpListener, String> {
    if TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_millis(300)).is_ok() {
        return Err(format!("port {port} is used by another program"));
    }
    let ip = if lan { [0, 0, 0, 0] } else { [127, 0, 0, 1] };
    TcpListener::bind((std::net::Ipv4Addr::from(ip), port)).map_err(|e| format!("port {port}: {e}"))
}

pub fn serve(listener: TcpListener, answer: impl Fn(Request) -> Reply + Send + Sync + 'static) {
    let answer = std::sync::Arc::new(answer);
    for stream in listener.incoming().flatten() {
        let answer = answer.clone();
        // One short-lived thread per button press, so a silent client cannot block the others.
        std::thread::spawn(move || handle(stream, &*answer));
    }
}

fn handle(mut stream: TcpStream, answer: &dyn Fn(Request) -> Reply) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let Some(request) = read(&mut stream) else { return };
    let r = answer(request);
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        r.status, r.kind, r.body.len()
    );
    let _ = stream.write_all(head.as_bytes()).and_then(|_| stream.write_all(&r.body));
}

fn read(stream: &mut impl Read) -> Option<Request> {
    let (mut data, mut chunk) = (vec![], [0; 4096]);
    let end = loop {
        if let Some(i) = data.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = stream.read(&mut chunk).ok().filter(|n| *n > 0 && data.len() < 64 * 1024)?;
        data.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&data[..end]).into_owned();
    let length = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0).min(4 << 20);
    while data.len() < end + length {
        let n = stream.read(&mut chunk).ok().filter(|n| *n > 0)?;
        data.extend_from_slice(&chunk[..n]);
    }
    let mut first = head.lines().next()?.split(' ');
    let (method, target) = (first.next()?.to_string(), first.next()?);
    let path = target.split('?').next()?.trim_end_matches('/').to_string();
    Some(Request { method, path, body: String::from_utf8_lossy(&data[end..]).into_owned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_split_requests_and_refuses_a_busy_port() {
        let l = bind(0, false).unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(|| serve(l, |r| Reply { status: "200 OK", kind: "text/plain", body: format!("{} {}", r.method, r.path).into_bytes() }));
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.write_all(b"GET /ne").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(b"xt?x=1 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        let mut out = String::new();
        s.read_to_string(&mut out).unwrap();
        assert!(out.starts_with("HTTP/1.1 200 OK") && out.ends_with("\r\n\r\nGET /next"), "{out}");
        assert!(bind(port, true).is_err());
    }
}

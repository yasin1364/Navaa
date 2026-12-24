use std::{
    net::UdpSocket,
    time::{Duration, Instant},
};
fn question(id: u16) -> Vec<u8> {
    let mut data = id.to_be_bytes().to_vec();
    data.extend_from_slice(b"\x01\0\0\x01\0\0\0\0\0\0\x07example\x03com\0\0\x01\0\x01");
    data
}
fn valid(reply: &[u8], q: &[u8]) -> bool {
    reply.len() > q.len()
        && reply[..2] == q[..2]
        && reply[2] & 0xfa == 0x80
        && reply[3] & 15 == 0
        && reply[4..6] == [0, 1]
        && reply[6..8] != [0, 0]
        && reply[12..q.len()] == q[12..]
}
fn latency(server: &str, id: u16) -> Option<u128> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.set_read_timeout(Some(Duration::from_millis(1600))).ok()?;
    s.connect((server, 53)).ok()?;
    let q = question(id);
    let mut buf = [0; 2048];
    let t = Instant::now();
    s.send(&q).ok()?;
    let n = s.recv(&mut buf).ok()?;
    valid(&buf[..n], &q).then(|| t.elapsed().as_millis())
}
pub fn dns() -> String {
    let mut rows = Vec::new();
    for server in ["1.1.1.1", "8.8.8.8", "9.9.9.9"] {
        let mut times = (0..3)
            .filter_map(|i| latency(server, 1700 + i))
            .collect::<Vec<_>>();
        times.sort_unstable();
        rows.push(format!(
            "{}  {}  ({}/3)",
            server,
            times
                .get(times.len() / 2)
                .map_or("—".into(), |ms| format!("{ms}ms")),
            times.len()
        ));
    }
    rows.join("    ")
}
pub fn rate(bytes: usize, seconds: f64) -> Option<f64> {
    (bytes > 0 && seconds > 0. && seconds.is_finite()).then(|| (bytes as f64) * 8. / seconds / 1e6)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn validate_dns() {
        let q = question(16);
        assert_eq!(q.len(), 29);
        let mut reply = q.clone();
        reply[2] = 0x81;
        reply[7] = 1;
        reply.extend_from_slice(&[0xc0, 12, 0, 1, 0, 1, 0, 0, 0, 30, 0, 4, 192, 0, 2, 1]);
        assert!(valid(&reply, &q));
        assert!(!valid(&reply, &question(17)));
        reply[3] = 3;
        assert!(!valid(&reply, &q));
        assert!(!valid(&reply[..4], &q));
    }
    #[test]
    fn rates() {
        assert_eq!(rate(4000000, 2.), Some(16.));
        assert_eq!(rate(4, 0.), None);
    }
}
pub fn response(req: &str, json: &str) -> Option<String> {
    let mut lines = req.lines();
    let path = lines.next()?;
    let mut host = false;
    for line in lines {
        if line.is_empty() {
            break;
        }
        let (name, value) = line.split_once(':')?;
        match name.trim() {
            "host" if !host && value.trim() == "127.0.0.1:18761" => host = true,
            "host" | "origin" => return None,
            "sec-fetch-site" if !matches!(value.trim(), "none" | "same-origin") => return None,
            _ => {}
        }
    }
    if !host || !req.contains("\r\n\r\n") {
        return None;
    }
    let (mime, body) = match path {
        "get /v1/status http/1.1" => ("application/json", json.to_string()),
        "get / http/1.1" => {
            let v: serde_json::Value = serde_json::from_str(json).ok()?;
            let mut html=String::from("<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width, initial-scale=1'><meta http-equiv=refresh content=3><title>Navaa</title><style>body{background:#101621;color:#eee;font:1rem system-ui;margin:8vw auto;padding:5vw;max-width:500px}b{color:#55dfc1}section{background:#1d2738;padding:6%;border-radius:20px;margin:16px 0}strong{display:block;font-size:1.9rem;margin-top:6px}small{color:#bfd0df}</style><h1><b>∿</b> Navaa</h1><small>PC monitor · updates every 3 seconds</small>");
            for (name, val, unit) in [
                (
                    "↓ Download",
                    v["downloadBps"].as_f64().map(|n| n / 1e6),
                    "MB/s",
                ),
                ("↑ Upload", v["uploadBps"].as_f64().map(|n| n / 1e6), "MB/s"),
                ("CPU", v["cpu"].as_f64(), "%"),
                ("RAM", v["ram"].as_f64(), "%"),
            ] {
                let text = val.map_or("—".into(), |x| format!("{x:.2} {unit}"));
                html += &format!("<section>{name}<strong>{text}</strong></section>");
            }
            ("text/html; charset=utf-8", html)
        }
        _ => return None,
    };
    Some(format!("HTTP/1.1 200 OK\r\nContent-Type: {mime}\r\nX-Content-Type-Options: nosniff\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'\r\nCache-Control: no-store\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",body.len(),body))
}
#[cfg(test)]
mod http {
    use super::*;
    #[test]
    fn access() {
        let req = "get / http/1.1\r\nhost: 127.0.0.1:18761\r\n\r\n";
        let json = r#"{"downloadBps":1600000}"#;
        assert!(response(req, json).unwrap().contains("1.60 MB/s"));
        assert!(response(&req.replace("/ ", "/v1/status "), json)
            .unwrap()
            .ends_with(json));
        for bad in [
            req.replace("get ", "post "),
            req.replace("host:", "origin: x\r\nhost:"),
            req.replace("127.0.0.1", "example.org"),
            req.replace("/ ", "/other "),
        ] {
            assert!(response(&bad, json).is_none())
        }
    }
}
pub fn phone_response(req: &str, data: &str, code: &str) -> Option<String> {
    if code.len() != 10
        || !code.bytes().all(|c| c.is_ascii_digit())
        || !req.starts_with("get /v1/status http/1.1\r\n")
    {
        return None;
    }
    let mut keys = req
        .split("\r\n\r\n")
        .next()?
        .lines()
        .filter_map(|s| s.strip_prefix("x-navaa:"));
    if keys.next()?.trim() != code
        || keys.next().is_some()
        || !req.contains("\r\nhost: 127.0.0.1:18762\r\n")
    {
        return None;
    }
    response(&req.replace("127.0.0.1:18762", "127.0.0.1:18761"), data)
}
#[test]
fn phone_pairing() {
    let req = "get /v1/status http/1.1\r\nhost: 127.0.0.1:18762\r\nx-navaa: 0034567890\r\n\r\n";
    assert!(phone_response(req, "{}", "0034567890")
        .unwrap()
        .ends_with("{}"));
    assert!(phone_response(req, "{}", "1234567890").is_none());
    assert!(phone_response(&req.replace("x-navaa", "other"), "{}", "0034567890").is_none());
}

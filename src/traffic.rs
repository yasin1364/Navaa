// Session-only accounting. No IP address or port is included in the report.
use std::{
    collections::{BTreeMap, BTreeSet},
    net::IpAddr,
    time::Instant,
};
#[derive(Default)]
pub struct Ranges(BTreeSet<(u8, u128)>);
fn key(ip: IpAddr, bits: u8) -> Option<(u8, u128)> {
    let (value, width, tag) = match ip {
        IpAddr::V4(a) => (u32::from(a) as u128, 32, 0),
        IpAddr::V6(a) => (u128::from(a), 128, 64),
    };
    if bits == 0 || bits > width {
        return None;
    }
    Some((bits + tag, value >> (width - bits)))
}
impl Ranges {
    pub fn read(text: &str) -> Option<Self> {
        let mut r = Self::default();
        for line in text.lines() {
            let line = line.split('#').next()?.trim();
            if line.is_empty() {
                continue;
            }
            let (ip, n) = line.split_once('/')?;
            r.0.insert(key(ip.parse().ok()?, n.parse().ok()?)?);
        }
        Some(r)
    }
    pub fn empty(&self) -> bool {
        self.0.is_empty()
    }
    fn contains(&self, ip: IpAddr) -> bool {
        (1..=if ip.is_ipv4() { 32 } else { 128 })
            .any(|n| key(ip, n).is_some_and(|k| self.0.contains(&k)))
    }
}
#[derive(Default)]
pub struct Usage {
    pub bytes: [u64; 2],
    pub rate: [f64; 2],
    pub matched: u64,
    pub other: u64,
}
impl Usage {
    pub fn weighted(&self, pct: u32) -> u64 {
        self.other
            .saturating_add((self.matched as u128 * pct as u128 / 100) as u64)
    }
}
pub type Sample = (String, Vec<u32>, IpAddr, [u64; 2]);
#[derive(Default)]
pub struct Apps {
    pub etw: bool,
    pub tunnel: u64,
    pub status: u32,
    pub enabled: bool,
    pub page: usize,
    pub rows: BTreeMap<String, Usage>,
    pub denied: usize,
    pub seen: usize,
    pub ranges: Ranges,
    pub pct: u32,
    pub time: Option<Instant>,
    prior: BTreeMap<Vec<u32>, [u64; 2]>,
}
impl Apps {
    pub fn reset(&mut self) {
        self.time = None;
        self.prior.clear();
        for v in self.rows.values_mut() {
            v.rate = [0.; 2];
        }
    }
    pub fn add(&mut self, data: Vec<Sample>, seconds: f64) {
        let old = std::mem::take(&mut self.prior);
        self.seen = data.len();
        for u in self.rows.values_mut() {
            u.rate = [0.; 2];
        }
        for (name, k, ip, b) in data {
            let prev = old.get(&k);
            self.prior.insert(k, b);
            let Some(a) = prev else { continue };
            if b[0] < a[0] || b[1] < a[1] {
                continue;
            }
            let u = self.rows.entry(name).or_default();
            let mut delta = 0u64;
            for i in 0..2 {
                let d = b[i] - a[i];
                delta = delta.saturating_add(d);
                u.bytes[i] = u.bytes[i].saturating_add(d);
                if seconds > 0. && seconds <= 10. {
                    u.rate[i] += d as f64 / seconds
                }
            }
            if !self.ranges.empty() && delta > 0 {
                if self.ranges.contains(ip) {
                    u.matched = u.matched.saturating_add(delta)
                } else {
                    u.other = u.other.saturating_add(delta)
                }
            }
        }
    }
    pub fn report(&self) -> String {
        let mut text=String::from("Application,RX bytes,TX bytes,RX B/s,TX B/s,Matched bytes,Other bytes,Weighted bytes,Matched percent\r\n");
        for (s, u) in &self.rows {
            let name = s.replace('"', "\"\"").replace(['\r', '\n'], " ");
            let prefix = if name.trim_start().starts_with(['=', '+', '-', '@']) {
                "'"
            } else {
                ""
            };
            let details = if self.ranges.empty() {
                String::from(",,,")
            } else {
                format!(
                    "{},{},{},{}",
                    u.matched,
                    u.other,
                    u.weighted(self.pct),
                    self.pct
                )
            };
            text += &format!(
                "\"{prefix}{name}\",{},{},{:.1},{:.1},{details}\r\n",
                u.bytes[0], u.bytes[1], u.rate[0], u.rate[1]
            );
        }
        text
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn app_usage() {
        let mut a = Apps {
            ranges: Ranges::read("192.0.2.0/24\n2001:db8::/32").unwrap(),
            pct: 50,
            ..Default::default()
        };
        assert!(a.ranges.contains("2001:db8::2".parse().unwrap()));
        assert!(!a.ranges.contains("2001:db9::2".parse().unwrap()));
        assert!(Ranges::read("1.2.3.4/40").is_none());
        let sample = |n| {
            vec![
                (
                    "=app".into(),
                    vec![1],
                    "192.0.2.1".parse().unwrap(),
                    [n, 10],
                ),
                (
                    "=app".into(),
                    vec![2],
                    "198.51.100.2".parse().unwrap(),
                    [0, n],
                ),
            ]
        };
        a.add(sample(100), 2.);
        a.add(sample(120), 2.);
        let u = &a.rows["=app"];
        assert_eq!(u.rate, [10., 10.]);
        assert_eq!(u.weighted(50), 30);
        assert!(a.report().contains("'=app"));
        a.reset();
        a.add(sample(500), 1.);
        assert_eq!(a.rows["=app"].bytes, [20, 20]);
    }
}

pub type Packet = (u32, IpAddr, IpAddr, usize);
pub fn decode(id: u16, data: &[u8]) -> Option<(Packet, u64)> {
    let len = match id {
        10 | 11 | 42 | 43 => 4,
        26 | 27 | 58 | 59 => 16,
        _ => return None,
    };
    let pid = u32::from_le_bytes(data.get(..4)?.try_into().ok()?);
    let size = u32::from_le_bytes(data.get(4..8)?.try_into().ok()?);
    let addr = |at| -> Option<IpAddr> {
        let b = data.get(at..at + len)?;
        Some(if len == 4 {
            IpAddr::from(<[u8; 4]>::try_from(b).ok()?)
        } else {
            IpAddr::from(<[u8; 16]>::try_from(b).ok()?).to_canonical()
        })
    };
    let (dest, src) = (addr(8)?, addr(8 + len)?);
    if src.is_loopback() || dest.is_loopback() || size == 0 {
        return None;
    }
    let rx = id % 2 == 1;
    let (local, remote) = if rx { (dest, src) } else { (src, dest) };
    Some(((pid, local, remote, usize::from(!rx)), size as u64))
}
pub type Batch = BTreeMap<Packet, u64>;
impl Apps {
    pub fn events(
        &mut self,
        rows: Batch,
        addresses: &BTreeMap<IpAddr, (bool, bool)>,
        seconds: f64,
        mut resolve: impl FnMut(u32) -> String,
    ) -> u64 {
        let mut names = BTreeMap::new();
        let mut matched = 0u64;
        self.seen = rows.len();
        for u in self.rows.values_mut() {
            u.rate = [0.; 2];
        }
        for ((pid, mut local, mut remote, i), n) in rows {
            if !addresses.contains_key(&local) && addresses.contains_key(&remote) {
                std::mem::swap(&mut local, &mut remote);
            }
            if addresses.contains_key(&remote) {
                continue;
            }
            let (vpn, selected) = addresses.get(&local).copied().unwrap_or_default();
            let name = names.entry(pid).or_insert_with(|| resolve(pid));
            let u = self
                .rows
                .entry(if vpn {
                    format!("[VPN] {name}")
                } else {
                    name.clone()
                })
                .or_default();
            u.bytes[i] = u.bytes[i].saturating_add(n);
            if seconds > 0. && seconds < 30. {
                u.rate[i] += n as f64 / seconds
            }
            if self.ranges.contains(remote) {
                u.matched = u.matched.saturating_add(n);
                if !vpn && selected {
                    matched = matched.saturating_add(n);
                }
            } else {
                u.other = u.other.saturating_add(n);
            }
            if vpn {
                self.tunnel = self.tunnel.saturating_add(n)
            }
        }
        matched
    }
}
#[cfg(test)]
mod event_tests {
    use super::*;
    #[test]
    fn event_layout() {
        for id in [10, 11, 26, 27, 42, 43, 58, 59] {
            let mut data = vec![0; 40];
            data[0] = 27;
            data[4] = 100;
            data[8] = 2;
            let ((pid, _, _, i), size) = decode(id, &data).unwrap();
            assert_eq!((pid, i, size), (27, 1 - (id % 2) as usize, 100));
            assert!(decode(id, &data[..12]).is_none())
        }
        assert!(decode(14, &[0; 64]).is_none())
    }
    #[test]
    fn split_tunnel() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let remote = ip("2.144.0.5");
        let plain = ip("192.168.1.3");
        let tunnel = ip("10.0.0.2");
        let mut a = Apps {
            ranges: Ranges::read(include_str!("ir.txt")).unwrap(),
            ..Default::default()
        };
        let m = a.events(
            Batch::from([
                ((5, plain, remote, 0), 75),
                ((8, tunnel, remote, 0), 100),
                ((7, ip("192.0.2.9"), remote, 0), 500),
                ((5, plain, ip("203.0.113.1"), 1), 20),
            ]),
            &BTreeMap::from([
                (plain, (false, true)),
                (tunnel, (true, true)),
                (ip("192.0.2.9"), (false, false)),
            ]),
            2.,
            |id| id.to_string(),
        );
        assert_eq!(m, 75);
        assert_eq!(a.rows["5"].rate, [37.5, 10.]);
        assert_eq!(a.tunnel, 100);
    }
}

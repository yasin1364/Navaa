use crate::{calendar::*, core::*};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, VecDeque},
    net::Ipv4Addr,
};
pub const GB: u64 = 1_000_000_000;
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub start: u32,
    pub end: u32,
    pub gb: u32,
    pub price: u64,
    pub from: u32,
    pub to: u32,
    pub pct: u32,
}
impl Plan {
    pub fn valid(self) -> bool {
        self.gb <= 1000000
            && self.price <= 1_000_000_000_000_000
            && self.start <= self.end
            && self.from < 24
            && self.to < 24
            && self.pct <= 100
            && [self.start, self.end]
                .iter()
                .all(|&d| key(d, false).is_some())
    }
    pub fn default_at(day: u32) -> Self {
        Self {
            start: day,
            end: from_ord(ordinal(day) + 29),
            from: 2,
            to: 7,
            pct: 100,
            ..Self::default()
        }
    }
    pub fn night(self, h: u32) -> bool {
        if self.from > self.to {
            h >= self.from || h < self.to
        } else {
            h >= self.from && h < self.to
        }
    }
    #[cfg(test)]
    pub fn usage(self, hours: &[(u32, u64)], today: u32) -> Usage {
        self.adjust(hours, today, &BTreeMap::new(), 100, 0)
    }
    pub fn adjust(
        self,
        hours: &[(u32, u64)],
        today: u32,
        local: &BTreeMap<u32, u64>,
        pct: u32,
        over: u64,
    ) -> Usage {
        let mut u = Usage::default();
        let mut seen = 0;
        let mut last = 0;
        for &(t, n) in hours {
            let day = t / 100;
            if day < self.start || day > self.end || day > today {
                continue;
            }
            if day != last {
                last = day;
                seen += 1;
            }
            u.raw = u.raw.saturating_add(n);
            let inside = n.min(local.get(&t).copied().unwrap_or(0));
            u.inside = u.inside.saturating_add(inside);
            let night = if self.night(t % 100) { self.pct } else { 100 };
            let adjusted =
                ((n - inside) as u128 * 100 + inside as u128 * pct as u128) * night as u128 / 10000;
            u.charged = u.charged.saturating_add(adjusted as u64);
            if self.night(t % 100) {
                u.night = u.night.saturating_add(n);
            }
        }

        let cap = self.gb as u64 * GB;
        u.left = cap.saturating_sub(u.charged);
        if cap > 0 {
            u.cost = (self.price as u128 * u.charged.min(cap) as u128 / cap as u128) as u64;
        }
        u.cost = u.cost.saturating_add(
            (u.charged.saturating_sub(cap) as u128 * over as u128 / GB as u128)
                .min(u64::MAX as u128) as u64,
        );
        if seen > 0 && u.charged > 0 && cap > 0 && today <= self.end && today >= self.start {
            u.days = Some((u.left as f64 * seen as f64 / u.charged as f64).ceil() as u32);
        }
        u
    }
}
#[derive(Default, Debug)]
pub struct Usage {
    pub raw: u64,
    pub inside: u64,
    pub charged: u64,
    pub night: u64,
    pub left: u64,
    pub cost: u64,
    pub days: Option<u32>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub pct: u32,
    pub backdrop: u32,
    pub bills: [u64; 3],
    pub prepaid: [bool; 3],
    pub overage: [u64; 3],
    pub plans: [Plan; 3],
    pub slot: usize,
    pub rial: bool,
    pub flags: u32,
    pub targets: [u32; 2],
    pub threshold: u32,
    pub theme: usize,
    pub palette: usize,
    pub style: [u8; 4],
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            pct: 100,
            backdrop: 1,
            bills: [0; 3],
            prepaid: [false; 3],
            overage: [0; 3],
            plans: [Plan::default(); 3],
            slot: 0,
            rial: false,
            flags: 0,
            targets: [0, 0],
            threshold: 85,
            theme: 0,
            palette: 0,
            style: [0; 4],
        }
    }
}
pub const IDLE: u32 = 1;
pub const ECO: u32 = 2;
pub const ADAPT: u32 = 4;
pub const ALERT: u32 = 8;
pub const BALANCE: u32 = 16;
pub const PROBE: u32 = 32;
pub const QUALITY: u32 = 64;
pub const TEMP: u32 = 128;
pub const WEAK: u32 = 256;
pub const HOT: u32 = 512;
pub const MONTH: u32 = 1024;
pub const STILL: u32 = 8192;
pub const API: u32 = 2048;
impl Profile {
    pub fn init(&mut self, day: u32) {
        for p in &mut self.plans {
            if p.start == 0 {
                *p = Plan::default_at(day)
            }
        }
    }
    pub fn on(&self, flag: u32) -> bool {
        self.flags & flag != 0
    }
    pub fn plan(&self) -> Plan {
        self.plans[self.slot]
    }
    pub fn encode(&self) -> Value {
        let plans = self
            .plans
            .map(|p| json!([p.start, p.end, p.gb, p.price, p.from, p.to, p.pct]));
        json!({"prepaid":self.prepaid,"pct":self.pct,"backdrop":self.backdrop,"bills":self.bills,"overage":self.overage,"plans":plans,"slot":self.slot,"rial":self.rial,"flags":self.flags,"targets":self.targets,"threshold":self.threshold,"theme":self.theme,"palette":self.palette,"style":self.style})
    }
    pub fn decode(v: &Value) -> Option<Self> {
        let mut out = Self {
            slot: v["slot"].as_u64()? as usize,
            rial: v["rial"].as_bool()?,
            flags: u32::try_from(v["flags"].as_u64()?).ok()?,
            targets: serde_json::from_value(v["targets"].clone()).ok()?,
            threshold: v["threshold"].as_u64()?.try_into().ok()?,
            theme: v["theme"].as_u64()? as usize,
            palette: v["palette"].as_u64()? as usize,
            ..Default::default()
        };
        if !v["prepaid"].is_null() {
            out.prepaid = serde_json::from_value(v["prepaid"].clone()).ok()?;
        }
        if !v["pct"].is_null() {
            out.pct = v["pct"].as_u64()?.try_into().ok()?;
            out.backdrop = v["backdrop"].as_u64()?.try_into().ok()?;
            out.bills = serde_json::from_value(v["bills"].clone()).ok()?;
            out.overage = serde_json::from_value(v["overage"].clone()).ok()?;
            if out.pct > 100
                || out.backdrop > 2
                || out
                    .bills
                    .iter()
                    .chain(&out.overage)
                    .any(|x| *x > 1000000000000000)
            {
                return None;
            }
        }
        if !v["style"].is_null() {
            out.style = serde_json::from_value(v["style"].clone()).ok()?;
        }
        if out.style[..2].iter().any(|x| *x > 4) || out.style[2..].iter().any(|x| *x > 6) {
            return None;
        }
        if out.slot >= 3
            || out.theme > 2
            || out.palette > 3
            || out.flags >= 16384
            || !(45..=110).contains(&out.threshold)
        {
            return None;
        }
        for i in 0..3 {
            let a: [u64; 7] = serde_json::from_value(v["plans"][i].clone()).ok()?;
            let p = Plan {
                start: a[0].try_into().ok()?,
                end: a[1].try_into().ok()?,
                gb: a[2].try_into().ok()?,
                price: a[3],
                from: a[4].try_into().ok()?,
                to: a[5].try_into().ok()?,
                pct: a[6].try_into().ok()?,
            };
            if !p.valid() {
                return None;
            }
            out.plans[i] = p
        }
        if out
            .targets
            .iter()
            .any(|&t| t != 0 && !valid_ip(Ipv4Addr::from(t)))
        {
            return None;
        }
        Some(out)
    }
    pub fn tick(&self, ms: u32, idle: u32) -> u32 {
        if self.on(ADAPT) && idle >= 15 {
            ms.max(3000)
        } else if self.on(ECO) {
            ms.max(2000)
        } else {
            ms
        }
    }
}
pub fn valid_ip(ip: Ipv4Addr) -> bool {
    !(ip.is_multicast() || ip.is_unspecified() || ip.is_broadcast() || ip.is_loopback())
}
pub fn surge(samples: &VecDeque<[f64; 6]>) -> bool {
    if samples.len() < 32 {
        return false;
    }
    let mut a = samples.iter().rev().map(|r| r[0] + r[1]);
    let recent = a.by_ref().take(3).sum::<f64>() / 3.;
    let base = a.take(29).sum::<f64>() / 29.;
    recent > 5e6 && recent > base * 5.
}
#[derive(Default, Clone)]
pub struct Quality {
    pub data: VecDeque<Option<u32>>,
    pub since: Option<u64>,
    pub cuts: u32,
    pub seconds: u64,
    pub first_miss: u64,
    pub last_ok: bool,
    pub misses: u32,
}
impl Quality {
    pub fn push(&mut self, s: Option<u32>, now: u64) -> Option<u64> {
        self.data.push_back(s);
        if self.data.len() > 120 {
            self.data.pop_front();
        }
        if s.is_some() {
            self.last_ok = true;
            self.misses = 0;
            if let Some(start) = self.since.take() {
                let len = now.saturating_sub(start);
                self.seconds += len;
                return Some(len);
            }
        } else if self.last_ok {
            if self.misses == 0 {
                self.first_miss = now;
            }
            self.misses += 1;
            if self.misses == 2 {
                self.since = Some(self.first_miss);
                self.cuts += 1
            }
        }
        None
    }
    pub fn summary(&self) -> Option<[u32; 4]> {
        if self.data.is_empty() {
            return None;
        }
        let ok = self.data.iter().flatten().copied().collect::<Vec<_>>();
        let loss = 100 - (ok.len() * 100 / self.data.len()) as u32;
        if ok.is_empty() {
            return Some([0, 0, 100, 0]);
        }
        let avg = (ok.iter().map(|&n| n as u64).sum::<u64>() / ok.len() as u64) as u32;
        let jitter = (ok
            .windows(2)
            .map(|p| p[0].abs_diff(p[1]) as u64)
            .sum::<u64>()
            / ok.len().saturating_sub(1).max(1) as u64) as u32;
        Some([
            avg,
            jitter,
            loss,
            100u32.saturating_sub(avg / 5 + jitter.min(100) + loss * 4),
        ])
    }
}
#[derive(Default)]
pub struct Center {
    pub phone: String,
    pub freq: String,
    pub motion: Option<(usize, std::time::Instant)>,
    pub apps: crate::traffic::Apps,
    pub tiles: Vec<Tile>,
    pub holidays: BTreeMap<u32, String>,
    pub measured: Option<[f64; 2]>,
    pub last_public: u64,
    pub last_hour_key: i64,
    pub serving: bool,
    pub alert: Option<String>,
    pub cfg: Profile,
    pub hours: Vec<(u32, u64)>,
    pub domestic: BTreeMap<u32, u64>,
    pub days: Days,
    pub tab: usize,
    pub group: usize,
    pub month: u32,
    pub selected: u32,
    pub ranges: [u32; 4],
    pub q: [Quality; 3],
    pub wifi: String,
    pub sensors: Vec<String>,
    pub wlan: Wireless,
    pub stats: [[f64; 3]; 4],
    pub count: [u64; 4],
    pub idle: u32,
    pub cooldown: u32,
    pub notice: String,
    pub light: bool,
    pub collapsed: bool,
    pub finding: bool,
    pub updated: u64,
    pub io: [f64; 2],
    pub ip: String,
    pub active: [u32; 3],
    pub query: String,
}
impl Center {
    pub fn init(&mut self, day: u32, solar: bool) {
        self.cfg.init(day);
        self.month = cycle(day, 1, solar);
        self.selected = day;
        let n = ordinal(day);
        self.ranges = [from_ord(n - 29), day, from_ord(n - 59), from_ord(n - 30)];
    }
    pub fn add_stats(&mut self, values: [Option<u32>; 4]) {
        for (i, v) in values.into_iter().enumerate() {
            if let Some(v) = v {
                let x = v as f64;
                let n = self.count[i];
                let row = &mut self.stats[i];
                *row = if n == 0 {
                    [x; 3]
                } else {
                    [
                        x.min(row[0]),
                        row[1] + (x - row[1]) / (n + 1) as f64,
                        x.max(row[2]),
                    ]
                };
                self.count[i] += 1;
            }
        }
    }
    pub fn usage(&self, today: u32) -> Usage {
        let plan = self.cfg.plan();
        let mut result = plan.adjust(
            &self.hours,
            today,
            &self.domestic,
            self.cfg.pct,
            self.cfg.overage[self.cfg.slot],
        );
        if self.cfg.prepaid[self.cfg.slot] && today >= plan.start {
            let extra = result.charged.saturating_sub(plan.gb as u64 * GB);
            result.cost = plan.price.saturating_add(
                (extra as u128 * self.cfg.overage[self.cfg.slot] as u128 / GB as u128)
                    .min(u64::MAX as u128) as u64,
            );
        }
        result
    }
    pub fn invoice(&self, today: u32) -> String {
        let p = self.cfg.plan();
        let i = self.cfg.slot;
        let u = self.usage(today);
        let bill = self.cfg.bills[i];
        let mut out=String::from("Start,End,Plan GB,Base IRR,Prepaid,Night percent,Domestic percent,Extra IRR per GB,Raw bytes,Matched bytes,Night bytes,Billed bytes,Calculated IRR,Invoice IRR,Difference IRR\r\n");
        out += &format!(
            "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\r\n",
            p.start,
            p.end,
            p.gb,
            p.price,
            self.cfg.prepaid[i],
            p.pct,
            self.cfg.pct,
            self.cfg.overage[i],
            u.raw,
            u.inside,
            u.night,
            u.charged,
            u.cost,
            if bill == 0 {
                ",".into()
            } else {
                format!("{bill},{}", bill as i128 - u.cost as i128)
            }
        );
        out
    }
    pub fn edit(&mut self, id: u16, text: &str, solar: bool) -> bool {
        let mut p = self.cfg.plan();
        let n = text.parse::<u64>().ok();
        let date = parse(text, solar);
        match (id, n) {
            (420, Some(v @ 0..=1000000)) => p.gb = v as u32,
            (421, Some(v @ 0..=100000000000000)) => {
                p.price = if self.cfg.rial { v } else { v * 10 }
            }
            (422, _) => p.start = date.unwrap_or(0),
            (423, _) => p.end = date.unwrap_or(0),
            (424, Some(v @ 0..=23)) => p.from = v as u32,
            (425, Some(v @ 0..=23)) => p.to = v as u32,
            (426, Some(v @ 0..=100)) => p.pct = v as u32,
            (427 | 428, Some(n @ 0..=100000000000000)) => {
                let amount = if self.cfg.rial { n } else { n * 10 };
                if id == 427 {
                    self.cfg.overage[self.cfg.slot] = amount
                } else {
                    self.cfg.bills[self.cfg.slot] = amount
                }
            }
            (429, Some(v @ 0..=100)) => {
                self.cfg.pct = v as u32;
                self.apps.pct = v as u32;
            }
            (430..=433, _) => {
                if let Some(k) = date {
                    self.ranges[id as usize - 430] = k;
                    return true;
                } else {
                    return false;
                }
            }
            (440 | 441, _) => {
                if text.is_empty() || text == "0" {
                    self.cfg.targets[id as usize - 440] = 0;
                    return true;
                }
                if let Some(ip) = text.parse::<Ipv4Addr>().ok().filter(|v| valid_ip(*v)) {
                    self.cfg.targets[id as usize - 440] = ip.into();
                    return true;
                }
                return false;
            }
            (442, Some(v @ 45..=110)) => self.cfg.threshold = v as u32,
            _ => return false,
        }
        if !p.valid() {
            return false;
        }
        self.cfg.plans[self.cfg.slot] = p;
        true
    }
    pub fn field(&self, id: u16, solar: bool) -> String {
        let p = self.cfg.plan();
        match id {
            420 => p.gb.to_string(),
            421 => (if self.cfg.rial { p.price } else { p.price / 10 }).to_string(),
            422 => fmt(p.start, solar),
            423 => fmt(p.end, solar),
            424 => p.from.to_string(),
            425 => p.to.to_string(),
            426 => p.pct.to_string(),
            427 | 428 => {
                let n = if id == 427 {
                    self.cfg.overage[self.cfg.slot]
                } else {
                    self.cfg.bills[self.cfg.slot]
                };
                (if self.cfg.rial { n } else { n / 10 }).to_string()
            }
            429 => self.cfg.pct.to_string(),
            430..=433 => fmt(self.ranges[id as usize - 430], solar),
            440 | 441 => {
                let n = self.cfg.targets[id as usize - 440];
                if n == 0 {
                    "0".into()
                } else {
                    Ipv4Addr::from(n).to_string()
                }
            }
            442 => self.cfg.threshold.to_string(),
            _ => String::new(),
        }
    }
    pub fn totals(&self, a: u32, b: u32) -> (u64, usize, u32, u64) {
        if a > b {
            return (0, 0, 0, 0);
        }
        let mut sum = 0u64;
        let (mut best, mut peak, mut n) = (0, 0, 0);
        for (&day, &[rx, tx]) in self.days.range(a..=b) {
            let t = rx.saturating_add(tx);
            sum = sum.saturating_add(t);
            if t > peak || n == 0 {
                best = day;
                peak = t
            }
            n += 1;
        }
        (sum, n, best, peak)
    }
    pub fn grouped(&self, solar: bool, first: u32) -> Vec<(u32, u64)> {
        let mut map = BTreeMap::<u32, u64>::new();
        for (&k, &[a, b]) in &self.days {
            let t = match self.group {
                1 => from_ord(week(k, first)),
                2 => cycle(k, 1, solar),
                3 => key(view(k, solar) / 10000 * 10000 + 101, solar).unwrap_or(k),
                _ => k,
            };
            let n = map.entry(t).or_default();
            *n = n.saturating_add(a.saturating_add(b));
        }
        map.into_iter()
            .rev()
            .take(20)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plans() {
        let mut c = Center::default();
        c.init(20260401, false);
        assert!(c.edit(420, "10", false));
        assert!(c.edit(421, "1000", false));
        assert!(c.edit(424, "22", false));
        assert!(c.edit(426, "50", false));
        assert!(!c.edit(425, "25", false));
        let p = c.cfg.plan();
        let u = p.usage(
            &[
                (2026040122, 2 * GB),
                (2026040201, 2 * GB),
                (2026040212, 2 * GB),
            ],
            20260402,
        );
        assert_eq!(
            (u.raw, u.night, u.left, u.cost, u.days),
            (6 * GB, 4 * GB, 6 * GB, 4000, Some(3))
        );
        assert_eq!(Profile::decode(&c.cfg.encode()), Some(c.cfg.clone()));
        assert!(c.edit(426, "0", false));
        assert_eq!(c.cfg.plan().usage(&[(2026040122, GB)], 20260401).charged, 0);
    }
    #[test]
    fn outage() {
        let mut q = Quality::default();
        for (t, v) in [
            (0, Some(20)),
            (3, Some(30)),
            (6, None),
            (9, None),
            (12, Some(40)),
        ] {
            q.push(v, t);
        }
        assert_eq!((q.cuts, q.seconds), (1, 6));
        assert_eq!(q.summary(), Some([30, 10, 40, 0]));
    }
    #[test]
    fn groups() {
        let mut c = Center::default();
        c.days = Days::from([(20250320, [4, 6]), (20250321, [8, 2]), (20250322, [40, 3])]);
        c.group = 2;
        assert_eq!(c.grouped(true, 5).len(), 2);
        assert_eq!(c.grouped(false, 5).len(), 1);
        assert_eq!(c.totals(20250320, 20250322), (63, 3, 20250322, 43));
    }
    #[test]
    fn spikes() {
        let mut samples = VecDeque::from(vec![[0.; 6]; 29]);
        for _ in 0..3 {
            samples.push_back([1e7; 6]);
        }
        assert!(surge(&samples));
        let c = Profile {
            flags: ADAPT | ECO,
            ..Default::default()
        };
        assert_eq!((c.tick(500, 0), c.tick(500, 25)), (2000, 3000));
    }
}

pub const SEARCH: [(&str, &str); 7] = [
    (
        "Appearance · font size color icons layout",
        "ظاهر فونت اندازه رنگ آیکون چیدمان",
    ),
    (
        "General · startup language interval",
        "عمومی اجرا زبان شروع ویندوز زمان",
    ),
    (
        "Network · adapters alerts quota",
        "شبکه آداپتور کارت هشدار حجم",
    ),
    (
        "Widget · graph arrows opacity spacing",
        "نمایشگر نمودار پیکان وضوح فاصله",
    ),
    (
        "Placement · display position click",
        "موقعیت مانیتور کلیک جابجایی",
    ),
    (
        "Sensors · Wi-Fi GPU temperature ping",
        "حسگر دما گرافیک وای فای پینگ",
    ),
    (
        "Speed · usage updates auto calendar",
        "سرعت مصرف به‌روزرسانی آپدیت تقویم",
    ),
];
pub fn search(q: &str) -> Vec<usize> {
    let simplify = |s: &str| {
        s.to_lowercase()
            .replace([' ', '-', '\u{200c}'], "")
            .replace('ي', "ی")
            .replace('ك', "ک")
    };
    let q = simplify(q);
    SEARCH
        .iter()
        .enumerate()
        .filter_map(|(i, (en, fa))| {
            (simplify(en).contains(&q) || simplify(fa).contains(&q)).then_some(i)
        })
        .collect()
}
pub type Association = (String, u128, [u64; 2]);
#[derive(Default)]
pub struct Wireless {
    pub last: Option<Association>,
    pub totals: BTreeMap<String, ([u64; 2], bool)>,
    pub page: usize,
    pub saved: u64,
}
impl Wireless {
    pub fn sample(&mut self, next: Option<Association>) {
        if let Some((name, id, bytes)) = &next {
            let total = &mut self.totals.entry(name.clone()).or_default().0;
            if let Some((prev, guid, start)) = &self.last {
                if name == prev && guid == id {
                    for i in 0..2 {
                        total[i] = total[i].saturating_add(bytes[i].saturating_sub(start[i]));
                    }
                }
            }
        }
        self.last = next;
    }
}
#[cfg(test)]
mod extra_tests {
    use super::*;
    #[test]
    fn wireless_roaming() {
        let mut w = Wireless::default();
        for (s, id, val) in [
            ("home", 1, 40),
            ("home", 1, 60),
            ("work", 1, 80),
            ("work", 2, 100),
            ("work", 2, 105),
            ("work", 2, 4),
        ] {
            w.sample(Some((s.into(), id, [val, val * 2])));
        }
        w.sample(None);
        w.sample(Some(("work".into(), 2, [125, 250])));
        assert_eq!(w.totals["home"].0, [20, 40]);
        assert_eq!(w.totals["work"].0, [5, 10]);
    }
    #[test]
    fn search_index() {
        assert_eq!(search("واي‌فای"), vec![5]);
        assert_eq!(search("WiFi"), vec![5]);
        assert_eq!(search("UPDate"), vec![6]);
        assert!(search("xyz").is_empty());
    }
}

pub struct Tile {
    pub name: String,
    pub metric: usize,
    pub factor: f64,
    pub suffix: String,
    pub warn: f64,
}
impl Tile {
    pub fn parse(v: &Value) -> Option<Self> {
        let name = v["name"].as_str()?.to_string();
        let suffix = v["unit"].as_str()?.to_string();
        let metric = ["download", "upload", "cpu", "ram", "today", "totalRate"]
            .iter()
            .position(|s| Some(*s) == v["metric"].as_str())?;
        let factor = v["factor"].as_f64().unwrap_or(1.);
        if !(0.0..=1e9).contains(&factor)
            || name.trim().is_empty()
            || name.chars().count() > 28
            || suffix.chars().count() > 12
            || name.chars().chain(suffix.chars()).any(char::is_control)
        {
            return None;
        }
        Some(Self {
            name,
            metric,
            factor,
            suffix,
            warn: v["warn"].as_f64().unwrap_or(f64::INFINITY),
        })
    }
    pub fn read(&self, m: &Meter, cpu: Option<u32>, ram: Option<u32>) -> Option<f64> {
        let x = match self.metric {
            0 | 1 => m.rates[self.metric],
            2 => cpu? as f64,
            3 => ram? as f64,
            4 => m.total() as f64,
            _ => m.rates.iter().sum(),
        };
        Some(x * self.factor)
    }
}
#[cfg(test)]
mod tiles {
    use super::*;
    #[test]
    fn validate() {
        let mut v = json!({"name":"Rate","metric":"totalRate","factor":0.000008,"unit":"Mbps"});
        let t = Tile::parse(&v).unwrap();
        let m = Meter {
            rates: [750000., 250000.],
            ..Default::default()
        };
        assert_eq!(t.read(&m, None, None), Some(8.));
        v["metric"] = json!("unknown");
        assert!(Tile::parse(&v).is_none());
    }
}
#[test]
fn invoice_and_discount() {
    let mut c = Center::default();
    c.init(20261222, true);
    c.edit(420, "1", false);
    c.edit(421, "12000", false);
    c.edit(427, "6000", false);
    c.edit(428, "18000", false);
    c.edit(429, "50", false);
    c.edit(426, "50", false);
    c.hours = vec![(2026122203, 2 * GB), (2026122212, 2 * GB)];
    c.domestic = BTreeMap::from([(2026122203, 2 * GB), (2026122212, GB)]);
    let u = c.usage(20261222);
    assert_eq!((u.charged, u.cost, u.inside), (2 * GB, 180000, 3 * GB));
    assert_eq!(c.cfg.bills[0], u.cost);
    assert_eq!(Profile::decode(&c.cfg.encode()), Some(c.cfg));
}
#[test]
fn prepaid_receipt() {
    let mut c = Center::default();
    c.init(20261222, false);
    c.edit(420, "4", false);
    c.edit(421, "12000", false);
    c.hours.push((2026122211, GB));
    c.edit(428, "13000", false);
    assert_eq!(c.usage(20261222).cost, 30000);
    c.cfg.prepaid[0] = true;
    assert!(c.invoice(20261222).ends_with(",120000,130000,10000\r\n"));
    assert_eq!(Profile::decode(&c.cfg.encode()), Some(c.cfg));
}

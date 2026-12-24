//! Platform-neutral sampling, formatting and taskbar geometry.
use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct Link {
    pub id: u128,
    pub name: String,
    pub hardware: bool,
    pub up: bool,
    pub preferred: bool,
    pub bytes: [u64; 2],
}
#[derive(Default)]
pub struct Meter {
    pub reset_day: u32,
    pub solar: bool,
    pub first: u32,
    pub paused: bool,
    pub badges: String,
    pub added_width: u32,
    pub style: [u8; 4],
    pub gpu: [Option<u32>; 2],
    pub links: Vec<Link>,
    pub active: Vec<u128>,
    pub rates: [f64; 2],
    pub session: [u64; 2],
    pub today: [u64; 2],
    pub day: u32,
    pub history: VecDeque<[f64; 2]>,
    pub valid: bool,
    pub recent: VecDeque<(u32, [u64; 2])>,
    pub alert_mb: u32,
    pub month_alert: u32,
    pub hour: usize,
    pub hours: [[u64; 2]; 24],
    pub timer: Stopwatch,
    pub(crate) valid_count: usize,
}

impl Meter {
    pub fn reset_source(&mut self) {
        self.active.clear();
        self.clear_history();
        self.rates = [0.; 2];
        self.valid = false;
    }

    pub fn update(&mut self, links: Vec<Link>, choice: u128, elapsed: f64, day: u32) {
        if day != self.day {
            if self.day != 0 {
                self.recent.retain(|&(d, _)| d != self.day);
                self.recent.push_front((self.day, self.today));
                self.recent.truncate(365);
            }
            self.alert_mb = 0;
            if crate::calendar::cycle(day, self.reset_day, self.solar) != self.start() {
                self.month_alert = 0;
            }
            self.hours = [[0; 2]; 24];
            self.day = day;
            self.today = [0; 2];
        }
        let hw = links.iter().any(|a| a.hardware && a.up);
        let fallback = links
            .iter()
            .filter(|a| a.up)
            .max_by_key(|a| a.preferred)
            .map(|a| a.id);
        let mut active = Vec::new();
        self.rates = [0.; 2];
        self.valid = false;
        for a in &links {
            let use_it = if choice == ALL {
                true
            } else if choice == ROUTED {
                Some(a.id) == fallback
            } else if choice == PHYSICAL {
                a.hardware
            } else if choice != 0 {
                choice == a.id
            } else if hw {
                a.hardware
            } else {
                Some(a.id) == fallback
            };
            if !a.up || !use_it {
                continue;
            }
            active.push(a.id);
            // Never subtract counters belonging to a disconnected or newly selected link.
            if !self.active.contains(&a.id) || elapsed <= 0. || !elapsed.is_finite() {
                continue;
            }
            let Some(old) = self.links.iter().find(|b| b.id == a.id) else {
                continue;
            };
            for i in 0..2 {
                let delta = a.bytes[i].saturating_sub(old.bytes[i]);
                self.session[i] = self.session[i].saturating_add(delta);
                self.today[i] = self.today[i].saturating_add(delta);
                self.hours[self.hour][i] = self.hours[self.hour][i].saturating_add(delta);
                if elapsed <= 10. {
                    self.valid = true;
                    self.rates[i] += delta as f64 / elapsed;
                }
            }
        }
        self.timer.record(elapsed, self.session, self.rates);
        self.active = active;
        self.links = links;
        if elapsed > 10. {
            self.clear_history();
        }
        if self.history.len() >= 60 {
            self.history.pop_front();
        }
        self.history.push_back(self.rates);
        self.valid_count = if self.valid {
            (self.valid_count + 1).min(60)
        } else {
            0
        };
    }
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.valid_count = 0;
    }
    pub fn display(&self, i: usize, o: &Options) -> String {
        if self.paused {
            return "II".into();
        }
        if !self.valid {
            return "—".into();
        }
        let n = self.valid_count.min(o.smooth as usize);
        let v = if n < 2 {
            self.rates[i]
        } else {
            self.history.iter().rev().take(n).map(|p| p[i]).sum::<f64>() / n as f64
        };
        if o.extra.fixed {
            let val = if o.units == 1 {
                v * 8. / 1e6
            } else if o.units == 2 {
                v / 1048576.
            } else {
                v / 1e6
            };
            let suffix = ["MB/s", "Mb/s", "MiB/s"][o.units as usize];
            let dp = if o.precision == 2 {
                0
            } else if o.precision == 1 {
                1
            } else {
                2
            };
            return format!("{val:.dp$} {suffix}");
        }
        let factor = if o.units == 1 { 8. } else { 1. };
        let base = if o.units == 2 { 1024. } else { 1000. };
        if o.precision == 0 {
            return speed(v, o.units);
        }
        let mut scale = 1.;
        while v * factor / scale >= base - 0.5 {
            scale *= base;
        }
        let d = if o.precision == 1 { 10. } else { 1. };
        let text = speed(
            (v * factor / scale * d).round() * scale / (factor * d),
            o.units,
        );
        if o.precision == 1 && scale > 1. {
            if let Some((number, unit)) = text.split_once(' ') {
                if !number.contains('.') && number.len() < 3 {
                    return format!("{number}.0 {unit}");
                }
            }
        }
        text
    }
    pub fn total(&self) -> u64 {
        self.today[0].saturating_add(self.today[1])
    }
    pub fn over_limit(&self, mb: u32) -> bool {
        mb > 0 && self.total() >= mb as u64 * 1_000_000
    }
    pub fn should_alert(&self, mb: u32) -> bool {
        self.over_limit(mb) && self.alert_mb != mb
    }
    pub fn csv(&self) -> String {
        let mut out = String::from("\u{feff}Date,DownloadBytes,UploadBytes,TotalBytes\r\n");
        for &(d, [rx, tx]) in self
            .recent
            .iter()
            .rev()
            .chain(std::iter::once(&(self.day, self.today)))
        {
            out.push_str(&format!(
                "{:04}-{:02}-{:02},{rx},{tx},{}\r\n",
                d / 10000,
                d / 100 % 100,
                d % 100,
                rx.saturating_add(tx)
            ));
        }
        out
    }
    pub fn encode_recent(&self) -> String {
        self.recent
            .iter()
            .map(|(d, b)| format!("{} {} {}", d, b[0], b[1]))
            .collect::<Vec<_>>()
            .join(";")
    }
    pub fn load_recent(&mut self, input: &str) {
        self.recent.clear();
        for row in input.split(';') {
            let mut s = row.split_whitespace();
            let (Some(d), Some(rx), Some(tx)) = (
                s.next().and_then(|v| v.parse().ok()),
                s.next().and_then(|v| v.parse().ok()),
                s.next().and_then(|v| v.parse().ok()),
            ) else {
                continue;
            };
            if d > 0 && d < self.day && !self.recent.iter().any(|p| p.0 == d) {
                self.recent.push_back((d, [rx, tx]));
            }
            if self.recent.len() == 365 {
                break;
            }
        }
    }
    pub fn speed(&self, i: usize, mode: u32) -> String {
        if self.valid {
            speed(self.rates[i], mode)
        } else {
            "—".into()
        }
    }
}

fn readable(mut n: f64, scale: f64, units: &[&str]) -> String {
    let mut i = 0;
    while n >= scale - 0.5 && i + 1 < units.len() {
        n /= scale;
        i += 1;
    }
    let dp = if i > 0 && n < 9.995 {
        2
    } else if i > 0 && n < 99.95 {
        1
    } else {
        0
    };
    let number = format!("{n:.dp$}");
    let value = if dp == 0 {
        &number
    } else {
        number.trim_end_matches('0').trim_end_matches('.')
    };
    format!("{value} {}", units[i])
}
pub fn speed(n: f64, mode: u32) -> String {
    match mode {
        1 => readable(
            n * 8.,
            1000.,
            &["b/s", "kb/s", "Mb/s", "Gb/s", "Tb/s", "Pb/s", "Eb/s"],
        ),
        2 => readable(
            n,
            1024.,
            &["B/s", "KiB/s", "MiB/s", "GiB/s", "TiB/s", "PiB/s", "EiB/s"],
        ),
        _ => readable(
            n,
            1000.,
            &["B/s", "KB/s", "MB/s", "GB/s", "TB/s", "PB/s", "EB/s"],
        ),
    }
}
pub fn volume(n: u64) -> String {
    readable(n as f64, 1000., &["B", "KB", "MB", "GB", "TB", "PB", "EB"])
}
pub fn cpu_usage(old: [u64; 3], new: [u64; 3]) -> Option<u32> {
    let dt = new[1]
        .checked_sub(old[1])?
        .checked_add(new[2].checked_sub(old[2])?)?;
    let di = new[0].checked_sub(old[0])?;
    if dt == 0 {
        None
    } else {
        Some((dt.saturating_sub(di) as f64 * 100. / dt as f64).round() as u32)
    }
}
pub fn taskbar_x(left: i32, right: i32, anchor: i32, width: i32, offset: i32) -> i32 {
    (anchor - width + offset).clamp(left, (right - width).max(left))
}
#[derive(Default)]
pub struct Stopwatch {
    pub running: bool,
    pub elapsed: f64,
    pub start: [u64; 2],
    pub bytes: [u64; 2],
    pub peak: [f64; 2],
}
impl Stopwatch {
    pub fn toggle(&mut self, session: [u64; 2]) {
        if self.running {
            self.running = false;
        } else {
            *self = Self {
                running: true,
                start: session,
                ..Self::default()
            };
        }
    }
    fn record(&mut self, dt: f64, session: [u64; 2], rates: [f64; 2]) {
        if !self.running || !dt.is_finite() || dt <= 0. {
            return;
        }
        self.elapsed += dt;
        for i in 0..2 {
            self.bytes[i] = session[i].saturating_sub(self.start[i]);
            self.peak[i] = self.peak[i].max(rates[i]);
        }
    }
    pub fn avg(&self, i: usize) -> f64 {
        self.bytes[i] as f64 / self.elapsed.max(0.001)
    }
}
pub fn days_in_month(date: u32) -> u32 {
    let y = date / 10000;
    match date / 100 % 100 {
        4 | 6 | 9 | 11 => 30,
        2 if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) => 29,
        2 => 28,
        _ => 31,
    }
}
pub fn ordinal(date: u32) -> u32 {
    let y = (date / 10000).max(1) - 1;
    let mut n = 365 * y + y / 4 - y / 100 + y / 400 + date % 100;
    for m in 1..(date / 100 % 100).min(13) {
        n += days_in_month((y + 1) * 10000 + m * 100 + 1);
    }
    n
}
impl Meter {
    pub fn start(&self) -> u32 {
        crate::calendar::cycle(self.day, self.reset_day, self.solar)
    }
    pub fn period(&self, week: bool) -> [u64; 2] {
        let begin = if week {
            crate::calendar::week(self.day, self.first)
        } else {
            ordinal(self.start())
        };
        let mut out = self.today;
        for &(date, pair) in &self.recent {
            if date >= self.day {
                continue;
            }
            if ordinal(date) >= begin {
                for i in 0..2 {
                    out[i] = out[i].saturating_add(pair[i]);
                }
            }
        }
        out
    }
    pub fn monthly_total(&self) -> u64 {
        let v = self.period(false);
        v[0].saturating_add(v[1])
    }
    pub fn forecast(&self) -> u64 {
        let start = self.start();
        let elapsed =
            ordinal(self.day).saturating_sub(ordinal(start)) as f64 + (self.hour as f64 + 1.) / 24.;
        (self.monthly_total() as f64
            * (ordinal(crate::calendar::next(start, self.reset_day, self.solar)) - ordinal(start))
                as f64
            / elapsed) as u64
    }
    pub fn monthly_warning(&self, gb: u32) -> u32 {
        let total = self.monthly_total();
        let stage = if gb > 0 && total >= gb as u64 * 1_000_000_000 {
            100
        } else if gb > 0 && total >= gb as u64 * 800_000_000 {
            80
        } else {
            return 0;
        };
        if self.month_alert == gb * 1000 + stage {
            0
        } else {
            stage
        }
    }
}
pub const MONTH_GB: [u32; 10] = [0, 1, 5, 10, 20, 50, 100, 200, 500, 1000];
pub const LIMIT_MB: [u32; 9] = [0, 500, 1000, 2000, 5000, 10000, 20000, 50000, 100000];
pub const FONTS: [&str; 4] = ["Segoe UI", "Tahoma", "Arial", "Inter"];
pub const TICKS: [u32; 4] = [500, 1000, 2000, 3000];
pub const SMOOTH: [u32; 3] = [1, 3, 5];
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Options {
    pub extra: Extra,
    pub stats: bool,
    pub units: u32,
    pub interval: u32,
    pub size: u32,
    pub theme: u32,
    pub offset: i32,
    pub adapter: u128,
    pub lock: bool,
    pub face: u32,
    pub weight: u32,
    pub lang: u32,
    pub two: bool,
    pub upload_first: bool,
    pub colors: [u32; 2],
    pub monthly: u32,
    pub pin: bool,
    pub precision: u32,
    pub smooth: u32,
    pub limit: u32,
    pub hide_full: bool,
    pub panel: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self {
            extra: Extra::default(),
            stats: false,
            units: 0,
            interval: 1000,
            size: 12,
            theme: 1,
            offset: 0,
            adapter: 0,
            lock: false,
            face: 3,
            weight: 1,
            lang: 0,
            two: false,
            upload_first: false,
            colors: [0x51e0c0, 0xb09bff],
            monthly: 0,
            pin: false,
            precision: 1,
            smooth: 1,
            limit: 0,
            hide_full: true,
            panel: true,
        }
    }
}
impl Options {
    /// Map visual slots to counter IDs. Counters and CSV always remain RX, TX.
    pub fn order(&self) -> [usize; 2] {
        if self.upload_first {
            [1, 0]
        } else {
            [0, 1]
        }
    }
    pub fn parse(s: &str) -> Self {
        let mut o = Self::default();
        o.extra = Extra::parse(s);
        for p in s.split_whitespace() {
            let Some((k, v)) = p.split_once('=') else {
                continue;
            };
            let n = v.parse::<u32>().unwrap_or(0);
            match k {
                "stats" => o.stats = n != 0,
                "unit" => o.units = n.min(2),
                "tick" if TICKS.contains(&n) => o.interval = n,
                "px" if (9..=14).contains(&n) => o.size = n,
                "theme" => o.theme = n.min(2),
                "pos" => o.offset = v.parse::<i32>().unwrap_or(0).clamp(-40000, 40000),
                "nic" => o.adapter = v.parse().unwrap_or(0),
                "lock" => o.lock = n != 0,
                // The v1 pass flag must never disable right-click after upgrading.
                "face" => o.face = n.min(3),
                "weight" => o.weight = n.min(2),
                "lang" => o.lang = n.min(7),
                "two" => o.two = n != 0,
                "upload_first" => o.upload_first = n == 1,
                "down" => o.colors[0] = n.min(0xffffff),
                "up" => o.colors[1] = n.min(0xffffff),
                "monthly" if MONTH_GB.contains(&n) => o.monthly = n,
                "pin" => o.pin = n != 0,
                "digits" => o.precision = n.min(2),
                "smooth" if SMOOTH.contains(&n) => o.smooth = n,
                "limit" if LIMIT_MB.contains(&n) => o.limit = n,
                "hide" => o.hide_full = n != 0,
                "panel" => o.panel = n != 0,
                _ => {}
            }
        }
        if !s.split_whitespace().any(|v| v.starts_with("lang=")) {
            o = Self {
                interval: o.interval,
                units: o.units,
                adapter: o.adapter,
                offset: o.offset,
                lock: o.lock,
                hide_full: o.hide_full,
                smooth: o.smooth,
                limit: o.limit,
                ..Self::default()
            };
        }
        if !s.split_whitespace().any(|v| v.starts_with("skin=")) {
            if o.colors == [0xff625d, 0xb9e63c] {
                o.colors = Self::default().colors;
            }
            if (o.face, o.size, o.weight) == (1, 11, 1) {
                o.face = 3;
                o.size = 12;
            }
        }
        o
    }
    pub fn encode(&self) -> String {
        format!("skin=13 stats={} unit={} tick={} px={} theme={} pos={} nic={} lock={} hide={} panel={} face={} weight={} lang={} two={} down={} up={} monthly={} pin={} digits={} smooth={} limit={} upload_first={} {}",
            self.stats as u8,self.units,self.interval,self.size,self.theme,self.offset,self.adapter,self.lock as u8,self.hide_full as u8,self.panel as u8,self.face,self.weight,self.lang,self.two as u8,self.colors[0],self.colors[1],self.monthly,self.pin as u8,self.precision,self.smooth,self.limit,self.upload_first as u8,self.extra.encode())
    }
}

/// GDI leaves an intensity mask. UpdateLayeredWindow expects premultiplied BGRA.
pub fn masked_pixel(mask: u32, color: u32, background: u32, panel: bool) -> u32 {
    let base = if panel { 235 } else { 4 }; // A nonzero alpha keeps the whole readout draggable
    let behind = (255 - mask) * base / 255;
    let mut out = (mask + behind) << 24;
    for shift in [0u32, 8, 16] {
        out |= ((((color >> shift) & 255) * mask + ((background >> shift) & 255) * behind + 127)
            / 255)
            << shift;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link(id: u128, bytes: u64) -> Link {
        Link {
            id,
            name: format!("nic-{id}"),
            hardware: id < 3,
            up: true,
            preferred: id == 3,
            bytes: [bytes, bytes / 2],
        }
    }
    #[test]
    fn new_links_and_resets() {
        let mut m = Meter::default();
        m.update(vec![link(1, 1000)], 0, 1.0, 1);
        assert_eq!(m.speed(0, 0), "—");
        m.update(vec![link(1, 1400), link(2, 9999)], 0, 0.5, 1);
        assert_eq!(m.rates, [800., 400.]);
        m.update(vec![link(1, 2), link(2, 3)], 0, 1., 1);
        assert_eq!(m.session, [400, 200]);
    }
    #[test]
    fn exclude_virtual_and_combine_hardware() {
        let mut m = Meter::default();
        for i in 1..=2 {
            m.update(
                vec![link(1, 20 * i), link(2, 40 * i), link(3, 60 * i)],
                0,
                2.,
                1,
            );
        }
        assert_eq!(m.rates, [30., 15.]);
        assert_eq!(m.active, [1, 2]);
    }
    #[test]
    fn manual_and_disconnected() {
        let mut m = Meter::default();
        for i in 1..=2 {
            m.update(vec![link(1, 30 * i), link(3, 10 * i)], 3, 1., 1);
        }
        assert_eq!(m.session, [10, 5]);
        m.update(vec![link(1, 50)], 3, 1., 1);
        assert!(!m.valid && m.active.is_empty());
        m.update(vec![link(3, 9999)], 3, 1., 1);
        assert_eq!(m.today, [10, 5]);
    }
    #[test]
    fn sleep_and_midnight() {
        let mut m = Meter::default();
        m.update(vec![link(1, 0)], 0, 1., 1);
        m.update(vec![link(1, 50)], 0, 123., 1);
        assert!(!m.valid);
        m.update(vec![link(1, 54)], 0, 1., 2);
        assert_eq!(m.session, [54, 27]);
        assert_eq!(m.today, [4, 2]);
    }
    #[test]
    fn fallback_and_history() {
        let mut m = Meter::default();
        for i in 0..100 {
            m.update(vec![link(3, i), link(4, 2 * i)], 0, 1., 1);
        }
        assert_eq!(m.session[0], 99);
        assert_eq!(m.history.len(), 60);
        m.reset_source();
        assert!(m.history.is_empty());
    }
    #[test]
    fn units() {
        assert_eq!(speed(12000., 0), "12 KB/s");
        assert_eq!(speed(125000., 1), "1 Mb/s");
        assert_eq!(speed(1024., 2), "1 KiB/s");
        assert_eq!(speed(999999., 0), "1 MB/s");
        assert_eq!(volume(0), "0 B");
    }
    #[test]
    fn cpu() {
        assert_eq!(cpu_usage([5, 9, 1], [15, 24, 6]), Some(50));
        assert_eq!(cpu_usage([0; 3], [0; 3]), None);
    }
    #[test]
    fn position() {
        assert_eq!(taskbar_x(0, 1920, 1700, 150, 0), 1550);
        assert_eq!(taskbar_x(0, 1366, 1200, 160, 800), 1206);
        assert_eq!(taskbar_x(-1024, 0, -300, 150, -1400), -1024);
    }

    #[test]
    fn options_roundtrip() {
        let x = Options {
            extra: Extra::default(),
            stats: false,
            units: 2,
            interval: 500,
            size: 13,
            theme: 2,
            offset: -32,
            adapter: u128::MAX,
            lock: true,
            face: 2,
            weight: 2,
            lang: 7,
            two: true,
            upload_first: true,
            colors: [1, 0xffffff],
            monthly: 100,
            pin: true,
            precision: 0,
            smooth: 3,
            limit: 5000,
            hide_full: false,
            panel: true,
        };
        assert_eq!(Options::parse(&x.encode()), x);
        assert_eq!(Options::parse(""), Options::default());
    }
    #[test]
    fn malformed_preferences() {
        let x = Options::parse("size=0 tick=8 nic=wrong pos=900000");
        assert_eq!(
            (x.size, x.interval, x.adapter, x.offset),
            (12, 1000, 0, 40000)
        );
    }
    #[test]
    fn alpha_is_premultiplied() {
        assert_eq!(masked_pixel(255, 0x5be5b1, 0, false), 0xff5be5b1);
        assert_eq!(masked_pixel(0, 0xffffff, 0, false), 0x04000000);
        for m in 0..=255 {
            for b in [true, false] {
                let c = masked_pixel(m, 0xf4dfbb, 0x71e5ff, b);
                for n in [0, 8, 16] {
                    assert!(((c >> n) & 255) <= c >> 24);
                }
            }
        }
    }
    #[test]
    fn decimal_places() {
        assert_eq!(speed(5000., 0), "5 KB/s");
        assert_eq!(speed(5240., 0), "5.24 KB/s");
        assert_eq!(speed(12500., 0), "12.5 KB/s");
        assert_eq!(speed(100., 0), "100 B/s");
    }

    #[test]
    fn v1_migration() {
        let v = Options::parse("size=130 pass=1 pos=-19 unit=1 stats=0");
        assert_eq!(
            (v.size, v.weight, v.offset, v.units, v.stats),
            (12, 1, -19, 1, false)
        );
        assert!(!v.encode().contains("pass="));
    }
    #[test]
    fn smooth_and_precision() {
        let mut m = Meter::default();
        for x in [0, 1000, 4000, 9000] {
            m.update(vec![link(1, x)], 0, 1., 1);
        }
        let mut o = Options {
            smooth: 3,
            ..Options::default()
        };
        assert_eq!(m.display(0, &o), "3.0 KB/s");
        assert_eq!(m.speed(0, 0), "5 KB/s");
        m.reset_source();
        m.update(vec![link(1, 0)], 0, 1., 1);
        m.update(vec![link(1, 9610)], 0, 1., 1);
        assert_eq!(m.display(0, &o), "9.6 KB/s");
        o.precision = 2;
        assert_eq!(m.display(0, &o), "10 KB/s");
        o.precision = 0;
        assert_eq!(m.display(0, &o), "9.61 KB/s");
    }
    #[test]
    fn quota() {
        let mut m = Meter {
            today: [499_999_999, 1],
            day: 20261222,
            ..Meter::default()
        };
        assert!(!m.should_alert(0));
        assert!(m.should_alert(500));
        m.alert_mb = 500;
        assert!(!m.should_alert(500));
        m.update(vec![], 0, 1., 20261223);
        assert_eq!(m.alert_mb, 0);
        assert_eq!(m.total(), 0);
    }
    #[test]
    fn recent_days() {
        let mut m = Meter::default();
        for d in 1..=12 {
            m.update(vec![], 0, 1., 20261200 + d);
            m.today = [100, 20];
        }
        let mut b = Meter {
            day: m.day,
            today: m.today,
            ..Meter::default()
        };
        b.load_recent(&m.encode_recent());
        assert_eq!(m.recent, b.recent);
        let csv = b.csv();
        assert_eq!(csv.lines().count(), 13);
        assert!(csv.contains("2026-12-06,100,20,120"));
        assert!(csv.contains("2026-12-05"));
    }

    #[test]
    fn watch() {
        let mut m = Meter::default();
        m.update(vec![link(1, 100)], 0, 1., 20261222);
        m.timer.toggle(m.session);
        m.update(vec![link(1, 200)], 0, 2., 20261222);
        m.update(vec![link(1, 400)], 0, 1., 20261222);
        m.timer.toggle(m.session);
        m.update(vec![link(1, 1000)], 0, 1., 20261222);
        assert_eq!(m.timer.bytes, [300, 150]);
        assert_eq!(m.timer.avg(0), 100.);
        assert_eq!(m.timer.peak[0], 200.);
    }
    #[test]
    fn periods() {
        let mut m = Meter {
            day: 20260101,
            today: [10, 10],
            ..Meter::default()
        };
        m.load_recent("20251231 30 45;20251228 80 64");
        assert_eq!(m.period(false), [10, 10]);
        assert_eq!(m.period(true), [40, 55]);
        assert_eq!(days_in_month(20240201), 29);
        assert_eq!(days_in_month(21000201), 28);
        m.today = [800000000, 0];
        assert_eq!(m.monthly_warning(1), 80);
        m.month_alert = 1080;
        assert_eq!(m.monthly_warning(1), 0);
        m.today[1] = 200000000;
        assert_eq!(m.monthly_warning(1), 100);
    }
    #[test]
    fn colors_upgrade() {
        let o = Options::parse("stats=1 px=14 unit=2 panel=0 nic=5643");
        assert!(!o.stats && o.panel && !o.two);
        assert_eq!(
            (o.lang, o.face, o.size, o.adapter, o.units),
            (0, 3, 12, 5643, 2)
        );
    }
}

pub const ALL: u128 = u128::MAX;
pub const ROUTED: u128 = ALL - 1;
pub const PHYSICAL: u128 = ALL - 2;

fn billing_date(month: u32, reset: u32) -> u32 {
    month * 100 + reset.clamp(1, days_in_month(month * 100 + 1))
}
pub fn cycle_start(day: u32, reset: u32) -> u32 {
    let month = day / 100;
    let start = billing_date(month, reset);
    if day >= start {
        start
    } else if month <= 100 {
        0
    } else {
        billing_date(month - if month % 100 == 1 { 89 } else { 1 }, reset)
    }
}
pub fn next_cycle(day: u32, reset: u32) -> u32 {
    let month = day / 100;
    billing_date(month + if month % 100 == 12 { 89 } else { 1 }, reset)
}

#[derive(Default)]
pub struct Visibility {
    candidate: Option<(usize, u64)>,
    hidden: bool,
}
impl Visibility {
    // Shell flyouts and transitions may cover the screen for just a few frames.
    pub fn update(&mut self, full: usize, now: u64) -> bool {
        if full == 0 {
            self.candidate = None;
            self.hidden = false
        } else if let Some((id, since)) = self.candidate.filter(|v| v.0 == full) {
            self.hidden = id != 0 && now.saturating_sub(since) >= 900;
        } else {
            self.candidate = Some((full, now));
        }
        self.hidden
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Extra {
    pub solar: bool,
    pub first: u32,
    pub auto_update: bool,
    pub graph: u32,
    pub arrows: u32,
    pub billing: u32,
    pub level: bool,
    pub mid: u32,
    pub high: u32,
    pub fixed: bool,
    pub wifi: bool,
    pub ping: bool,
    pub gpu: bool,
    pub free: bool,
    pub y: i32,
    pub screen: u32,
    pub middle: u32,
    pub opacity: u32,
    pub scale: u32,
    pub gap: i32,
    pub short: bool,
    pub cycle: bool,
    pub public: bool,
    pub target: u32,
    pub medium_color: u32,
    pub high_color: u32,
    pub graph_alpha: u32,
    pub mirror: bool,
    pub thermal: bool,
    pub fahrenheit: bool,
    pub dbl: u32,
    pub hover: bool,
}
impl Default for Extra {
    fn default() -> Self {
        Self {
            solar: false,
            first: 0,
            auto_update: false,
            graph: 0,
            arrows: 0,
            billing: 1,
            level: false,
            mid: 1,
            high: 10,
            fixed: false,
            wifi: false,
            ping: false,
            gpu: false,
            free: false,
            y: 0,
            screen: 0,
            middle: 0,
            opacity: 100,
            scale: 0,
            gap: 0,
            short: false,
            cycle: false,
            public: false,
            target: u32::from_be_bytes([1; 4]),
            medium_color: 0xffbd55,
            high_color: 0xff637e,
            graph_alpha: 85,
            mirror: false,
            thermal: false,
            fahrenheit: false,
            dbl: 0,
            hover: true,
        }
    }
}
impl Extra {
    fn encode(self) -> String {
        let Self {
            solar,
            first,
            auto_update,
            graph,
            arrows,
            billing,
            level,
            mid,
            high,
            fixed,
            wifi,
            ping,
            gpu,
            free,
            y,
            screen,
            middle,
            opacity,
            scale,
            gap,
            short,
            cycle,
            public,
            target,
            medium_color,
            high_color,
            graph_alpha,
            mirror,
            thermal,
            fahrenheit,
            dbl,
            hover,
        } = self;
        format!("solar={solar} first={first} auto_update={auto_update} graph={graph} arrows={arrows} billing={billing} level={level} mid={mid} high={high} fixed={fixed} wifi={wifi} ping={ping} gpu={gpu} free={free} y={y} screen={screen} middle={middle} opacity={opacity} scale={scale} gap={gap} short={short} cycle={cycle} public={public} target={target} medium_color={medium_color} high_color={high_color} graph_alpha={graph_alpha} mirror={mirror} thermal={thermal} fahrenheit={fahrenheit} dbl={dbl} hover={hover}")
    }
    fn parse(s: &str) -> Self {
        let mut o = Self::default();
        for (k, v) in s.split_whitespace().filter_map(|s| s.split_once('=')) {
            let n = v.parse::<u32>().unwrap_or(0);
            let yes = v == "true";
            match k {
                "solar" => o.solar = yes,
                "first" => o.first = n.min(6),
                "auto_update" => o.auto_update = yes,
                "graph" => o.graph = n.min(3),
                "arrows" => o.arrows = n.min(5),
                "billing" => o.billing = n.clamp(1, 31),
                "level" => o.level = yes,
                "mid" => o.mid = n.clamp(1, 99999),
                "high" => o.high = n.clamp(2, 100000),
                "fixed" => o.fixed = yes,
                "wifi" => o.wifi = yes,
                "ping" => o.ping = yes,
                "gpu" => o.gpu = yes,
                "free" => o.free = yes,
                "y" => o.y = v.parse::<i32>().unwrap_or(0).clamp(-40000, 40000),
                "screen" => o.screen = n.min(63),
                "middle" => o.middle = n.min(4),
                "opacity" => o.opacity = n.clamp(30, 100),
                "scale" => o.scale = n.min(100000),
                "gap" => o.gap = v.parse::<i32>().unwrap_or(0).clamp(-4, 4),
                "short" => o.short = yes,
                "cycle" => o.cycle = yes,
                "public" => o.public = yes,
                "target" => o.target = n,
                "medium_color" => o.medium_color = n.min(0xffffff),
                "high_color" => o.high_color = n.min(0xffffff),
                "mirror" => o.mirror = yes,
                "thermal" => o.thermal = yes,
                "fahrenheit" => o.fahrenheit = yes,
                "dbl" => o.dbl = n.min(4),
                "hover" => o.hover = yes,
                "graph_alpha" => o.graph_alpha = n.clamp(10, 100),
                _ => {}
            }
        }
        o.high = o.high.max(o.mid + 1);
        o
    }
}

#[cfg(test)]
mod extended_tests {
    use super::*;
    #[test]
    fn visibility_debounce() {
        let mut v = Visibility::default();
        assert!(!v.update(44, 0));
        assert!(!v.update(0, 300));
        assert!(!v.update(33, 600));
        assert!(!v.update(14, 1400));
        assert!(v.update(14, 2400));
        assert!(!v.update(0, 2450));
    }
    #[test]
    fn cycle_rollover() {
        assert_eq!(cycle_start(20260103, 20), 20251220);
        assert_eq!(cycle_start(20240301, 31), 20240229);
        assert_eq!(next_cycle(20240229, 31), 20240331);
        let mut m = Meter {
            day: 20260302,
            reset_day: 31,
            today: [2, 3],
            ..Default::default()
        };
        m.load_recent("20260228 5 6;20260227 500 500");
        assert_eq!(m.monthly_total(), 16);
    }
    #[test]
    fn migrated_settings() {
        let o = Options {
            extra: Extra {
                billing: 31,
                solar: true,
                first: 5,
                auto_update: true,
                graph: 2,
                y: -300,
                level: true,
                ..Default::default()
            },
            ..Default::default()
        };
        assert_eq!(Options::parse(&o.encode()), o);
        assert_eq!(Options::parse("skin=13 lang=7").extra, Extra::default());
    }
    #[test]
    fn network_modes() {
        let mut m = Meter::default();
        let links = vec![
            Link {
                id: 1,
                hardware: true,
                up: true,
                ..Default::default()
            },
            Link {
                id: 2,
                preferred: true,
                up: true,
                ..Default::default()
            },
        ];
        for (mode, want) in [(ROUTED, vec![2]), (ALL, vec![1, 2]), (PHYSICAL, vec![1])] {
            m.update(links.clone(), mode, 1., 20261223);
            assert_eq!(m.active, want)
        }
    }
}

pub fn tunnel_name(name: &str) -> bool {
    let s = name.to_ascii_lowercase();
    [
        "wireguard",
        "wintun",
        "vpn",
        "tap-windows",
        "tailscale",
        "zerotier",
        "tun2socks",
    ]
    .iter()
    .any(|k| s.contains(k))
}
#[test]
fn no_double_charge() {
    let sample = |n| {
        vec![
            Link {
                id: 1,
                up: true,
                hardware: true,
                bytes: [n, 0],
                ..Default::default()
            },
            Link {
                id: 2,
                up: true,
                preferred: true,
                hardware: !tunnel_name("WireGuard Tunnel"),
                bytes: [n, 0],
                ..Default::default()
            },
        ]
    };
    let mut m = Meter::default();
    m.update(sample(10), 0, 1., 20261224);
    m.update(sample(50), 0, 1., 20261224);
    assert_eq!(m.today, [40, 0]);
    assert_eq!(m.active, vec![1]);
}

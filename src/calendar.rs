// Canonical keys always remain Gregorian YYYYMMDD. Borkowski's break-year
// algorithm determines the March equinox date for the Persian civil calendar.
use crate::core::{days_in_month, ordinal};
use std::collections::BTreeMap;
pub type Days = BTreeMap<u32, [u64; 2]>;
fn nowruz(j: i32) -> u32 {
    let mut prev = -61;
    let mut count = -14;
    let mut span = 0;
    for b in [
        9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324, 2394,
        2456, 3178,
    ] {
        span = b - prev;
        if j < b {
            break;
        }
        count += span / 33 * 8 + span % 33 / 4;
        prev = b;
    }
    let n = j - prev;
    count += n / 33 * 8 + (n % 33 + 3) / 4;
    if span % 33 == 4 && span - n == 4 {
        count += 1
    }
    let y = j + 621;
    let march = 20 + count - (y / 4 - (y / 100 + 1) * 3 / 4 - 150);
    (y * 10000 + 300 + march) as u32
}
pub fn from_ord(n: u32) -> u32 {
    let mut y = (n - 1) / 366 + 1;
    while ordinal((y + 1) * 10000 + 101) <= n {
        y += 1
    }
    let mut d = y * 10000 + 101;
    let mut rest = n - ordinal(d);
    while rest >= days_in_month(d) {
        rest -= days_in_month(d);
        d += 100;
    }
    d + rest
}
pub fn view(d: u32, solar: bool) -> u32 {
    if !solar || d < 18000101 || d > 23001231 {
        return d;
    }
    let mut j = (d / 10000) as i32 - 621;
    if d < nowruz(j) {
        j -= 1
    }
    let n = ordinal(d) - ordinal(nowruz(j));
    let (m, k) = if n < 186 {
        (1 + n / 31, n % 31)
    } else {
        (7 + (n - 186) / 30, (n - 186) % 30)
    };
    j as u32 * 10000 + m * 100 + k + 1
}
pub fn fmt(d: u32, solar: bool) -> String {
    let x = view(d, solar);
    format!("{:04}/{:02}/{:02}", x / 10000, x / 100 % 100, x % 100)
}
pub fn key(x: u32, solar: bool) -> Option<u32> {
    let (y, m, d) = (x / 10000, x / 100 % 100, x % 100);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    if !solar {
        return ((1800..=2300).contains(&y) && d <= days_in_month(x)).then_some(x);
    }
    if !(1178..=1679).contains(&y) {
        return None;
    }
    let offset = if m <= 6 {
        (m - 1) * 31
    } else {
        186 + (m - 7) * 30
    };
    let g = from_ord(ordinal(nowruz(y as i32)) + offset + d - 1);
    (view(g, true) == x).then_some(g)
}
pub fn parse(s: &str, solar: bool) -> Option<u32> {
    let normalized: String = s
        .trim()
        .chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32(c as u32 - '۰' as u32 + 48).unwrap(),
            '٠'..='٩' => char::from_u32(c as u32 - '٠' as u32 + 48).unwrap(),
            _ => c,
        })
        .collect();
    let mut it = normalized.split(['/', '-', '.']);
    let mut x = 0;
    for len in [4, 2, 2] {
        let v = it.next()?;
        if v.is_empty() || v.len() > len || !v.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        x = x * 100 + v.parse::<u32>().ok()?;
    }
    if it.next().is_some() {
        return None;
    }
    key(x, solar)
}
pub fn week(d: u32, first: u32) -> u32 {
    let n = ordinal(d).max(1);
    n.saturating_sub((n + 6 - first.min(6)) % 7).max(1)
}
pub fn cycle(d: u32, reset: u32, solar: bool) -> u32 {
    if !solar || d < 18010101 {
        return crate::core::cycle_start(d, reset);
    }
    let cur = view(d, true) / 100 * 100 + 1;
    let first = key(cur, true).unwrap_or(d);
    let start = |m: u32| {
        (1..=reset.clamp(1, 31))
            .rev()
            .find_map(|day| key(m / 100 * 100 + day, true))
            .unwrap_or(first)
    };
    let a = start(cur);
    if a <= d {
        a
    } else {
        start(view(from_ord(ordinal(first) - 1), true))
    }
}
pub fn next(d: u32, reset: u32, solar: bool) -> u32 {
    if !solar || d < 18010101 {
        return crate::core::next_cycle(d, reset);
    }
    let x = view(d, true) / 100;
    let m = x + if x % 100 == 12 { 89 } else { 1 };
    (1..=reset.clamp(1, 31))
        .rev()
        .find_map(|day| key(m * 100 + day, true))
        .unwrap_or(d)
}
pub fn preset(today: u32, solar: bool, first: u32, id: u32) -> (u32, u32) {
    let month = cycle(today, 1, solar);
    let days = ordinal(today);
    match id {
        1 => (from_ord(week(today, first)), today),
        2 => (month, today),
        3 => {
            let end = from_ord(ordinal(month) - 1);
            (cycle(end, 1, solar), end)
        }
        4 => (
            key(view(today, solar) / 10000 * 10000 + 101, solar).unwrap_or(today),
            today,
        ),
        5 => (from_ord(days - 29), today),
        _ => (today, today),
    }
}
pub fn range(days: &Days, start: u32, end: u32, solar: bool) -> (String, String, [u64; 2], usize) {
    use std::fmt::Write;
    let mut csv =
        String::from("\u{feff}Gregorian,SolarHijri,DownloadBytes,UploadBytes,TotalBytes\r\n");
    let mut rows = String::new();
    let mut total = [0u64; 2];
    let mut count = 0;
    for (&day, &[rx, tx]) in days.range(start..=end).rev() {
        let sum = rx.saturating_add(tx);
        let _ = write!(
            csv,
            "{},{},{rx},{tx},{sum}\r\n",
            fmt(day, false),
            fmt(day, true)
        );
        let _ = write!(
            rows,
            "{}     ↓ {:>12}     ↑ {:>12}     Σ {:>12}\r\n",
            fmt(day, solar),
            crate::core::volume(rx),
            crate::core::volume(tx),
            crate::core::volume(sum)
        );
        total[0] = total[0].saturating_add(rx);
        total[1] = total[1].saturating_add(tx);
        count += 1;
    }
    (rows, csv, total, count)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anchors() {
        for (g, j) in [
            (20210321, 14000101),
            (20240320, 14030101),
            (20250320, 14031230),
            (20250321, 14040101),
            (20260321, 14050101),
            (20261223, 14051002),
        ] {
            assert_eq!(view(g, true), j);
        }
        assert_eq!(parse("۱۴۰۳/۱۲/۳۰", true), Some(20250320));
        assert_eq!(parse("١٤٠٤-١٢-٣٠", true), None);
        assert_eq!(parse("2025/2/29", false), None);
    }
    #[test]
    fn roundtrip() {
        for n in ordinal(19000101)..=ordinal(21001231) {
            let d = from_ord(n);
            assert_eq!(ordinal(d), n);
            assert_eq!(key(view(d, true), true), Some(d));
        }
    }
    #[test]
    fn periods() {
        assert_eq!(preset(20260322, true, 5, 1), (20260321, 20260322));
        assert_eq!(preset(20260322, false, 0, 1), (20260316, 20260322));
        assert_eq!(preset(20250321, true, 5, 3), (20250219, 20250320));
        assert_eq!(cycle(20250321, 31, true), 20250320);
        assert_eq!(next(20250320, 31, true), 20250420);
    }
    #[test]
    fn dashboard_periods() {
        let mut m = crate::core::Meter {
            day: 20250322,
            solar: true,
            first: 5,
            reset_day: 1,
            today: [5, 9],
            ..Default::default()
        };
        m.recent.extend([(20250321, [7, 5]), (20250320, [10, 20])]);
        assert_eq!(m.period(true), [5, 9]);
        assert_eq!(m.period(false), [12, 14]);
        m.first = 0;
        assert_eq!(m.period(true), [22, 34]);
        m.solar = false;
        assert_eq!(m.period(false), [22, 34]);
    }
    #[test]
    fn inclusive() {
        let d = Days::from([
            (20250320, [100, 30]),
            (20250321, [20, 10]),
            (20250322, [50, 6]),
        ]);
        let (_, s, t, n) = range(&d, 20250320, 20250321, true);
        assert_eq!((t, n), ([120, 40], 2));
        assert!(s.contains("1403/12/30"));
        assert!(s.contains("1404/01/01"));
    }
}

// Annual calendar, https://www.avazehgostar.com/file/pdf/calendar_1405
// The year is explicit because lunar observances shift between Solar years.
pub fn holidays_1405() -> BTreeMap<u32, String> {
    [
        (101, "نوروز و فطر"),
        (102, "نوروز و فطر"),
        (103, "نوروز"),
        (104, "نوروز"),
        (112, "جمهوری اسلامی"),
        (113, "روز طبیعت"),
        (125, "شهادت امام صادق"),
        (306, "قربان"),
        (314, "غدیر و رحلت امام خمینی"),
        (315, "قیام خرداد"),
        (403, "تاسوعا"),
        (404, "عاشورا"),
        (513, "اربعین"),
        (521, "رحلت پیامبر و شهادت امام حسن"),
        (522, "شهادت امام رضا"),
        (530, "شهادت امام عسکری"),
        (608, "میلاد پیامبر و امام صادق"),
        (822, "شهادت حضرت زهرا"),
        (1002, "میلاد امام علی"),
        (1016, "مبعث"),
        (1104, "نیمه شعبان"),
        (1122, "پیروزی انقلاب"),
        (1209, "شهادت امام علی"),
        (1219, "فطر"),
        (1220, "فطر"),
        (1229, "ملی شدن نفت"),
    ]
    .into_iter()
    .filter_map(|(md, label)| Some((key(14050000 + md, true)?, label.into())))
    .collect()
}
#[test]
fn annual_calendar() {
    let h = holidays_1405();
    assert_eq!(h.len(), 26);
    assert!(h.contains_key(&20260321));
    assert!(h.contains_key(&20270320));
    assert_eq!(h[&20261223], "میلاد امام علی");
    assert!(!h.contains_key(&20270321));
}

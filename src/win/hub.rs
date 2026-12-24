use super::*;
use crate::{calendar::*, center::*};
use std::{
    io::{Read, Write},
    net::Ipv4Addr,
    sync::mpsc,
    thread,
    time::Duration,
};
pub(super) fn folder() -> Option<std::path::PathBuf> {
    Some(std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Navaa"))
}
pub(super) fn record(text: &str) {
    if let Some(dir) = folder() {
        let path = dir.join("events.log");
        let _ = std::fs::create_dir_all(&dir);
        if path.metadata().is_ok_and(|m| m.len() > 1024 * 1024) {
            let _ = std::fs::rename(&path, dir.join("events.old"));
        }
        if let Ok(mut f) = std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(path)
        {
            let (d, h, m) = unsafe { clock() };
            let _ = writeln!(f, "{d}  {h:02}:{m:02}  {}", text.replace(['\n', '\r'], " "));
        }
    }
}
pub(super) unsafe fn init(a: &mut App) {
    let h = &mut a.ui.desk.hub;
    if let Some(p) = string(KEY, "Center")
        .and_then(|s| serde_json::from_str(&s).ok())
        .and_then(|v| Profile::decode(&v))
    {
        h.cfg = p;
    }
    h.wlan.totals = string(KEY, "WiFiUsage")
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    h.apps.pct = h.cfg.pct;
    h.domestic = a.log.domestic();
    load_ranges(h);
    extensions(h);
    h.init(day(), a.opt.extra.solar);
    h.hours = a.log.hourly();
    h.light = a.light;
    h.notice = "Ctrl+4   ·   Navaa 1.8".into();
}
pub(super) unsafe fn persist(a: &App) -> bool {
    put(KEY, "Center", &a.ui.desk.hub.cfg.encode().to_string())
}
pub(super) unsafe fn refresh(a: &mut App) {
    let h = &mut a.ui.desk.hub;
    h.hours = a.log.hourly();
    h.domestic = a.log.domestic();
    h.days = a.log.days(18000101, day());
    h.days.extend(a.meter.recent.iter().copied());
    h.days.insert(a.meter.day, a.meter.today);
}
pub(super) unsafe fn action(h: HWND, id: u16) {
    if id == 569 {
        if let Some(csv) = state(|a| {
            refresh(a);
            a.ui.desk.hub.invoice(day())
        }) {
            settings::save_as(h, "csv", &csv)
        }
        return;
    }
    if id == 566 {
        state(|a| {
            let h = &mut a.ui.desk.hub;
            if !h.phone.is_empty() {
                h.phone.clear();
                service(false, String::new(), Some(String::new()));
            } else if !a.meter.paused {
                use windows_sys::Win32::Security::Cryptography::*;
                let mut bytes = [0; 8];
                if BCryptGenRandom(
                    null_mut(),
                    bytes.as_mut_ptr(),
                    8,
                    BCRYPT_USE_SYSTEM_PREFERRED_RNG,
                ) == 0
                {
                    h.phone = format!("{:010}", u64::from_ne_bytes(bytes) % 10_000_000_000);
                    service(true,serde_json::json!({"downloadBps":a.meter.rates[0],"uploadBps":a.meter.rates[1],"today":a.meter.today}).to_string(),Some(h.phone.clone()));
                    if PHONE.with(|x| x.borrow().is_none()) {
                        h.phone.clear();
                        h.notice = "USB port 18762 unavailable".into();
                    }
                }
            }
            a.paint()
        });
        return;
    }
    if id == 560 {
        if state(|a|!a.ui.desk.hub.apps.enabled)==Some(true) && MessageBoxW(h,w(tools::local("Start per-app TCP + UDP event counters? If unavailable, Navaa will try sampled TCP counters. No payloads are collected.","پایش رویدادهای TCP و UDP فعال شود؟ در صورت نبود مجوز، فقط شمارنده‌های نمونه‌برداری TCP امتحان می‌شوند. محتوای بسته‌ها خوانده نمی‌شود.")).as_ptr(),w("Navaa").as_ptr(),MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION)!=IDYES{return}
        state(|a| {
            let apps = &mut a.ui.desk.hub.apps;
            apps.enabled = !apps.enabled;
            if !apps.enabled {
                events::stop();
                apps.etw = false;
            } else if !a.meter.paused {
                apps.status = events::start();
                apps.etw = apps.status == 0;
                apps.time = Some(Instant::now());
            }
            apps.reset();
            FLOW.with(|s| *s.borrow_mut() = None);
            a.paint()
        });
        return;
    }
    if id == 561 {
        if let Some(csv) = state(|a| a.ui.desk.hub.apps.report()) {
            settings::save_as(h, "csv", &csv)
        }
        return;
    }
    if matches!(id, 562..=565) {
        state(|a| {
            let h = &mut a.ui.desk.hub;
            let apps = &mut h.apps;
            match id {
                562 => apps.page = apps.page.saturating_sub(1),
                563 => {
                    if (apps.page + 1) * 7 < apps.rows.len() {
                        apps.page += 1
                    }
                }
                564 => {
                    apps.pct = if apps.pct >= 100 {
                        0
                    } else {
                        (apps.pct + 25).min(100)
                    };
                    h.cfg.pct = apps.pct;
                    persist(a);
                }
                _ => {
                    apps.reset();
                    apps.rows.clear();
                    apps.tunnel = 0;
                    events::take();
                    apps.page = 0;
                    FLOW.with(|s| *s.borrow_mut() = None);
                    load_ranges(h);
                }
            }
            a.paint()
        });
        return;
    }
    if matches!(id, 539 | 540) {
        benchmark(h, id == 539);
        return;
    }
    if (480..=483).contains(&id) {
        let Some(days) = state(|a| {
            refresh(a);
            a.ui.desk.hub.days.clone()
        }) else {
            return;
        };
        if days.is_empty() {
            return;
        }
        let (ext, bytes) = match id {
            480 => ("xlsx", crate::formats::xlsx(&days)),
            481 => ("pdf", crate::formats::pdf(&days)),
            482 => ("csv", range(&days, 0, u32::MAX, false).1.into_bytes()),
            _ => ("json", serde_json::to_vec(&days).unwrap_or_default()),
        };
        settings::save_bytes(h, ext, &bytes);
        return;
    }
    if (490..=493).contains(&id) {
        backup(h, id);
        return;
    }
    if id == 489 {
        state(|a| {
            let h = &mut a.ui.desk.hub;
            h.cfg.flags ^= 4096;
            if !h.cfg.on(4096) {
                h.ip = h.ip.split_whitespace().next().unwrap_or_default().into();
            }
            h.last_public = 0;
            h.updated = 0;
            persist(a)
        });
        return;
    }
    if id == 486 {
        let lines = folder()
            .and_then(|f| std::fs::read_to_string(f.join("events.log")).ok())
            .unwrap_or_default();
        page(8);
        state(|a| {
            a.page = 11;
            a.ui.desk.lines = lines.lines().rev().take(500).map(str::to_owned).collect();
            if a.ui.desk.lines.is_empty() {
                a.ui.desk.lines.push("—".into())
            }
        });
        return;
    }
    if id == 210 {
        page(10);
        state(|a| {
            refresh(a);
            a.ui.desk.hub.month = cycle(day(), 1, a.opt.extra.solar);
        });
        return;
    }
    let ok = state(|a| {
        let solar = a.opt.extra.solar;
        let d = &mut a.ui.desk;
        d.error = false;
        let c = &mut d.hub;
        match id {
            530..=538 => {
                let w = &mut c.wlan;
                match id {
                    537 => w.page = w.page.saturating_sub(1),
                    538 => {
                        if (w.page + 1) * 7 < w.totals.len() {
                            w.page += 1
                        }
                    }
                    _ => {
                        if let Some((_, limited)) =
                            w.totals.values_mut().nth(w.page * 7 + (id - 530) as usize)
                        {
                            *limited = !*limited;
                            put(
                                KEY,
                                "WiFiUsage",
                                &serde_json::to_string(&w.totals).unwrap_or_default(),
                            );
                        }
                    }
                }
            }
            550 | 551 => return true,
            552..=555 => {
                let i = (id - 552) as usize;
                c.cfg.style[i] = (c.cfg.style[i] + 1) % if i < 2 { 5 } else { 7 };
            }
            556 => extensions(c),
            557 => c.cfg.style = [0; 4],
            558 => {
                let mut o = a.opt;
                o.upload_first = !o.upload_first;
                if !o.save() {
                    return false;
                }
                a.opt = o;
                return true;
            }
            568 => {
                let i = c.cfg.slot;
                c.cfg.prepaid[i] = !c.cfg.prepaid[i];
            }
            567 => {
                c.cfg.backdrop = (c.cfg.backdrop + 1) % 3;
            }
            559 => {
                c.cfg.flags ^= STILL;
                c.motion = None;
            }
            410..=419 => {
                let tab = (id - 410) as usize;
                if c.tab != tab && !c.cfg.on(STILL | ECO) {
                    c.motion = Some((c.tab, Instant::now()));
                    SetTimer(h, 17, 20, None);
                }
                c.tab = tab;
            }
            420..=429 | 430..=433 | 440..=442 => {
                d.editing = id;
                d.selected = true;
                d.buffer = c.field(id, solar);
                return true;
            }
            450..=461 => {
                c.cfg.flags ^= 1 << (id - 450);
                c.updated = 0;
                if id == 455 {
                    c.q = Default::default();
                }
                if id == 461 && !c.cfg.on(API) {
                    serve(false, String::new());
                    c.serving = false;
                }
            }
            470..=472 => c.cfg.slot = (id - 470) as usize,
            473 => c.cfg.rial = !c.cfg.rial,
            474..=477 => c.group = (id - 474) as usize,
            478 | 479 => {
                if id == 478 && c.month > 18020101 {
                    c.month = cycle(from_ord(ordinal(c.month) - 1), 1, solar)
                } else if id == 479 && c.month < 22991201 {
                    c.month = next(c.month, 1, solar)
                }
                c.selected = c.month;
            }
            487 => c.cfg.theme = (c.cfg.theme + 1) % 3,
            488 => {
                c.cfg.palette = (c.cfg.palette + 1) % 4;
                let mut o = a.opt;
                o.colors = [
                    [ui::MINT, ui::LILAC],
                    [0x5bc5ff, 0xffb36b],
                    [0xff90bd, 0x7be7ff],
                    [0xffd860, 0x65e4a1],
                ][c.cfg.palette];
                if !o.save() {
                    return false;
                }
                a.opt = o;
            }
            494..=497 => {
                let mut o = a.opt;
                o.two = id == 495 || id == 497;
                o.stats = id == 497;
                o.panel = id != 494;
                o.extra.graph = if id == 496 { 2 } else { 0 };
                o.extra.cycle = false;
                o.extra.gpu = id == 497;
                o.face = 3;
                o.size = if id == 494 { 11 } else { 12 };
                if !o.save() {
                    return false;
                }
                let old = a.opt;
                a.opt = o;
                a.changed(old);
                return true;
            }
            700..=730 => c.selected = from_ord(ordinal(c.month) + (id - 700) as u32),
            800..=819 => {
                if let Some(&(k, _)) = c.grouped(solar, a.opt.extra.first).get((id - 800) as usize)
                {
                    c.month = cycle(k, 1, solar);
                    c.selected = k;
                    c.tab = 2
                }
            }
            _ => (),
        }
        persist(a)
    });
    if ok == Some(false) {
        warning(msg("saveerr"))
    }
}
unsafe fn backup(h: HWND, id: u16) {
    if id == 492 {
        tools::json(h);
        return;
    }
    if id == 490 {
        if let Some(text) = state(|a| {
            serde_json::json!({"navaa":1,"options":a.opt.encode(),"center":a.ui.desk.hub.cfg.encode()}).to_string()
        }) {
            settings::save_as(h, "json", &text)
        }
        return;
    }
    let Some(value) = settings::read_json(h) else {
        return;
    };
    let prompt = if id == 493 {
        tools::local(
            "Replace usage history including today?",
            "تاریخچه مصرف، از جمله امروز، جایگزین شود؟",
        )
    } else {
        tools::local(
            "Restore preferences? Probes, API, startup and update permissions stay local.",
            "تنظیمات بازیابی شود؟ مجوزهای ارتباط، اجرا و به‌روزرسانی از فایل منتقل نمی‌شوند.",
        )
    };
    if MessageBoxW(
        h,
        w(prompt).as_ptr(),
        w("Navaa").as_ptr(),
        MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2,
    ) != IDYES
    {
        return;
    }
    if state(|a| -> Option<()> {
        if id == 491 {
            if value["navaa"] != 1 {
                return None;
            }
            let raw = value["options"].as_str()?;
            let mut o = Options::parse(raw);
            if o.encode() != raw {
                return None;
            }
            let mut cfg = Profile::decode(&value["center"])?;
            cfg.flags &= !(PROBE | API | 4096 | WEAK);
            o.extra.ping = false;
            o.extra.thermal = false;
            o.extra.wifi = false;
            o.extra.auto_update = a.opt.extra.auto_update;
            let old = a.opt;
            if !o.save() {
                return None;
            }
            let prev = std::mem::replace(&mut a.ui.desk.hub.cfg, cfg);
            if !persist(a) {
                a.ui.desk.hub.cfg = prev;
                old.save();
                return None;
            }
            a.opt = o;
            a.ui.desk.hub.apps.pct = a.ui.desk.hub.cfg.pct;
            a.changed(old);
        } else {
            let mut days = a.log.import(&value, day()).ok()?;
            let m = &mut a.meter;
            m.day = day();
            m.today = days.remove(&m.day).unwrap_or_default();
            m.recent = days.into_iter().rev().take(365).collect();
            m.hours = [[0; 2]; 24];
            m.month_alert = 0;
            m.alert_mb = 0;
            m.reset_source();
            for row in value["hours"].as_array()? {
                let k = row["local"].as_u64()?;
                if k / 100 == m.day as u64 {
                    m.hours[(k % 100) as usize] = [row["rx"].as_u64()?, row["tx"].as_u64()?]
                }
            }
            flush(m);
            a.ui.desk.days.clear();
            a.ui.desk.history_key = 0;
            refresh(a);
        }
        a.ui.desk.hub.notice = "OK".into();
        Some(())
    })
    .flatten()
    .is_none()
    {
        warning(msg("saveerr"))
    }
}
#[derive(Default)]
struct Snapshot {
    targets: [u32; 3],
    delay: [Option<u32>; 3],
    wifi: String,
    pair: Option<Association>,
    local: String,
    ip: String,
    io: [f64; 2],
    freq: String,
}
thread_local! {
 static PENDING:RefCell<Option<mpsc::Receiver<Snapshot>>>=const{RefCell::new(None)};
 static PHONE:RefCell<Option<(std::sync::Arc<std::sync::atomic::AtomicBool>,std::sync::Arc<std::sync::Mutex<String>>)>>=const{RefCell::new(None)};
 static SERVICE:RefCell<Option<(std::sync::Arc<std::sync::atomic::AtomicBool>,std::sync::Arc<std::sync::Mutex<String>>)>>=const{RefCell::new(None)};
}
fn serve(enabled: bool, body: String) {
    service(enabled, body, None)
}
fn service(enabled: bool, body: String, code: Option<String>) {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    };
    let slot = if code.is_some() { &PHONE } else { &SERVICE };
    slot.with(|s| {
        let mut job = s.borrow_mut();
        if !enabled {
            if let Some((flag, _)) = job.take() {
                flag.store(false, Ordering::Relaxed);
            }
            return;
        }
        if let Some((_, snapshot)) = job.as_ref() {
            if let Ok(mut v) = snapshot.lock() {
                *v = body;
            }
            return;
        }
        let Ok(listener) = std::net::TcpListener::bind(if code.is_some() {
            "127.0.0.1:18762"
        } else {
            "127.0.0.1:18761"
        }) else {
            record("API bind failed");
            return;
        };
        if listener.set_nonblocking(true).is_err() {
            return;
        }
        let flag = Arc::new(AtomicBool::new(true));
        let data = Arc::new(Mutex::new(body));
        *job = Some((flag.clone(), data.clone()));
        thread::spawn(move || {
            while flag.load(Ordering::Relaxed) {
                if let Ok((mut sock, _)) = listener.accept() {
                    let timeout = Some(Duration::from_millis(300));
                    let _ = sock.set_read_timeout(timeout);
                    let _ = sock.set_write_timeout(timeout);
                    let mut buf = [0; 4096];
                    let mut used = 0;
                    let begin = Instant::now();
                    while used < buf.len() && begin.elapsed() < Duration::from_millis(350) {
                        let n = sock.read(&mut buf[used..]).unwrap_or_default();
                        if n == 0 {
                            break;
                        }
                        used += n;
                        if buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
                            break;
                        }
                    }
                    let req = String::from_utf8_lossy(&buf[..used]).to_ascii_lowercase();
                    let data = data.lock().map(|v| v.clone()).unwrap_or_default();
                    if let Some(reply) = match &code {
                        Some(key) => crate::diagnostics::phone_response(&req, &data, key),
                        None => crate::diagnostics::response(&req, &data),
                    } {
                        if flag.load(Ordering::Relaxed) {
                            let _ = sock.write_all(reply.as_bytes());
                        }
                    }
                } else {
                    thread::sleep(Duration::from_millis(120))
                }
            }
        });
    });
}
fn snapshot(p: Profile, device: bool, wifi: bool, external: bool) -> Snapshot {
    let mut row = Snapshot::default();
    if p.on(PROBE) {
        row.targets = [
            unsafe { sensors::destination(Extra::default()) }
                .map(u32::from)
                .unwrap_or(0),
            p.targets[0],
            p.targets[1],
        ];
        let handles = row.targets.map(|t| {
            if t == 0 {
                None
            } else {
                Some(thread::spawn(move || unsafe {
                    sensors::probe(Ipv4Addr::from(t))
                }))
            }
        });
        row.delay = handles.map(|o| o.and_then(|j| j.join().ok().flatten()));
    }
    if wifi {
        let (label, pair) = unsafe { sensors::association() };
        row.wifi = label.unwrap_or_default();
        row.pair = pair.and_then(|(name, id)| {
            unsafe { links() }
                .iter()
                .find(|l| l.up && l.id == id)
                .map(|l| (name, id, l.bytes))
        });
    }
    if device {
        (row.io, row.freq) = unsafe { sensors::disk() };
    }
    if device || external {
        if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if s.connect("192.0.2.1:80").is_ok() {
                if let Ok(a) = s.local_addr() {
                    row.local = a.ip().to_string();
                }
            }
        }
    }
    if external {
        if let Ok(body) = unsafe { updater::fetch("api.ipify.org", "/", 128) } {
            if let Ok(ip) = String::from_utf8_lossy(&body)
                .trim()
                .parse::<std::net::IpAddr>()
            {
                row.ip = ip.to_string()
            }
        }
    }
    row
}
pub(super) unsafe fn monitor(a: &mut App) {
    let visible = IsWindowVisible(a.dash) != 0 && IsIconic(a.dash) == 0;
    let device = visible && a.page == 10 && a.ui.desk.hub.tab == 4;
    let h = &mut a.ui.desk.hub;
    let p = h.cfg.clone();
    let now = a.epoch.elapsed().as_secs() + 1;
    if !a.opt.extra.wifi {
        h.wlan.last = None;
    }
    h.light = a.light;
    if h.apps.enabled && h.apps.etw {
        if let Some((batch, lost)) = events::take() {
            let time = Instant::now();
            let dt = h
                .apps
                .time
                .replace(time)
                .map_or(1., |v| time.duration_since(v).as_secs_f64());
            h.apps.denied = h.apps.denied.saturating_add(lost);
            let add = h
                .apps
                .events(batch, &events::addresses(&a.meter.active), dt, |id| {
                    events::process(id)
                });
            if add > 0 && a.opt.adapter != ALL {
                let key = a.meter.day * 100 + a.meter.hour as u32;
                if a.log.add_domestic(key, add) {
                    let n = h.domestic.entry(key).or_default();
                    *n = n.saturating_add(add);
                } else {
                    record("Domestic usage write failed");
                }
            }
        } else {
            events::stop();
            h.apps.etw = false;
            h.apps.status = 1;
        }
    } else {
        poll_apps(&mut h.apps);
    }
    h.add_stats([a.cpu_pct, a.meter.gpu[0], a.ram_pct, a.meter.gpu[1]]);
    let prev = h.idle;
    h.idle = if a.meter.valid && a.meter.rates.iter().sum::<f64>() < 1. {
        prev.saturating_add(1)
    } else {
        0
    };
    if (prev >= 15) != (h.idle >= 15) || h.updated == 0 {
        SetTimer(a.hwnd, 1, p.tick(a.opt.interval, h.idle), None);
    }
    let power = p.on(ECO);
    let mut alert = None;
    if p.on(ALERT) && surge(&a.ui.desk.samples) {
        alert = Some("Traffic spike detected")
    }
    if let Some(row) = a.sensors.history.back() {
        h.sensors = row.thermal.lines().map(str::to_string).collect();
        if p.on(HOT)
            && h.sensors.iter().any(|s| {
                let f = s.ends_with("°F");
                if !f && !s.ends_with("°C") {
                    return false;
                }
                let v = s
                    .trim_end_matches("°C")
                    .trim_end_matches("°F")
                    .split_whitespace()
                    .last()
                    .and_then(|x| x.replace(',', ".").parse::<f32>().ok())
                    .unwrap_or_default();
                (if f { (v - 32.) / 1.8 } else { v }) >= p.threshold as f32
            })
        {
            alert = Some("Temperature limit reached");
        }
    }
    PENDING.with(|s| {
        let mut job = s.borrow_mut();
        if let Some(rx) = job.as_ref() {
            match rx.try_recv() {
                Ok(row) => {
                    *job = None;
                    if p.on(PROBE) && row.targets[1..] == p.targets {
                        for i in 0..3 {
                            let t = row.targets[i];
                            if h.active[i] != t || h.updated > 0 && now > h.updated + 35 {
                                h.q[i] = Quality::default();
                                h.active[i] = t
                            }
                            if t == 0 {
                                continue;
                            }
                            let q = &mut h.q[i];
                            let before = q.cuts;
                            if let Some(len) = q.push(row.delay[i], now) {
                                record(&format!(
                                    "ICMP {} restored after {len}s",
                                    ["router", "domestic", "global"][i]
                                ));
                            }
                            if q.cuts != before {
                                record(&format!(
                                    "ICMP {} unreachable",
                                    ["router", "domestic", "global"][i]
                                ));
                            }
                        }
                    }
                    if a.opt.extra.wifi {
                        let changed = h.wlan.last.as_ref().map(|v| (&v.0, v.1))
                            != row.pair.as_ref().map(|v| (&v.0, v.1));
                        if changed {
                            if let Some((name, _, _)) = &h.wlan.last {
                                record(&format!("Wi-Fi left  {name}"))
                            }
                            if let Some((name, _, _)) = &row.pair {
                                record(&format!("Wi-Fi joined  {name}"))
                            }
                        }
                        h.wlan.sample(row.pair);
                        if changed || now >= h.wlan.saved + 30 {
                            h.wlan.saved = now;
                            if !put(
                                KEY,
                                "WiFiUsage",
                                &serde_json::to_string(&h.wlan.totals).unwrap_or_default(),
                            ) {
                                record("Wi-Fi history write failed");
                            }
                        }
                    } else {
                        h.wlan.last = None;
                    }
                    if !row.wifi.is_empty() {
                        if p.on(WEAK)
                            && row
                                .wifi
                                .split_whitespace()
                                .find_map(|x| x.strip_suffix('%')?.parse::<u32>().ok())
                                .is_some_and(|n| n < 35)
                        {
                            alert = Some("Weak Wi-Fi signal")
                        }
                        h.wifi = row.wifi;
                    } else {
                        h.wifi.clear()
                    }
                    if !row.local.is_empty() {
                        if !h.ip.is_empty()
                            && h.ip.split_whitespace().next() != Some(row.local.as_str())
                        {
                            record("Local IP changed");
                        }
                        let old = h.ip.split("     ").nth(1).unwrap_or_default();
                        if p.on(4096) && !row.ip.is_empty() && !old.is_empty() && row.ip != old {
                            record("Public IP changed");
                            alert = Some("Public IP changed");
                        }
                        h.ip = format!(
                            "{}     {}",
                            row.local,
                            if !p.on(4096) {
                                ""
                            } else if row.ip.is_empty() {
                                old
                            } else {
                                &row.ip
                            }
                        );
                    }
                    if device {
                        h.io = row.io;
                        h.freq = row.freq;
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => *job = None,
                _ => (),
            }
        }
        if job.is_none() && (now >= h.updated + if power { 6 } else { 3 } || h.updated == 0) {
            h.updated = now;
            let wifi = a.opt.extra.wifi || p.on(WEAK);
            let external =
                p.on(4096) && now >= h.last_public + 300 || p.on(4096) && h.last_public == 0;
            if external {
                h.last_public = now;
            }
            if device || p.on(PROBE) || wifi || external {
                let (tx, rx) = mpsc::channel();
                *job = Some(rx);
                let cfg = p.clone();
                thread::spawn(move || {
                    let _ = tx.send(snapshot(cfg, device, wifi, external));
                });
            }
        }
    });
    if !h.phone.is_empty() {
        service(true,serde_json::json!({"downloadBps":a.meter.rates[0],"uploadBps":a.meter.rates[1],"today":a.meter.today}).to_string(),Some(h.phone.clone()));
    }
    if p.on(API) || h.serving {
        serve(p.on(API),serde_json::json!({"downloadBps":a.meter.rates[0],"uploadBps":a.meter.rates[1],"cpu":a.cpu_pct,"ram":a.ram_pct,"today":a.meter.today}).to_string());
        h.serving = p.on(API);
    }
    if let Some(note) = alert {
        if now >= h.cooldown as u64 {
            h.cooldown = now as u32 + 120;
            record(note);
            h.notice = note.into();
            h.alert = Some(note.into());
        }
    }
    a.meter.added_width = 160 * u32::from(p.on(BALANCE)) + 192 * u32::from(p.on(TEMP));
    if p.on(BALANCE) {
        let u = h.usage(a.meter.day);
        if p.plan().gb > 0 {
            a.meter.badges += &format!("   {} / {}", volume(u.charged), volume(u.left));
        }
    }
    if p.on(TEMP) {
        for label in ["CPU", "GPU"] {
            if let Some(s) = h
                .sensors
                .iter()
                .find(|l| l.starts_with(label) && l.contains('°'))
            {
                a.meter.badges += &format!("   {s}")
            }
        }
    }
}
thread_local! {static NORMAL:RefCell<Option<RECT>>=const{RefCell::new(None)};}
pub(super) unsafe fn fullscreen(hwnd: HWND) {
    let mut mi: MONITORINFO = zeroed();
    mi.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
        return;
    }
    let r = NORMAL.with(|s| {
        let mut old = s.borrow_mut();
        if let Some(r) = old.take() {
            r
        } else {
            let mut r = zeroed();
            GetWindowRect(hwnd, &mut r);
            *old = Some(r);
            mi.rcMonitor
        }
    });
    SetWindowPos(
        hwnd,
        null_mut(),
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_NOZORDER,
    );
    SetWindowRgn(hwnd, null_mut(), 1);
}
pub(super) fn stop_api() {
    service(false, String::new(), Some(String::new()));
    serve(false, String::new())
}
pub(super) unsafe fn monthly(a: &mut App) {
    if !a.ui.desk.hub.cfg.on(MONTH) {
        return;
    }
    let solar = a.opt.extra.solar;
    let (from, to) = preset(day(), solar, 0, 3);
    let name = format!("Monthly-{}-{}", solar as u8, from);
    if string(KEY, "LastMonth").as_deref() == Some(&name) {
        return;
    }
    let mut days = a.log.days(from, to);
    for &(day, values) in &a.meter.recent {
        if day >= from && day <= to {
            days.insert(day, values);
        }
    }
    if let Some(dir) = folder() {
        let dest = dir.join("Reports");
        if std::fs::create_dir_all(&dest)
            .and_then(|_| {
                std::fs::write(
                    dest.join(format!("{name}.csv")),
                    range(&days, from, to, solar).1,
                )
            })
            .is_ok()
        {
            put(KEY, "LastMonth", &name);
        } else {
            record("Month export failed")
        }
    }
}
pub(super) fn reset_pending() {
    FLOW.with(|s| *s.borrow_mut() = None);
    PENDING.with(|p| *p.borrow_mut() = None);
}
type Report = (String, Option<[f64; 2]>);
thread_local! { static TEST: RefCell<Option<mpsc::Receiver<Report>>>=const{RefCell::new(None)}; }
unsafe fn benchmark(hwnd: HWND, speed: bool) {
    if TEST.with(|t| t.borrow().is_some()) {
        return;
    }
    let text = if speed {
        tools::local("Transfer 4 MB down and 1 MB up (generated data) via speed.cloudflare.com? Data charges may apply.","برای آزمون سرعت، ۴ مگابایت دانلود و ۱ مگابایت دادهٔ آزمایشی به سرور کلادفلر ارسال شود؟ هزینهٔ ترافیک ممکن است اعمال شود.")
    } else {
        tools::local("Query example.com three times each via 1.1.1.1, 8.8.8.8 and 9.9.9.9? System settings will not change.","درخواست آزمایشی دامنهٔ example.com به سه سرویس کلادفلر، گوگل و کواد۹ ارسال شود؟ تنظیمات سیستم تغییر نمی‌کند.")
    };
    if MessageBoxW(
        hwnd,
        w(text).as_ptr(),
        w("Navaa").as_ptr(),
        MB_YESNO | MB_ICONQUESTION,
    ) != IDYES
    {
        return;
    }
    let (tx, rx) = mpsc::channel();
    TEST.with(|t| *t.borrow_mut() = Some(rx));
    state(|a| {
        let h = &mut a.ui.desk.hub;
        h.notice = "Testing…".into();
        if speed {
            h.measured = None;
        }
        a.paint()
    });
    thread::spawn(move || {
        let result = if speed {
            let host = "speed.cloudflare.com";
            let start = Instant::now();
            let down = updater::fetch(host, "/__down?bytes=4000000", 4000000)
                .ok()
                .filter(|buf| buf.len() == 4000000)
                .and_then(|b| crate::diagnostics::rate(b.len(), start.elapsed().as_secs_f64()));
            let body = vec![0x55; 1000000];
            let start = Instant::now();
            let up = updater::transfer(host, "/__up", 65536, &body)
                .ok()
                .and_then(|_| crate::diagnostics::rate(body.len(), start.elapsed().as_secs_f64()));
            match (down, up) {
                (Some(d), Some(u)) => (
                    format!("Cloudflare     ↓ {d:.2} Mbps      ↑ {u:.2} Mbps"),
                    Some([d, u]),
                ),
                _ => (
                    "Transfer test incomplete · Check connection or endpoint".to_string(),
                    None,
                ),
            }
        } else {
            (crate::diagnostics::dns(), None)
        };
        let _ = tx.send(result);
    });
}
pub(super) unsafe fn poll_bench() {
    let r = TEST.with(|t| {
        let mut job = t.borrow_mut();
        let r = match job.as_ref()?.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return None,
            _ => ("Test stopped".to_string(), None),
        };
        *job = None;
        Some(r)
    });
    if let Some((text, m)) = r {
        record(&text);
        state(|a| {
            let h = &mut a.ui.desk.hub;
            h.notice = text;
            if m.is_some() {
                h.measured = m;
            }
            a.paint()
        });
    }
}
fn extensions(h: &mut Center) {
    let Some(dir) = folder() else { return };
    let read = |path: std::path::PathBuf| -> Option<serde_json::Value> {
        if path.symlink_metadata().ok()?.file_type().is_file()
            && path.metadata().ok()?.len() <= 65536
        {
            serde_json::from_slice(&std::fs::read(path).ok()?).ok()
        } else {
            None
        }
    };
    h.tiles.clear();
    h.holidays = holidays_1405();
    if let Some(serde_json::Value::Object(days)) = read(dir.join("holidays.json")) {
        for (date, name) in days {
            if let (Some(k), Some(label)) = (parse(&date, true), name.as_str()) {
                h.holidays.insert(
                    k,
                    label.chars().filter(|c| !c.is_control()).take(30).collect(),
                );
            }
        }
    }
    let root = dir.join("Plugins");
    let _ = std::fs::create_dir_all(&root);
    if let Ok(files) = root.read_dir() {
        let mut paths = files
            .flatten()
            .map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|s| s == "json"))
            .take(128)
            .collect::<Vec<_>>();
        paths.sort();
        for file in paths {
            if let Some(t) = read(file).and_then(|v| Tile::parse(&v)) {
                h.tiles.push(t);
            } else {
                record("Invalid local tile");
            }
            if h.tiles.len() >= 6 {
                break;
            }
        }
    }
}

type Flows = (Instant, Vec<crate::traffic::Sample>, usize);
thread_local! {static FLOW:RefCell<Option<mpsc::Receiver<Flows>>>=const{RefCell::new(None)};}
fn poll_apps(apps: &mut crate::traffic::Apps) {
    if !apps.enabled {
        return;
    }
    FLOW.with(|s| {
        let mut slot = s.borrow_mut();
        if let Some(rx) = slot.as_ref() {
            match rx.try_recv() {
                Ok((stamp, data, n)) => {
                    let elapsed = apps
                        .time
                        .replace(stamp)
                        .map_or(0., |t| stamp.saturating_duration_since(t).as_secs_f64());
                    apps.denied = n;
                    apps.add(data, elapsed);
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => apps.reset(),
            }
        }
        let (tx, rx) = mpsc::channel();
        *slot = Some(rx);
        thread::spawn(move || {
            let (v, n) = unsafe { system::traffic() };
            let _ = tx.send((Instant::now(), v, n));
        });
    });
}
fn load_ranges(h: &mut Center) {
    h.apps.ranges = crate::traffic::Ranges::read(include_str!("../ir.txt")).unwrap_or_default();
    if let Some(path) = folder().map(|p| p.join("domestic.txt")).filter(|p| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.len() <= 2_000_000)
    }) {
        if let Some(r) = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| crate::traffic::Ranges::read(&t))
        {
            h.apps.ranges = r
        } else {
            h.apps.ranges = Default::default();
            record("Invalid domestic.txt");
        }
    }
}

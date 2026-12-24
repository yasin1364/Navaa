use super::*;
use std::{net::Ipv4Addr, sync::mpsc, thread, time::Duration};
fn fa() -> bool {
    state(|a| a.preview.unwrap_or(a.opt).lang == 7).unwrap_or(false)
}
pub(super) fn local<'a>(en: &'a str, per: &'a str) -> &'a str {
    if fa() {
        per
    } else {
        en
    }
}
pub(super) unsafe fn pause() {
    state(|a| {
        if !a.meter.paused {
            a.sample();
            flush(&a.meter)
        }
        a.meter.paused = !a.meter.paused;
        a.meter.reset_source();
        if a.meter.paused {
            a.ui.desk.hub.wlan.last = None;
            a.ui.desk.hub.phone.clear();
            hub::stop_api();
            hub::reset_pending();
            events::stop();
            a.ui.desk.hub.apps.reset();
            a.sensors.stop();
            a.log.flush();
            a.meter.badges.clear();
        } else {
            if a.ui.desk.hub.apps.enabled {
                let b = &mut a.ui.desk.hub.apps;
                b.status = events::start();
                b.etw = b.status == 0;
            }
            a.sensors.refresh(&a.opt);
            a.last = Instant::now();
            a.cpu_prev = None;
            a.sample()
        }
        a.paint();
        a.notify(false);
    });
}
pub(super) unsafe fn advanced(_: HWND) {
    settings::tab(3)
}
pub(super) unsafe fn inspect(_: HWND, connections: bool) {
    page(if connections { 8 } else { 7 });
    state(|a| {
        let m = &a.meter;
        let sensor = &a.sensors;
        let mut text = String::new();
        use std::fmt::Write;
        if connections {
            let mut hosts = vec![];
            let table = system::tcp_rows(&mut hosts);
            for (name, pid, count) in table {
                let _ = write!(text, "{name}   ·   PID {pid}   ·   {count}\r\n");
                for (_, host) in hosts.iter().filter(|x| x.0 == pid) {
                    let _ = write!(text, "     {host}\r\n");
                }
            }
        } else {
            let year = m
                .recent
                .iter()
                .filter(|p| {
                    crate::calendar::view(p.0, m.solar) / 10000
                        == crate::calendar::view(m.day, m.solar) / 10000
                })
                .fold(m.total(), |n, p| {
                    n.saturating_add(p.1[0]).saturating_add(p.1[1])
                });
            let _ = write!(
                text,
                "{}    {}    •    {}    {}    •    {}    {}\r\n",
                tr(a.opt.lang, "today"),
                volume(m.total()),
                tr(a.opt.lang, "month"),
                volume(m.monthly_total()),
                crate::calendar::view(m.day, m.solar) / 10000,
                volume(year)
            );
            let _ = write!(
                text,
                "{}   •   {}\r\n\r\n",
                crate::calendar::fmt(m.start(), m.solar),
                m.badges
            );
            for (i, dir) in ["↓", "↑"].iter().enumerate() {
                let mut samples = m.history.iter().map(|p| p[i]).collect::<Vec<_>>();
                samples.sort_by(f64::total_cmp);
                if !samples.is_empty() {
                    let last = samples.len() - 1;
                    let _ = write!(
                        text,
                        "{dir}    min {}    avg {}    P95 {}    max {}\r\n",
                        speed(samples[0], a.opt.units),
                        speed(
                            samples.iter().sum::<f64>() / samples.len() as f64,
                            a.opt.units
                        ),
                        speed(samples[(samples.len() * 95).div_ceil(100) - 1], a.opt.units),
                        speed(samples[last], a.opt.units)
                    );
                }
            }
            let _ = write!(
                text,
                "\r\nCPU {}    RAM {}    GPU {}    VRAM {} MiB\r\n",
                pct(a.cpu_pct),
                pct(a.ram_pct),
                pct(m.gpu[0]),
                m.gpu[1]
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| "—".into())
            );
            let _ = write!(text, "\r\n{}\r\n", tr(a.opt.lang, "adapter"));
            for link in &m.links {
                let _ = write!(
                    text,
                    "{}  {}\r\n",
                    if m.active.contains(&link.id) {
                        "●"
                    } else {
                        "○"
                    },
                    link.name
                );
            }
            if a.opt.extra.thermal {
                text += &format!(
                    "\r\nLibreHardwareMonitor\r\n{}\r\n",
                    sensor
                        .history
                        .back()
                        .map(|s| s.thermal.as_str())
                        .unwrap_or("—")
                );
            }
            if a.opt.extra.ping {
                let _ = write!(
                    text,
                    "\r\nICMP   •   {}   •   {}\r\n",
                    sensor.outages,
                    if sensor.down_since.is_some() {
                        "…"
                    } else {
                        ""
                    }
                );
                for event in &sensor.events {
                    let _ = write!(text, "{event}\r\n");
                }
            }
        }
        a.log.flush();
        if !connections {
            text += &a.log.recent(m.solar);
        }

        a.ui.desk.lines = text
            .lines()
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
    });
    open_dashboard()
}
fn pct(n: Option<u32>) -> String {
    n.map(|v| format!("{v}%")).unwrap_or_else(|| "—".into())
}

pub(super) unsafe fn clear(h: HWND) {
    let prompt=local("Permanently clear minute, hourly and daily usage including today? Save JSON first if needed. The current session counter will continue.","تاریخچهٔ دقیقه‌ای، ساعتی و روزانه شامل امروز پاک شود؟ اگر نیاز دارید ابتدا JSON ذخیره کنید. شمارندهٔ نشست جاری ادامه خواهد یافت.");
    if MessageBoxW(
        h,
        w(prompt).as_ptr(),
        w("Navaa").as_ptr(),
        MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
    ) == IDYES
    {
        if state(|a| {
            if a.log.clear().is_err() {
                return false;
            }
            let m = &mut a.meter;
            m.today = [0, 0];
            m.hours = [[0, 0]; 24];
            m.recent.clear();
            m.month_alert = 0;
            m.alert_mb = 0;
            m.reset_source();
            flush(m);
            a.paint();
            true
        }) == Some(true)
        {
            state(|a| {
                a.ui.desk.hub.hours.clear();
                a.ui.desk.hub.days.clear();
                a.ui.desk.hub.domestic.clear();
                events::take();
                a.ui.desk.days.clear();
                a.ui.desk.samples.clear();
                a.ui.desk.history.clear();
                a.ui.desk.history_key = 0;
            });
            inspect(h, false);
        } else {
            warning(msg("saveerr"))
        }
    }
}

thread_local! {static PINGS:RefCell<Option<mpsc::Receiver<String>>>=const{RefCell::new(None)};}
pub(super) unsafe fn ping() {
    if PINGS.with(|s| s.borrow().is_some()) {
        return;
    }
    let Some(cfg) = state(|a| a.opt.extra) else {
        return;
    };
    let Some(ip) = sensors::destination(cfg) else {
        warning(local("No IPv4 gateway.", "روتر IPv4 در دسترس نیست."));
        return;
    };
    let (tx, rx) = mpsc::channel();

    PINGS.with(|s| *s.borrow_mut() = Some(rx));
    state(|a| a.ui.desk.running = true);
    let router = sensors::destination(Extra {
        public: false,
        ..cfg
    })
    .filter(|r| *r != ip);
    thread::spawn(move || {
        let check = |ip: Ipv4Addr| {
            let mut times = Vec::new();
            for _ in 0..20 {
                if let Some(ms) = sensors::probe(ip) {
                    times.push(ms)
                }
                thread::sleep(Duration::from_millis(100));
            }
            let mut line = format!(
                "ICMP  {ip}   •   {}/20   •   {}% loss",
                times.len(),
                (20 - times.len()) * 5
            );
            if !times.is_empty() {
                let mean = times.iter().sum::<u32>() as f64 / times.len() as f64;
                let jitter = times.windows(2).map(|s| s[0].abs_diff(s[1])).sum::<u32>() as f64
                    / (times.len() - 1).max(1) as f64;
                line += &format!("   •   {mean:.1} ms   •   jitter {jitter:.1} ms");
            }
            line
        };
        let other = router.map(|gw| thread::spawn(move || check(gw)));
        let mut line = check(ip);
        if let Some(Ok(local)) = other.map(|t| t.join()) {
            line = format!("{local}\r\n{line}");
        }
        let _ = tx.send(line);
    });
}

pub(super) unsafe fn poll() {
    let line = PINGS.with(|s| {
        let mut job = s.borrow_mut();
        let result = job.as_ref()?.try_recv().ok()?;
        *job = None;
        Some(result)
    });
    if let Some(line) = line {
        state(|a| {
            let d = &mut a.ui.desk;
            d.running = false;
            if a.page == 7 {
                d.offset = 0;
                for v in line.lines().rev() {
                    d.lines.insert(0, v.into());
                }
                InvalidateRect(a.dash, null(), 0);
            }
        });
    }
}
pub(super) unsafe fn json(h: HWND) {
    if let Some(Ok(json)) = state(|a| a.log.export(&a.meter)) {
        settings::save_as(h, "json", &json)
    } else {
        warning(msg("saveerr"))
    }
}

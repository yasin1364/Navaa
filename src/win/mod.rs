mod dates;
mod draw;
mod events;
mod hub;
mod menu;
mod sensors;
mod settings;
mod system;
mod tools;
mod updater;
use self::system::*;
use crate::core::*;
use crate::i18n::*;
use crate::ui;
use std::{
    cell::RefCell,
    mem::{size_of, zeroed},
    ptr::{null, null_mut},
    time::Instant,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{LibraryLoader::GetModuleHandleW, Threading::*},
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const CLASS: &str = "Navaa.Speed.Overlay.1";
const TRAY: u32 = WM_APP + 7;
const OPEN: u32 = WM_APP + 8;
const MENU: u32 = WM_APP + 9;
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn utf16(s: &[u16]) -> String {
    String::from_utf16_lossy(&s[..s.iter().position(|&n| n == 0).unwrap_or(s.len())])
}
fn msg(k: &str) -> &'static str {
    tr(state(|a| a.preview.unwrap_or(a.opt).lang).unwrap_or(0), k)
}
unsafe fn warning(s: &str) {
    MessageBoxW(
        null_mut(),
        w(s).as_ptr(),
        w("Navaa").as_ptr(),
        MB_ICONWARNING
            | if state(|a| a.opt.lang >= 6).unwrap_or(false) {
                MB_RTLREADING | MB_RIGHT
            } else {
                0
            },
    );
}
struct App {
    hwnd: HWND,
    dash: HWND,
    page: usize,
    tcp: Vec<(String, u32, u32)>,
    tcp_page: usize,
    icon: HICON,
    task_msg: u32,
    added: bool,
    opt: Options,
    ui: ui::Interaction,
    preview: Option<Options>,
    choices: Vec<(u128, String)>,
    temporarily_hidden: bool,
    hidden: bool,
    copies: Vec<(HWND, Visibility)>,
    hover: HWND,
    over: Option<(HWND, Instant)>,
    last_click: Option<Instant>,
    geometry: Option<draw::Geometry>,
    visibility: Visibility,
    epoch: Instant,
    perf: Option<sensors::Performance>,
    hardware: [Option<u32>; 2],
    sensors: sensors::Monitor,
    log: crate::log::Log,
    drag_y: (i32, i32),
    painted: Instant,
    light: bool,
    drag: Option<(i32, i32, bool)>,
    meter: Meter,
    last: Instant,
    saved: Instant,
    cpu_prev: Option<[u64; 3]>,
    cpu_pct: Option<u32>,
    ram_pct: Option<u32>,
}
// A popup menu has its own message loop. Never retain a mutable borrow across it.
thread_local! {static APP:RefCell<Option<App>>=const {RefCell::new(None)};}
fn state<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}
impl App {
    unsafe fn dashboard_style(&self) {
        SetWindowTextW(
            self.dash,
            w(&format!("Navaa  •  {}", tr(self.opt.lang, "dashboard"))).as_ptr(),
        );
        SetWindowPos(
            self.dash,
            if self.opt.pin {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            },
            0,
            0,
            0,
            0,
            SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE,
        );
    }
    unsafe fn changed(&mut self, old: Options) {
        self.dashboard_style();
        self.meter.first = self.opt.extra.first;
        self.meter.solar = self.opt.extra.solar;
        if self.opt.extra.billing != old.extra.billing || old.extra.solar != self.opt.extra.solar {
            self.meter.reset_day = self.opt.extra.billing;
            self.meter.month_alert = 0;
            flush(&self.meter);
        }
        if old.extra.screen != self.opt.extra.screen || old.extra.free != self.opt.extra.free {
            self.geometry = None;
        }
        if old.extra != self.opt.extra && !self.meter.paused {
            self.sensors.refresh(&self.opt);
        }
        if self.opt.adapter != old.adapter {
            self.ui.desk.samples.clear();
            self.meter.reset_source();
            self.sample();
        }
        if self.opt.interval != old.interval {
            self.ui.desk.samples.clear();
            self.meter.clear_history();
            SetTimer(
                self.hwnd,
                1,
                self.ui
                    .desk
                    .hub
                    .cfg
                    .tick(self.opt.interval, self.ui.desk.hub.idle),
                None,
            );
        }
        self.paint();
        self.notify(false);
    }
    unsafe fn sample(&mut self) {
        if self.meter.paused {
            hub::stop_api();
            self.perf = None;
            return;
        }
        self.sensors.poll(&self.opt, &mut self.meter);
        let list = links();
        let now = Instant::now();
        let old_day = self.meter.day;
        let (date, hour, minute) = clock();
        self.meter.hour = hour;
        let before = self.meter.session;
        self.meter.update(
            list,
            self.opt.adapter,
            now.duration_since(self.last).as_secs_f64(),
            date,
        );
        self.last = now;
        if self.preview.is_none()
            && matches!(self.page, 0 | 3 | 4)
            && IsWindowVisible(self.dash) != 0
            && IsIconic(self.dash) == 0
        {
            self.tcp = connections();
            self.tcp_page = self.tcp_page.min(self.tcp.len().saturating_sub(1) / 6);
        }
        let times = cpu();
        self.cpu_pct = self
            .cpu_prev
            .zip(times)
            .and_then(|(old, new)| cpu_usage(old, new));
        self.cpu_prev = times;
        self.ram_pct = ram();
        let visible = IsWindowVisible(self.dash) != 0
            && IsIconic(self.dash) == 0
            && self.preview.is_none()
            && matches!(self.page, 0 | 5);
        let d = &mut self.ui.desk;
        if visible {
            let details = self.page == 5;
            if self.perf.as_ref().is_none_or(|p| p.detailed != details) {
                self.perf = Some(sensors::Performance::start(details));
            }
            if let Some(perf) = &self.perf {
                while let Ok((gpu, rows)) = perf.rx.try_recv() {
                    self.hardware = gpu;
                    d.processes = rows;
                    if details {
                        d.offset = d.offset.min(d.processes.len().saturating_sub(1) / 5);
                    }
                }
            }
            for (i, n) in self.hardware.iter().enumerate() {
                self.meter.gpu[i] = self.meter.gpu[i].or(*n);
            }
        } else {
            self.perf = None;
            self.hardware = [None; 2];
        }
        d.ping = self.sensors.history.back().and_then(|r| r.ping);
        d.thermal = self
            .sensors
            .history
            .back()
            .and_then(|r| r.thermal.lines().next())
            .unwrap_or_default()
            .into();
        let val = |n: Option<u32>| n.map(f64::from).unwrap_or(f64::NAN);
        d.samples.push_back([
            self.meter.rates[0],
            self.meter.rates[1],
            val(self.cpu_pct),
            val(self.meter.gpu[0]),
            val(self.ram_pct),
            val(self.meter.gpu[1]),
        ]);
        if d.samples.len() > 1200 {
            d.samples.pop_front();
        }
        if self.page == 6 {
            d.days.insert(self.meter.day, self.meter.today);
        }

        let key = date as i64 * 10000 + hour as i64 * 100 + minute as i64;
        self.log.record(
            key,
            before,
            &self.meter,
            [
                self.cpu_pct,
                self.ram_pct,
                self.sensors.history.back().and_then(|r| r.ping),
            ],
        );
        if d.span == 3 && d.history_key != key && IsWindowVisible(self.dash) != 0 {
            d.history = self.log.last_day(key);
            d.history_key = key;
        }
        if self.ui.desk.hub.last_hour_key != key {
            self.ui.desk.hub.last_hour_key = key;
            hub::monthly(self);
            if self.ui.desk.hub.cfg.on(crate::center::BALANCE) || self.page == 10 {
                hub::refresh(self)
            }
        }
        if self.page == 10 {
            self.ui
                .desk
                .hub
                .days
                .insert(self.meter.day, self.meter.today);
        }
        hub::monitor(self);
        if self.meter.day != old_day || self.saved.elapsed().as_secs() >= 60 {
            flush(&self.meter);
            self.saved = now;
        }
    }
    unsafe fn paint(&mut self) {
        self.paint_overlay();
        if IsWindowVisible(self.dash) != 0 {
            InvalidateRect(self.dash, null(), 0);
        }
    }
    unsafe fn paint_overlay(&mut self) {
        self.meter.style = self.ui.desk.hub.cfg.style;
        let o = self.preview.unwrap_or(self.opt);
        let mut g = draw::geometry(&o);
        let hide = self
            .visibility
            .update(g.full, self.epoch.elapsed().as_millis() as u64);
        if g.valid {
            self.geometry = Some(g)
        } else if let Some(last) = self.geometry.filter(|v| {
            v.left == g.left
                && v.right == g.right
                && v.y >= GetSystemMetrics(SM_YVIRTUALSCREEN)
                && v.y + v.height
                    <= GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN)
        }) {
            g = last;
        }
        self.painted = Instant::now();
        if (self.hidden
            || self.temporarily_hidden
            || hide
            || (self.ui.desk.hub.cfg.on(crate::center::IDLE) && self.ui.desk.hub.idle >= 15))
            && self.preview.is_none()
        {
            if IsWindowVisible(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            draw::overlay(self.hwnd, self, &g, &o);
            if IsIconic(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            }
            let flags = if IsWindowVisible(self.hwnd) == 0 {
                SWP_SHOWWINDOW
            } else {
                0
            };
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | flags | SWP_NOOWNERZORDER,
            );
        }
        self.paint_secondary(o);
        self.paint_hover(o);
    }
    unsafe fn paint_secondary(&mut self, o: Options) {
        let screens = if o.extra.mirror {
            draw::screens().len()
        } else {
            0
        };
        let count = screens.saturating_sub(1);
        while self.copies.len() > count {
            if let Some((hwnd, _)) = self.copies.pop() {
                DestroyWindow(hwnd);
            }
        }
        let original = if (o.extra.screen as usize) < screens {
            o.extra.screen as usize
        } else {
            0
        };
        for (slot, screen) in (0..screens).filter(|i| *i != original).enumerate() {
            if slot == self.copies.len() {
                let copy = CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOPMOST,
                    w("Navaa.Mirror").as_ptr(),
                    w("Navaa").as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    1,
                    1,
                    null_mut(),
                    null_mut(),
                    GetModuleHandleW(null()),
                    null(),
                );
                if copy.is_null() {
                    return;
                }
                self.copies.push((copy, Visibility::default()));
            }
            let mut other = o;
            other.extra.screen = screen as u32;
            let g = draw::geometry(&other);
            let (hwnd, v) = &mut self.copies[slot];
            let hide = v.update(g.full, self.epoch.elapsed().as_millis() as u64);
            let hwnd = *hwnd;
            if self.preview.is_none()
                && (hide
                    || self.hidden
                    || self.temporarily_hidden
                    || (self.ui.desk.hub.cfg.on(crate::center::IDLE)
                        && self.ui.desk.hub.idle >= 15))
            {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                draw::overlay(hwnd, self, &g, &other);
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOMOVE,
                );
            }
        }
    }
    unsafe fn paint_hover(&mut self, o: Options) {
        let mut p = zeroed();
        GetCursorPos(&mut p);
        let h = WindowFromPoint(p);
        if !o.extra.hover
            || self.drag.is_some()
            || h != self.hwnd && !self.copies.iter().any(|v| v.0 == h)
        {
            self.over = None;
            if !self.hover.is_null() && IsWindowVisible(self.hover) != 0 {
                ShowWindow(self.hover, SW_HIDE);
            }
            return;
        }
        if self.over.is_none_or(|v| v.0 != h) {
            self.over = Some((h, Instant::now()));
            return;
        }
        if self.over.unwrap().1.elapsed().as_millis() < 450 {
            return;
        }
        if self.hover.is_null() {
            self.hover = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                w("STATIC").as_ptr(),
                null(),
                WS_POPUP | WS_BORDER | 1 | 0x80,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
        }
        let mut r = zeroed();
        GetWindowRect(h, &mut r);
        let mut mi: MONITORINFO = zeroed();
        mi.cbSize = size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return;
        }
        let b = mi.rcMonitor;
        let width = 348.min(b.right - b.left);
        let y = if r.top - 88 >= b.top {
            r.top - 88
        } else {
            r.bottom + 4
        };
        let names = self
            .meter
            .links
            .iter()
            .filter(|n| self.meter.active.contains(&n.id))
            .map(|n| n.name.clone())
            .collect::<Vec<_>>()
            .join(" + ");
        let therm = self
            .sensors
            .history
            .back()
            .map(|r| r.thermal.lines().next().unwrap_or(""))
            .unwrap_or("");
        let info = format!(
            "{}\r\n↓ {}    ↑ {}\r\n{} {}     {} {}\r\n{} {}",
            names,
            self.meter.display(0, &o),
            self.meter.display(1, &o),
            tr(o.lang, "today"),
            volume(self.meter.total()),
            tr(o.lang, "month"),
            volume(self.meter.monthly_total()),
            self.meter.badges,
            therm
        );
        SetWindowTextW(self.hover, w(&info).as_ptr());
        SetWindowPos(
            self.hover,
            HWND_TOPMOST,
            (r.right - width).clamp(b.left, b.right - width),
            y,
            width,
            84,
            SWP_SHOWWINDOW | SWP_NOACTIVATE,
        );
    }
    unsafe fn notify(&mut self, remove: bool) {
        let mut n: NOTIFYICONDATAW = zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = self.hwnd;
        n.uID = 1;
        if remove {
            Shell_NotifyIconW(NIM_DELETE, &n);
            return;
        }
        n.uFlags = if self.added {
            NIF_TIP
        } else {
            NIF_MESSAGE | NIF_ICON | NIF_TIP
        };
        n.hIcon = self.icon;
        n.uCallbackMessage = TRAY;
        let t = |k| tr(self.opt.lang, k);
        let [first, second] = self
            .opt
            .order()
            .map(|i| format!("{} {}", ["↓", "↑"][i], self.meter.display(i, &self.opt)));
        let text = format!(
            "Navaa   {first}   {second}\n{}    {}\n{}",
            t("today"),
            volume(self.meter.total()),
            t("click")
        );
        for (dst, value) in n.szTip[..127].iter_mut().zip(text.encode_utf16()) {
            *dst = value;
        }
        let daily = self.meter.should_alert(self.opt.limit);
        let stage = if self.opt.monthly > 0 {
            self.meter.monthly_warning(self.opt.monthly)
        } else {
            0
        };
        let extra = self.ui.desk.hub.alert.take();
        let alert = self.added && (daily || stage != 0 || extra.is_some());
        if alert {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_INFO;
            for (to, v) in n.szInfoTitle[..63]
                .iter_mut()
                .zip(format!("Navaa • {}", t("limit")).encode_utf16())
            {
                *to = v;
            }
            let note = if !daily && stage == 0 {
                extra.unwrap_or_default()
            } else if daily {
                format!("{}   {}", t("today"), volume(self.meter.total()))
            } else {
                format!(
                    "{}   {}   ({}%)",
                    t("month"),
                    volume(self.meter.monthly_total()),
                    stage
                )
            };
            for (to, v) in n.szInfo[..255].iter_mut().zip(note.encode_utf16()) {
                *to = v;
            }
        }
        self.added = Shell_NotifyIconW(if self.added { NIM_MODIFY } else { NIM_ADD }, &n) != 0;
        if alert && self.added {
            if daily {
                self.meter.alert_mb = self.opt.limit;
            } else if stage != 0 {
                self.meter.month_alert = self.opt.monthly * 1000 + stage;
            }
            flush(&self.meter);
        }
    }
}
unsafe fn page(n: usize) {
    state(|a| {
        a.ui.desk.picker = 0;
        a.page = n.min(11);
        a.ui.desk.offset = 0;
        a.ui.desk.error = false;
        a.ui.focus = 0;
        a.tcp_page = 0;
        if matches!(a.page, 0 | 3 | 4) {
            a.tcp = connections();
        } else {
            a.tcp.clear();
        }
        InvalidateRect(a.dash, null(), 0);
    });
}
unsafe fn open_dashboard() {
    if let Some(h) = state(|a| {
        a.dashboard_style();
        a.dash
    }) {
        ShowWindow(h, SW_RESTORE);
        SetForegroundWindow(h);
        InvalidateRect(h, null(), 0);
    }
}
unsafe fn dashboard_action(h: HWND, id: u16) {
    use ui::*;
    if state(|a| a.ui.desk.picker != 0) == Some(true) {
        let k = state(|a| {
            let d = &mut a.ui.desk;
            let k = std::mem::take(&mut d.picker);
            a.ui.focus = 0;
            if (600..609).contains(&id) {
                let n = (id - 600) as u32;
                if k == 262 {
                    d.first = n;
                } else if k == 263 {
                    d.period = n;
                } else if let Some(o) = a.preview.as_mut() {
                    let x = &mut o.extra;
                    match k {
                        301 => x.graph = n,
                        302 => x.arrows = n,
                        307 => x.middle = n,
                        308 => x.gap = n as i32 - 4,
                        328 => x.dbl = n,
                        _ => (),
                    }
                }
            }
            a.paint();
            k
        });
        if matches!(k, Some(262 | 263)) {
            dates::action(267);
        }
        return;
    }
    if !settings::finish(matches!(id, CANCEL | CLOSE)) {
        return;
    }
    if id == 500 {
        state(|a| {
            a.ui.popup = 0;
            a.ui.desk.hub.query.clear();
            a.ui.desk.hub.finding = true;
            a.paint()
        });
        return;
    }
    if state(|a| a.ui.desk.hub.finding) == Some(true) {
        if id == 501 {
            return;
        }
        state(|a| {
            a.ui.desk.hub.finding = false;
            a.ui.focus = 0;
        });
        if (510..=516).contains(&id) {
            settings::tab((id - 510).min(3) as usize);
            if id >= 513 {
                state(|a| {
                    a.ui.desk.section = (id - 513) as usize;
                    a.paint()
                });
            }
        }
        InvalidateRect(h, null(), 0);
        return;
    }
    if (200..=210).contains(&id) && state(|a| a.preview.is_some()) == Some(true) {
        let dirty = state(|a| {
            a.preview.is_some_and(|p| p.encode() != a.opt.encode()) || a.ui.startup != starts()
        })
        .unwrap_or(false);
        if dirty {
            match MessageBoxW(
                h,
                w(tools::local(
                    "Save changes before leaving settings?",
                    "پیش از خروج از تنظیمات، تغییرات ذخیره شوند؟",
                ))
                .as_ptr(),
                w("Navaa").as_ptr(),
                MB_YESNOCANCEL | MB_ICONQUESTION,
            ) {
                IDYES => {
                    settings::save();
                    if state(|a| a.preview.is_some()) == Some(true) {
                        return;
                    }
                }
                IDNO => settings::cancel(),
                _ => return,
            }
        } else {
            settings::cancel()
        }
    }
    match id {
        210
        | 410..=419
        | 560..=569
        | 550..=559
        | 530..=540
        | 420..=429
        | 430..=433
        | 440..=442
        | 450..=461
        | 470..=483
        | 486..=497
        | 700..=730
        | 800..=819 => hub::action(h, id),
        499 => {
            state(|a| {
                a.ui.desk.hub.collapsed = !a.ui.desk.hub.collapsed;
                a.paint();
            });
        }
        206 => dates::show(h),
        207 | 208 => tools::inspect(h, id == 208),
        200..=209 => page((id - NAV) as usize),
        220..=223 => settings::tab((id - PREF) as usize),
        CHECK => updater::start(true),
        262 | 263 | 301 | 302 | 307 | 308 | 328 => {
            state(|a| {
                a.ui.desk.picker = id;
                a.ui.focus = 600;
            });
        }
        230..=233 | AUTO | 264 | 265 | 300..=315 | 317 | 319..=328 => settings::special(id),
        240..=243 => {
            state(|a| {
                let d = &mut a.ui.desk;
                d.span = (id - SPAN) as usize;
                if d.span == 3 {
                    let (day, h, m) = clock();
                    let key = day as i64 * 10000 + h as i64 * 100 + m as i64;
                    d.history = a.log.last_day(key);
                    d.history_key = key;
                }
            });
        }
        260..=261 | 266 | 267 => dates::action(id),
        268 => dates::export(h),
        PAUSE => tools::pause(),
        REFRESH => tools::inspect(h, state(|a| a.page == 8) == Some(true)),
        RUN => tools::ping(),
        JSON => tools::json(h),
        CLEAR => tools::clear(h),
        PREV | NEXT
            if state(|a| a.preview.is_none() && matches!(a.page, 5..=8 | 11)) == Some(true) =>
        {
            state(|a| {
                let d = &mut a.ui.desk;
                let pages = match a.page {
                    5 => d.processes.len().div_ceil(5),
                    6 => d
                        .bounds()
                        .map(|(l, r)| d.days.range(l..=r).count().div_ceil(6))
                        .unwrap_or(0),
                    _ => d.lines.len().div_ceil(14),
                };
                d.offset = if id == PREV {
                    d.offset.saturating_sub(1)
                } else {
                    (d.offset + 1).min(pages.saturating_sub(1))
                };
            });
        }

        0 | DRAG => return,
        MIN => {
            ShowWindow(h, SW_MINIMIZE);
        }
        CLOSE => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        _ if state(|a| a.preview.is_some()) == Some(true) => settings::action(h, id),
        ADVANCED => tools::advanced(h),
        TOOLS => menu::show(h),
        SETTINGS => settings::show(),
        DATES => dates::show(h),
        CSV => settings::export(h),
        TAB..=13 => page((id - TAB) as usize),
        PIN => {
            if state(|a| {
                let mut o = a.opt;
                o.pin = !o.pin;
                if !o.save() {
                    return false;
                }
                a.opt = o;
                a.dashboard_style();
                true
            }) == Some(false)
            {
                warning(msg("saveerr"));
            }
        }
        _ => {
            state(|a| match id {
                START => {
                    a.sample();
                    a.meter.timer.toggle(a.meter.session);
                }
                RESET => a.meter.timer = Stopwatch::default(),
                PREV => a.tcp_page = a.tcp_page.saturating_sub(1),
                NEXT if (a.tcp_page + 1) * 6 < a.tcp.len() => a.tcp_page += 1,
                _ => {}
            });
        }
    }
    InvalidateRect(h, null(), 0);
}
unsafe fn dashboard_size(dpi: u32, area: RECT) -> (i32, i32) {
    let scale = (dpi as f32 / 96.)
        .min((area.right - area.left - 16) as f32 / ui::W as f32)
        .min((area.bottom - area.top - 16) as f32 / ui::H as f32)
        .max(0.5);
    (
        (ui::W as f32 * scale).round() as i32,
        (ui::H as f32 * scale).round() as i32,
    )
}
unsafe fn corners(h: HWND, width: i32, height: i32) {
    let d = 26 * width / ui::W;
    let r = CreateRoundRectRgn(0, 0, width + 1, height + 1, d, d);
    if !r.is_null() && SetWindowRgn(h, r, 1) == 0 {
        DeleteObject(r);
    }
}
unsafe extern "system" fn dash_proc(h: HWND, message: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    use ui::*;
    let position = || {
        let mut r: RECT = zeroed();
        GetClientRect(h, &mut r);
        let fold = state(|a| a.ui.desk.hub.collapsed).unwrap_or(false);
        let (x, y, w, h) = viewport(r.right, r.bottom, fold);
        (
            (lp as i16 as f32 - x as f32) * virtual_width(fold) as f32 / w as f32,
            ((lp >> 16) as i16 as f32 - y as f32) * H as f32 / h as f32,
        )
    };
    match message {
        WM_NCHITTEST => {
            let mut r = zeroed();
            GetWindowRect(h, &mut r);
            let x = lp as i16 as i32;
            let y = (lp >> 16) as i16 as i32;
            if x >= r.right - 10 && y >= r.bottom - 10 {
                return HTBOTTOMRIGHT as isize;
            }
            return HTCLIENT as isize;
        }
        WM_TIMER if wp == 17 => {
            let running = state(|a| {
                let h = &mut a.ui.desk.hub;
                if h.motion
                    .is_some_and(|(_, t)| t.elapsed().as_millis() >= 185)
                {
                    h.motion = None;
                }
                h.motion.is_some()
            })
            .unwrap_or(false);
            if !running {
                KillTimer(h, 17);
            }
            InvalidateRect(h, null(), 0);
        }
        WM_GETMINMAXINFO => {
            let info = &mut *(lp as *mut MINMAXINFO);
            info.ptMinTrackSize = POINT { x: 620, y: 440 };
        }
        WM_SIZE => {
            SetWindowRgn(h, null_mut(), 1);
            InvalidateRect(h, null(), 0);
        }
        WM_CLOSE => {
            settings::cancel();
            ShowWindow(h, SW_HIDE);
        }
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut ps = zeroed();
            let dc = BeginPaint(h, &mut ps);
            state(|a| draw::dashboard(a, dc));
            EndPaint(h, &ps);
        }
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: h,
                dwHoverTime: 0,
            };
            TrackMouseEvent(&mut t);
            let pt = position();
            if let Some((id, redraw)) = state(|a| {
                let old = a.ui.cursor;
                let id = a.ui.at(pt);
                a.ui.cursor = pt;
                let chart = Hit {
                    id: 0,
                    b: [277., 260., 540., 114.],
                };
                let moving = a.page == 10 && a.ui.desk.hub.tab == 1 && old != pt
                    || a.preview.is_none()
                        && a.page == 9
                        && (chart.contains(old) || chart.contains(pt))
                        && old != pt;
                (id, moving || id != a.ui.at(old))
            }) {
                if !matches!(id, 0 | DRAG | BLOCK) {
                    SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                }
                if redraw {
                    InvalidateRect(h, null(), 0);
                }
            }
        }
        0x02a3 => {
            state(|a| a.ui.cursor = (-1., -1.));
            InvalidateRect(h, null(), 0);
        }
        WM_LBUTTONDOWN => {
            let pt = position();
            let id = state(|a| {
                let id = a.ui.at(pt);
                a.ui.focus = 0;
                a.ui.pressed = id;
                id
            })
            .unwrap_or(0);
            if id == DRAG {
                SendMessageW(
                    h,
                    WM_NCLBUTTONDOWN,
                    HTCAPTION as usize,
                    GetMessagePos() as isize,
                );
            } else {
                SetCapture(h);
                InvalidateRect(h, null(), 0);
            }
        }
        WM_LBUTTONUP => {
            let pt = position();
            let id = state(|a| {
                let id = std::mem::take(&mut a.ui.pressed);
                if matches!((id, a.ui.at(pt)), (550, 551) | (551, 550)) {
                    558
                } else if a.ui.at(pt) == id {
                    id
                } else {
                    0
                }
            })
            .unwrap_or(0);
            ReleaseCapture();
            dashboard_action(h, id);
            InvalidateRect(h, null(), 0);
        }
        WM_CAPTURECHANGED => {
            state(|a| a.ui.pressed = 0);
            InvalidateRect(h, null(), 0);
        }
        WM_MOUSEWHEEL => {
            if state(|a| a.ui.desk.picker != 0) == Some(true) {
                return 0;
            }
            if state(|a| a.ui.popup != 0 || matches!(a.page, 3 | 5..=8 | 11) && a.preview.is_none())
                == Some(true)
            {
                dashboard_action(h, if (wp >> 16) as i16 > 0 { PREV } else { NEXT });
            }
        }
        WM_CHAR if state(|a| a.ui.desk.hub.finding) == Some(true) => {
            if let Some(c) = char::from_u32(wp as u32) {
                state(|a| {
                    let q = &mut a.ui.desk.hub.query;
                    if c == '\x08' {
                        q.pop();
                    } else if !c.is_control() && q.len() < 96 {
                        q.push(c)
                    }
                });
                InvalidateRect(h, null(), 0);
            }
        }
        WM_KEYDOWN if state(|a| a.ui.desk.hub.finding) == Some(true) => {
            if wp == VK_ESCAPE as usize {
                dashboard_action(h, BLOCK)
            }
            if wp == VK_RETURN as usize {
                if let Some(Some(k)) =
                    state(|a| crate::center::search(&a.ui.desk.hub.query).first().copied())
                {
                    dashboard_action(h, 510 + k as u16)
                }
            }
        }
        WM_CHAR => {
            if let Some(c) = char::from_u32(wp as u32) {
                settings::type_char(c)
            }
        }
        WM_KEYDOWN if state(|a| a.ui.desk.editing != 0) == Some(true) => match wp as u16 {
            VK_ESCAPE | VK_RETURN | VK_TAB => {
                if settings::finish(wp as u16 == VK_ESCAPE)
                    && state(|a| a.page == 6 && a.preview.is_none()) == Some(true)
                {
                    dates::action(267);
                }
                InvalidateRect(h, null(), 0);
            }
            _ => (),
        },
        WM_KEYDOWN if wp == VK_F11 as usize => {
            hub::fullscreen(h);
        }
        WM_KEYDOWN if GetKeyState(VK_CONTROL as i32) < 0 => match wp {
            70 => dashboard_action(h, 500),
            49 => dashboard_action(h, 200),
            50 => dashboard_action(h, 204),
            51 => dashboard_action(h, 205),
            52 => dashboard_action(h, 210),
            80 => dashboard_action(h, PAUSE),
            66 => {
                state(|a| {
                    let c = &mut a.ui.desk.hub;
                    c.collapsed = !c.collapsed;
                    a.paint()
                });
            }
            _ => (),
        },
        WM_KEYDOWN | WM_SYSKEYDOWN if message == WM_KEYDOWN || wp == VK_F10 as usize => {
            let Some((editing, popup, focus)) =
                state(|a| (a.preview.is_some(), a.ui.popup, a.ui.focus))
            else {
                return 0;
            };
            match wp as u16 {
                VK_ESCAPE if state(|a| a.ui.desk.picker != 0) == Some(true) => {
                    dashboard_action(h, BLOCK)
                }
                VK_ESCAPE if popup != 0 => dashboard_action(h, BLOCK),
                VK_ESCAPE if editing => settings::cancel(),
                VK_ESCAPE => {
                    ShowWindow(h, SW_HIDE);
                }
                VK_F10 | VK_APPS => settings::show(),
                VK_TAB | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT => {
                    let back = match wp as u16 {
                        VK_TAB => GetKeyState(VK_SHIFT as i32) < 0,
                        VK_LEFT | VK_UP => true,
                        _ => false,
                    };
                    state(|a| a.ui.cycle(back));
                    InvalidateRect(h, null(), 0);
                }
                VK_RETURN | VK_SPACE if focus != 0 => dashboard_action(h, focus),
                VK_RETURN | VK_SPACE if !editing => settings::show(),
                49..=52 if popup == 0 && (!editing || wp != 52) => {
                    dashboard_action(h, TAB + wp as u16 - 49)
                }
                _ => return DefWindowProcW(h, message, wp, lp),
            }
        }
        WM_RBUTTONUP | MENU => settings::show(),
        WM_DPICHANGED | WM_DISPLAYCHANGE => {
            let mut r: RECT = zeroed();
            let dpi = if message == WM_DPICHANGED {
                r = *(lp as *const RECT);
                wp as u16 as u32
            } else {
                GetWindowRect(h, &mut r);
                GetDpiForWindow(h)
            };
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as u32;
            if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi) != 0 {
                let a = mi.rcWork;
                let (width, height) = dashboard_size(dpi, a);
                SetWindowPos(
                    h,
                    null_mut(),
                    r.left.clamp(a.left, (a.right - width).max(a.left)),
                    r.top.clamp(a.top, (a.bottom - height).max(a.top)),
                    width,
                    height,
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
                corners(h, width, height);
            }
        }
        _ => return DefWindowProcW(h, message, wp, lp),
    }
    0
}
unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
        WM_DESTROY if state(|a| a.hwnd != h).unwrap_or(true) => return 0,
        WM_CLOSE if state(|a| a.hwnd != h).unwrap_or(false) => return 0,
        WM_TIMER if wp == 1 => {
            state(|a| {
                a.sample();
                a.paint();
                a.notify(false);
            });
        }
        WM_TIMER if wp == 3 => {
            KillTimer(h, 3);
            state(|a| {
                a.temporarily_hidden = false;
                a.paint();
            });
        }
        WM_TIMER if wp == 2 => {
            state(|a| {
                a.light = light();
            });
        }
        WM_TIMER if wp == 5 => {
            SetTimer(h, 5, 3600000, None);
            updater::start(false);
        }
        WM_TIMER if wp == 4 => {
            tools::poll();
            hub::poll_bench();
            updater::poll();
            state(|a| {
                if a.painted.elapsed().as_millis() >= 450 {
                    a.paint_overlay();
                }
            });
        }
        WM_POWERBROADCAST | WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DISPLAYCHANGE
        | WM_DPICHANGED => {
            state(|a| {
                a.light = light();
                if msg == WM_DISPLAYCHANGE || msg == WM_POWERBROADCAST {
                    a.geometry = None;
                    a.visibility = Visibility::default();
                }
                a.paint();
            });
            if msg == WM_POWERBROADCAST {
                return 1;
            }
        }
        WM_LBUTTONDOWN => {
            if settings::focus_existing() {
                return 0;
            }
            let mut p = zeroed();
            GetCursorPos(&mut p);
            SetCapture(h);
            state(|a| {
                a.drag_y = (p.y, a.opt.extra.y);
                a.drag = Some((p.x, a.opt.offset, false));
            });
        }
        WM_MOUSEMOVE => {
            state(|a| {
                if let Some((start, orig, moved)) = a.drag {
                    let mut p = zeroed();
                    GetCursorPos(&mut p);
                    let dx = p.x - start;
                    let dy = p.y - a.drag_y.0;
                    if !a.opt.lock && (moved || dx.abs() >= 4 || a.opt.extra.free && dy.abs() >= 4)
                    {
                        let g = draw::geometry(&a.opt);
                        if a.opt.extra.free {
                            a.opt.extra.y = (a.drag_y.1 + dy * 96 / g.dpi).clamp(-40000, 0);
                        }
                        a.drag = Some((start, orig, true));
                        a.opt.offset = (orig + dx * 96 / g.dpi).clamp(-40000, 40000);
                        a.paint();
                    }
                }
            });
        }
        WM_CAPTURECHANGED => {
            state(|a| a.drag = None);
        }
        WM_LBUTTONUP => {
            let click = state(|a| {
                let d = a.drag.take();
                if let Some((_, _, true)) = d {
                    a.opt.save();
                }
                matches!(d, Some((_, _, false)))
            });
            ReleaseCapture();
            if click == Some(true) {
                let action = state(|a| {
                    let double = a
                        .last_click
                        .is_some_and(|t| t.elapsed().as_millis() <= GetDoubleClickTime() as u128);
                    a.last_click = if double { None } else { Some(Instant::now()) };
                    if a.opt.extra.dbl == 0 {
                        1
                    } else if double {
                        a.opt.extra.dbl
                    } else {
                        4
                    }
                });
                match action {
                    Some(1) => open_dashboard(),
                    Some(2) => settings::show(),
                    Some(3) => tools::pause(),
                    _ => {}
                }
            }
        }
        // The whole overlay is a hit target, including the space between rows.
        WM_NCHITTEST => return HTCLIENT as isize,
        WM_RBUTTONDOWN => {
            SetCapture(h);
        }
        WM_RBUTTONUP | WM_NCRBUTTONUP | WM_CONTEXTMENU => {
            if GetCapture() == h {
                ReleaseCapture();
            }
            PostMessageW(h, MENU, 0, 0);
        }
        WM_MBUTTONUP => match state(|a| a.opt.extra.middle) {
            Some(0) => menu::show(h),
            Some(1) => open_dashboard(),
            Some(2) => settings::show(),
            Some(3) => tools::pause(),
            _ => {}
        },
        MENU => settings::show(),
        OPEN => open_dashboard(),
        TRAY => match lp as u32 {
            WM_LBUTTONUP => open_dashboard(),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu::show(h),
            _ => {}
        },
        WM_QUERYENDSESSION => {
            state(|a| {
                a.log.flush();
                flush(&a.meter)
            });
            return 1;
        }
        WM_CLOSE | WM_DESTROY => {
            PostQuitMessage(0);
        }
        _ => {
            if msg >= 0xc000 {
                state(|a| {
                    if a.task_msg == msg {
                        a.added = false;
                        a.notify(false);
                        a.paint();
                    }
                });
            }
            return DefWindowProcW(h, msg, wp, lp);
        }
    }
    0
}
pub(super) unsafe fn run() {
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    use windows_sys::Win32::UI::Controls::{
        InitCommonControlsEx, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX,
    };
    InitCommonControlsEx(&INITCOMMONCONTROLSEX {
        dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
        dwICC: ICC_STANDARD_CLASSES,
    });
    let class = w(CLASS);
    let instance = CreateMutexW(null(), 0, w(r"Local\NavaaSpeed_8C944DE5").as_ptr());
    if GetLastError() == ERROR_ALREADY_EXISTS {
        let other = FindWindowW(class.as_ptr(), null());
        if !other.is_null() && !std::env::args_os().any(|arg| arg == "--startup") {
            PostMessageW(other, OPEN, 0, 0);
        }
        return;
    }
    let module = GetModuleHandleW(null());
    let mut icon = LoadIconW(module, 101usize as _);
    if icon.is_null() {
        icon = LoadIconW(null_mut(), IDI_APPLICATION);
    }
    let mut wc: WNDCLASSW = zeroed();
    wc.hInstance = module;
    wc.lpfnWndProc = Some(proc);
    wc.hIcon = icon;
    wc.hCursor = LoadCursorW(null_mut(), IDC_HAND);
    wc.lpszClassName = class.as_ptr();
    RegisterClassW(&wc);
    let hwnd = CreateWindowExW(
        WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TOPMOST,
        class.as_ptr(),
        w("Navaa").as_ptr(),
        WS_POPUP,
        0,
        0,
        1,
        1,
        null_mut(),
        null_mut(),
        module,
        null(),
    );
    let mirror = w("Navaa.Mirror");
    wc.lpszClassName = mirror.as_ptr();
    RegisterClassW(&wc);
    let dashboard = w("Navaa.Speed.Dashboard.1");
    wc.lpfnWndProc = Some(dash_proc);
    wc.lpszClassName = dashboard.as_ptr();
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.style = CS_DROPSHADOW;
    RegisterClassW(&wc);
    let style = WS_POPUP | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut area: RECT = zeroed();
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0) == 0 {
        area.right = GetSystemMetrics(SM_CXSCREEN);
        area.bottom = GetSystemMetrics(SM_CYSCREEN);
    }
    let (width, height) = dashboard_size(GetDpiForSystem(), area);
    let dash = CreateWindowExW(
        WS_EX_APPWINDOW,
        dashboard.as_ptr(),
        w("Navaa").as_ptr(),
        style,
        area.left + (area.right - area.left - width) / 2,
        area.top + (area.bottom - area.top - height) / 2,
        width,
        height,
        null_mut(),
        null_mut(),
        module,
        null(),
    );
    if hwnd.is_null() || dash.is_null() {
        warning(msg("uierr"));
        return;
    }
    corners(dash, width, height);
    let mut a = App {
        hwnd,
        dash,
        icon,
        page: 0,
        tcp: Vec::new(),
        tcp_page: 0,
        task_msg: RegisterWindowMessageW(w("TaskbarCreated").as_ptr()),
        added: false,
        opt: Options::load(),
        ui: ui::Interaction::default(),
        preview: None,
        choices: vec![],
        temporarily_hidden: false,
        hidden: false,
        copies: vec![],
        hover: null_mut(),
        over: None,
        last_click: None,
        geometry: None,
        visibility: Visibility::default(),
        epoch: Instant::now(),
        perf: None,
        hardware: [None; 2],
        sensors: sensors::Monitor::default(),
        log: crate::log::Log::open(),
        drag_y: (0, 0),
        painted: Instant::now(),
        light: light(),
        drag: None,
        meter: restore(),
        last: Instant::now(),
        saved: Instant::now(),
        cpu_prev: None,
        cpu_pct: None,
        ram_pct: None,
    };

    hub::init(&mut a);
    a.sensors.refresh(&a.opt);
    a.sample();
    a.notify(false);
    a.paint();
    let interval = a.opt.interval;
    APP.with(|slot| *slot.borrow_mut() = Some(a));
    if SetTimer(hwnd, 1, interval, None) == 0 {
        warning(msg("uierr"));
        return;
    }
    SetTimer(hwnd, 2, 15000, None);
    SetTimer(hwnd, 4, 500, None);
    SetTimer(hwnd, 5, 15000, None);
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    events::stop();
    KillTimer(hwnd, 1);
    KillTimer(hwnd, 2);
    KillTimer(hwnd, 4);
    state(|a| {
        flush(&a.meter);
        for (h, _) in a.copies.drain(..) {
            DestroyWindow(h);
        }
        if !a.hover.is_null() {
            DestroyWindow(a.hover);
        }
        a.log.flush();
        a.notify(true);
    });
    DestroyWindow(dash);
    DestroyWindow(hwnd);
    CloseHandle(instance);
}

mod draw;
mod menu;
mod settings;
mod system;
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
        if self.opt.adapter != old.adapter {
            self.meter.reset_source();
            self.sample();
        }
        if self.opt.interval != old.interval {
            self.meter.clear_history();
            SetTimer(self.hwnd, 1, self.opt.interval, None);
        }
        self.paint();
        self.notify(false);
    }
    unsafe fn sample(&mut self) {
        let list = links();
        let now = Instant::now();
        let old_day = self.meter.day;
        let (date, hour) = clock();
        self.meter.hour = hour;
        self.meter.update(
            list,
            self.opt.adapter,
            now.duration_since(self.last).as_secs_f64(),
            date,
        );
        self.last = now;
        if self.preview.is_none()
            && self.page == 3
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
        if self.meter.day != old_day || self.saved.elapsed().as_secs() >= 60 {
            flush(&self.meter);
            self.saved = now;
        }
    }
    unsafe fn paint(&self) {
        let o = self.preview.unwrap_or(self.opt);
        let g = draw::geometry(&o);
        if ((self.hidden || self.temporarily_hidden) && self.preview.is_none()) || !g.show {
            if IsWindowVisible(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        } else {
            draw::overlay(self, &g, &o);
            SetWindowPos(
                self.hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOOWNERZORDER,
            );
        }
        if IsWindowVisible(self.dash) != 0 {
            InvalidateRect(self.dash, null(), 0);
        }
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
        let alert = self.added && (daily || stage != 0);
        if alert {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_INFO;
            for (to, v) in n.szInfoTitle[..63]
                .iter_mut()
                .zip(format!("Navaa • {}", t("limit")).encode_utf16())
            {
                *to = v;
            }
            let note = if daily {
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
            } else {
                self.meter.month_alert = self.opt.monthly * 1000 + stage;
            }
            flush(&self.meter);
        }
    }
}
unsafe fn page(n: usize) {
    state(|a| {
        a.page = n.min(3);
        a.tcp_page = 0;
        if a.page == 3 {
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
    match id {
        0 | DRAG => return,
        MIN => {
            ShowWindow(h, SW_MINIMIZE);
        }
        CLOSE => {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        _ if state(|a| a.preview.is_some()) == Some(true) => settings::action(h, id),
        SETTINGS => settings::show(),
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
        (
            lp as i16 as f32 * W as f32 / r.right.max(1) as f32,
            (lp >> 16) as i16 as f32 * H as f32 / r.bottom.max(1) as f32,
        )
    };
    match message {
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
                    b: [85., 260., 540., 114.],
                };
                let moving = a.preview.is_none()
                    && a.page == 0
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
                if a.ui.at(pt) == id {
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
            if state(|a| a.ui.popup != 0 || a.page == 3 && a.preview.is_none()) == Some(true) {
                dashboard_action(h, if (wp >> 16) as i16 > 0 { PREV } else { NEXT });
            }
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if message == WM_KEYDOWN || wp == VK_F10 as usize => {
            let Some((editing, popup, focus)) =
                state(|a| (a.preview.is_some(), a.ui.popup, a.ui.focus))
            else {
                return 0;
            };
            match wp as u16 {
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
        WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DISPLAYCHANGE | WM_DPICHANGED => {
            state(|a| {
                a.light = light();
                a.paint();
            });
        }
        WM_LBUTTONDOWN => {
            if settings::focus_existing() {
                return 0;
            }
            let mut p = zeroed();
            GetCursorPos(&mut p);
            SetCapture(h);
            state(|a| a.drag = Some((p.x, a.opt.offset, false)));
        }
        WM_MOUSEMOVE => {
            state(|a| {
                if let Some((start, orig, moved)) = a.drag {
                    let mut p = zeroed();
                    GetCursorPos(&mut p);
                    let dx = p.x - start;
                    if !a.opt.lock && (moved || dx.abs() >= 4) {
                        let g = draw::geometry(&a.opt);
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
                open_dashboard();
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
        MENU => settings::show(),
        OPEN => open_dashboard(),
        TRAY => match lp as u32 {
            WM_LBUTTONUP => open_dashboard(),
            WM_RBUTTONUP | WM_CONTEXTMENU => menu::show(h),
            _ => {}
        },
        WM_QUERYENDSESSION => {
            state(|a| flush(&a.meter));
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
        light: light(),
        drag: None,
        meter: restore(),
        last: Instant::now(),
        saved: Instant::now(),
        cpu_prev: None,
        cpu_pct: None,
        ram_pct: None,
    };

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
    let mut msg: MSG = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    KillTimer(hwnd, 1);
    KillTimer(hwnd, 2);
    state(|a| {
        flush(&a.meter);
        a.notify(true);
    });
    DestroyWindow(dash);
    DestroyWindow(hwnd);
    CloseHandle(instance);
}

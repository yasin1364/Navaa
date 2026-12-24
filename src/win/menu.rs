use super::*;
struct Popup(HMENU);
impl Popup {
    unsafe fn new() -> Self {
        Self(CreatePopupMenu())
    }
    unsafe fn item(&self, id: usize, name: &str, check: bool) {
        AppendMenuW(
            self.0,
            MF_STRING | if check { MF_CHECKED } else { 0 },
            id,
            w(name).as_ptr(),
        );
    }
    unsafe fn sep(&self) {
        AppendMenuW(self.0, MF_SEPARATOR, 0, null());
    }
    unsafe fn submenu(&self, name: &str, child: Self) {
        if AppendMenuW(self.0, MF_POPUP, child.0 as usize, w(name).as_ptr()) != 0 {
            std::mem::forget(child); // DestroyMenu on the parent releases all its submenus.
        }
    }
}
impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.0);
        }
    }
}
pub(super) unsafe fn show(owner: HWND) {
    if settings::focus_existing() {
        return;
    }
    let Some((o, hidden)) = state(|a| (a.opt, a.hidden)) else {
        return;
    };
    let t = |k| tr(o.lang, k);
    let m = Popup::new();
    m.item(1, t("dashboard"), false);
    m.item(2, t("settings"), false);
    SetMenuDefaultItem(m.0, 2, 0);
    for (i, key) in ["reports", "timer", "tcp", "export"]
        .into_iter()
        .enumerate()
    {
        m.item(i + 3, t(key), false);
    }
    m.item(35, t("dates"), false);
    m.item(30, t("advanced"), false);
    m.item(31, t("inspect"), false);
    m.item(32, t("hosts"), false);
    m.item(
        33,
        t(if state(|a| a.meter.paused) == Some(true) {
            "continue"
        } else {
            "hold"
        }),
        false,
    );
    let updates = Popup::new();
    updates.item(36, t("checknow"), false);
    updates.item(37, t("auto_update"), o.extra.auto_update);
    updates.item(34, t("updates"), false);
    m.submenu(
        &format!("{}  ·  {}", t("update_menu"), crate::release::CURRENT),
        updates,
    );
    m.sep();
    let sub = Popup::new();
    for (id, s, checked) in [
        (10, "single", !o.two),
        (11, "double", o.two),
        (12, "stats", o.stats),
        (13, "panel", o.panel),
        (14, "lock", o.lock),
        (15, "home", false),
        (16, "left", false),
        (17, "right", false),
        (18, "temporary", false),
        (19, "hidefull", o.hide_full),
    ] {
        sub.item(id, t(s), checked);
    }
    m.submenu(t("layout"), sub);
    m.item(20, t("top"), o.pin);
    m.item(21, t("startwin"), starts());
    m.item(22, t(if hidden { "show" } else { "hide" }), false);
    m.sep();
    m.item(23, t("exit"), false);
    let mut pt = zeroed();
    GetCursorPos(&mut pt);
    SetForegroundWindow(owner);
    let flags = TPM_RETURNCMD
        | TPM_RIGHTBUTTON
        | TPM_RIGHTALIGN
        | TPM_BOTTOMALIGN
        | if o.lang >= 6 { TPM_LAYOUTRTL } else { 0 };
    let id = TrackPopupMenu(m.0, flags, pt.x, pt.y, 0, owner, null());
    PostMessageW(owner, WM_NULL, 0, 0);
    match id {
        0 => (),
        1 => {
            page(0);
            open_dashboard();
        }
        2 => settings::show(),
        3..=5 => {
            page((id - 2) as usize);
            open_dashboard();
        }
        6 => settings::export(owner),
        21 => {
            if !set_start(!starts()) {
                warning(t("saveerr"));
            }
        }
        23 => PostQuitMessage(0),
        35 => dates::show(owner),
        30 => tools::advanced(owner),
        31 | 32 => tools::inspect(owner, id == 32),
        33 => tools::pause(),
        36 => updater::start(true),
        37 => updater::toggle(),
        34 => {
            ShellExecuteW(
                owner,
                w("open").as_ptr(),
                w("https://github.com/yasin1364/Navaa/releases").as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
        _ => {
            let saved = state(|a| {
                let old = a.opt;
                match id {
                    10 | 11 => a.opt.two = id == 11,
                    12 => a.opt.stats = !old.stats,
                    13 => a.opt.panel = !old.panel,
                    14 => a.opt.lock = !old.lock,
                    15 => {
                        a.opt.offset = 0;
                        a.hidden = false;
                        a.opt.extra.free = false;
                        a.opt.extra.y = 0;
                        a.opt.extra.screen = 0;
                        a.temporarily_hidden = false;
                    }
                    16 => a.opt.offset = (old.offset - 10).max(-40000),
                    17 => a.opt.offset = (old.offset + 10).min(40000),
                    18 => {
                        if SetTimer(a.hwnd, 3, 10000, None) != 0 {
                            a.temporarily_hidden = true;
                        }
                    }
                    19 => a.opt.hide_full = !old.hide_full,
                    20 => a.opt.pin = !old.pin,
                    22 => a.hidden = !a.hidden,
                    _ => {}
                }
                a.changed(old);
                a.opt.save()
            });
            if saved == Some(false) {
                warning(t("saveerr"));
            }
        }
    }
}

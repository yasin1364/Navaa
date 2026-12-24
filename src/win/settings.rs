//! Stage changes until Save. Native modal dialogs run outside the APP borrow.
use super::*;
use std::os::windows::ffi::OsStringExt;
use ui::*;
use windows_sys::Win32::UI::Controls::Dialogs::*;
pub(super) unsafe fn focus_existing() -> bool {
    if state(|a| a.preview.is_some()) == Some(true) {
        open_dashboard();
        true
    } else {
        false
    }
}
pub(super) unsafe fn show() {
    if focus_existing() {
        return;
    }
    state(|a| {
        a.preview = Some(a.opt);
        a.ui = Interaction {
            startup: starts(),
            desk: std::mem::take(&mut a.ui.desk),
            ..Interaction::default()
        };
        a.choices = vec![
            (0, String::new()),
            (ROUTED, tr(a.opt.lang, "route").into()),
            (PHYSICAL, tr(a.opt.lang, "physical").into()),
            (ALL, tr(a.opt.lang, "allnic").into()),
        ];
        for link in &a.meter.links {
            a.choices.push((
                link.id,
                if link.up {
                    link.name.clone()
                } else {
                    format!("{} ({})", link.name, tr(a.opt.lang, "offline"))
                },
            ));
        }
        if !a.choices.iter().any(|v| v.0 == a.opt.adapter) {
            a.choices
                .push((a.opt.adapter, tr(a.opt.lang, "missing").into()));
        }
        a.paint();
    });
    open_dashboard();
}
pub(super) unsafe fn cancel() {
    state(|a| {
        a.preview = None;
        a.ui = Interaction {
            desk: std::mem::take(&mut a.ui.desk),
            ..Default::default()
        };
        a.ui.desk.picker = 0;
        a.ui.desk.editing = 0;
        a.ui.desk.error = false;
        a.choices.clear();
        a.paint();
    });
}
pub(super) unsafe fn tab(n: usize) {
    if state(|a| a.preview.is_none()) == Some(true) {
        show()
    }
    state(|a| {
        a.ui.pref_page = n;
        a.ui.popup = 0;
        a.ui.focus = 0;
        a.ui.desk.screens = draw::screens().len().max(1);
        a.paint();
    });
}
pub(super) unsafe fn save() {
    let Some((Some(new), on)) = state(|a| (a.preview, a.ui.startup)) else {
        return;
    };
    if new.extra.mid >= new.extra.high {
        state(|a| {
            a.ui.desk.error = true;
            a.ui.pref_page = 3;
            a.ui.desk.section = 3;
        });
        return;
    }
    let before = starts();
    if before != on && !set_start(on) {
        warning(msg("saveerr"));
        return;
    }
    if !new.save() {
        if before != on {
            set_start(before);
        }
        warning(msg("saveerr"));
        return;
    }
    state(|a| {
        let old = a.opt;
        a.opt = new;
        a.preview = None;
        a.ui = Interaction {
            desk: std::mem::take(&mut a.ui.desk),
            ..Default::default()
        };
        a.ui.desk.picker = 0;
        a.ui.desk.editing = 0;
        a.ui.desk.error = false;
        a.choices.clear();
        a.changed(old);
    });
}
unsafe fn color(h: HWND, i: usize) {
    let Some(Some(o)) = state(|a| a.preview) else {
        return;
    };
    let mut colors = [0xffffffu32; 16];
    for (j, c) in [
        o.colors[0],
        o.colors[1],
        MINT,
        LILAC,
        0x58bcff,
        0xffaf7a,
        0xff7daa,
        0xf1da73,
        0x007563,
        0x6942b7,
    ]
    .into_iter()
    .enumerate()
    {
        colors[j] = c.swap_bytes() >> 8;
    }
    colors[2] = o.extra.medium_color.swap_bytes() >> 8;
    colors[3] = o.extra.high_color.swap_bytes() >> 8;
    let mut cc: CHOOSECOLORW = zeroed();
    cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = h;
    cc.rgbResult = colors[i];
    cc.lpCustColors = colors.as_mut_ptr();
    cc.Flags = CC_RGBINIT | CC_FULLOPEN;
    if ChooseColorW(&mut cc) != 0 {
        state(|a| {
            if let Some(o) = &mut a.preview {
                let c = cc.rgbResult.swap_bytes() >> 8;
                match i {
                    2 => o.extra.medium_color = c,
                    3 => o.extra.high_color = c,
                    _ => o.colors[i] = c,
                }
            }
            a.paint();
        });
    }
}
pub(super) unsafe fn action(h: HWND, id: u16) {
    match id {
        ADVANCED => tools::advanced(h),
        APPLY => save(),
        316 => color(h, 2),
        318 => color(h, 3),
        CANCEL => cancel(),
        134 | 135 => color(h, (id - 134) as usize),
        _ => {
            state(|a| {
                let Some(o) = a.preview.as_mut() else { return };
                let u = &mut a.ui;
                match id {
                    BLOCK => {
                        u.popup = 0;
                        u.focus = 0;
                    }
                    PREV | NEXT if u.popup != 0 => {
                        let n = items(u.popup, *o, &a.choices).0.len();
                        u.scroll = if id == PREV {
                            u.scroll.saturating_sub(10)
                        } else {
                            (u.scroll + 10).min(n.saturating_sub(10))
                        };
                        u.focus = 0;
                    }
                    TAB..=12 => {
                        u.pref_page = (id - TAB) as usize;
                        u.focus = 0;
                    }
                    HOME => {
                        o.offset = 0;
                        o.extra.free = false;
                        o.extra.y = 0;
                        o.extra.screen = 0;
                    }
                    DEFAULTS => {
                        *o = Options {
                            extra: o.extra,
                            lang: o.lang,
                            monthly: o.monthly,
                            pin: o.pin,
                            adapter: o.adapter,
                            units: o.units,
                            interval: o.interval,
                            limit: o.limit,
                            smooth: o.smooth,
                            lock: o.lock,
                            hide_full: o.hide_full,
                            offset: o.offset,
                            ..Options::default()
                        }
                    }
                    120 => o.stats = !o.stats,
                    121 => o.panel = !o.panel,
                    122 => o.lock = !o.lock,
                    123 => o.hide_full = !o.hide_full,
                    124 => u.startup = !u.startup,
                    128 => o.pin = !o.pin,
                    UPLOAD_FIRST => o.upload_first = !o.upload_first,
                    PICK.. => {
                        choose(o, u.popup, (id - PICK) as usize, &a.choices);
                        u.popup = 0;
                        u.focus = 0;
                    }
                    FIELD..=135 => {
                        let (l, i) = items(id, *o, &a.choices);
                        if !l.is_empty() {
                            u.popup = id;
                            u.scroll = i.min(l.len().saturating_sub(10));
                            u.focus = PICK + i as u16;
                        }
                    }
                    _ => return,
                }
                a.paint();
            });
        }
    }
}
pub(super) unsafe fn export(owner: HWND) {
    let Some(csv) = state(|a| a.meter.csv()) else {
        return;
    };
    save_as(owner, "csv", &csv);
}
pub(super) unsafe fn save_as(owner: HWND, extension: &str, csv: &str) {
    save_bytes(owner, extension, csv.as_bytes());
}
pub(super) unsafe fn save_bytes(owner: HWND, extension: &str, csv: &[u8]) {
    let mut file = vec![0u16; 32768];
    let name = w(&format!("Navaa-{}.{extension}", day()));
    file[..name.len()].copy_from_slice(&name);
    let filter = w(&format!("{extension} (*.{extension})\0*.{extension}\0"));
    let ext = w(extension);
    let title = w(msg("save"));
    let mut f: OPENFILENAMEW = zeroed();
    f.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    f.hwndOwner = owner;
    f.lpstrFilter = filter.as_ptr();
    f.lpstrDefExt = ext.as_ptr();
    f.lpstrTitle = title.as_ptr();
    f.lpstrFile = file.as_mut_ptr();
    f.nMaxFile = file.len() as u32;
    f.Flags = OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if GetSaveFileNameW(&mut f) != 0 {
        let end = file.iter().position(|&n| n == 0).unwrap_or(file.len());
        let path = std::ffi::OsString::from_wide(&file[..end]);
        if std::fs::write(path, csv).is_err() {
            warning(super::msg("saveerr"));
        }
    }
}
pub(super) unsafe fn special(id: u16) {
    state(|a| {
        let u = &mut a.ui;
        let d = &mut u.desk;
        d.error = false;
        u.focus = 0;
        if matches!(id, 264 | 265 | 303 | 304 | 306 | 317 | 319 | 320 | 323) {
            d.editing = id;
            d.selected = true;
            d.buffer = if id < 300 {
                d.dates[(id - 264) as usize].clone()
            } else {
                number(id, a.preview.unwrap_or(a.opt).extra)
            };
            return;
        }
        let Some(o) = a.preview.as_mut() else { return };
        let x = &mut o.extra;
        match id {
            230..=233 => d.section = (id - SECTION) as usize,
            256 => x.auto_update = !x.auto_update,
            305 => x.screen = (x.screen + 1) % d.screens.max(1) as u32,
            309 => {
                x.free = !x.free;
                x.y = 0
            }
            310 => x.short = !x.short,
            311 => x.fixed = !x.fixed,
            312 => x.gpu = !x.gpu,
            313 => x.wifi = !x.wifi,
            314 => x.cycle = !x.cycle,
            315 => x.level = !x.level,
            321 => x.ping = !x.ping,
            322 => x.public = !x.public,
            324 => x.mirror = !x.mirror,
            325 => x.hover = !x.hover,
            326 => x.thermal = !x.thermal,
            327 => x.fahrenheit = !x.fahrenheit,
            _ => (),
        }
        a.paint()
    });
}
pub(super) unsafe fn type_char(ch: char) {
    state(|a| {
        let d = &mut a.ui.desk;
        if d.editing == 0 {
            return;
        }
        let c = match ch {
            '۰'..='۹' => char::from_u32(ch as u32 - '۰' as u32 + 48).unwrap(),
            '٠'..='٩' => char::from_u32(ch as u32 - '٠' as u32 + 48).unwrap(),
            _ => ch,
        };
        if c == '\x08' || c.is_ascii_digit() || matches!(c, '/' | '.' | '-') {
            if d.selected {
                d.buffer.clear();
                d.selected = false;
            }
            if c == '\x08' {
                d.buffer.pop();
            } else if d.buffer.len() < 16 {
                d.buffer.push(c);
            }
            d.error = false;
            InvalidateRect(a.dash, null(), 0);
        }
    });
}
pub(super) unsafe fn finish(discard: bool) -> bool {
    let ok = state(|a| {
        let d = &mut a.ui.desk;
        let id = d.editing;
        if id == 0 {
            return true;
        }
        if discard {
            d.editing = 0;
            d.error = false;
            return true;
        }
        let valid = if id >= 420 {
            let valid = d.hub.edit(id, &d.buffer, a.opt.extra.solar);
            if valid {
                d.hub.updated = 0;
                if matches!(id, 440 | 441) {
                    d.hub.q = Default::default();
                }
            }
            valid && put(KEY, "Center", &d.hub.cfg.encode().to_string())
        } else if id < 300 {
            if let Some(k) = crate::calendar::parse(&d.buffer, d.solar) {
                d.dates[(id - 264) as usize] = crate::calendar::fmt(k, d.solar);
                d.period = 6;
                d.offset = 0;
                true
            } else {
                false
            }
        } else if let Some(o) = a.preview.as_mut() {
            let x = &mut o.extra;
            match (id, d.buffer.parse::<u32>().ok()) {
                (303, Some(n @ 0..=100000)) => {
                    x.scale = n;
                    true
                }
                (304, Some(n @ 10..=100)) => {
                    x.graph_alpha = n;
                    true
                }
                (306, Some(n @ 30..=100)) => {
                    x.opacity = n;
                    true
                }
                (317, Some(n @ 1..=99999)) => {
                    x.mid = n;
                    true
                }
                (319, Some(n @ 2..=100000)) => {
                    x.high = n;
                    true
                }
                (320, Some(n @ 1..=31)) => {
                    x.billing = n;
                    true
                }
                (323, _) => {
                    if let Some(ip) = d.buffer.parse::<std::net::Ipv4Addr>().ok().filter(|ip| {
                        !ip.is_unspecified() && !ip.is_multicast() && !ip.is_broadcast()
                    }) {
                        x.target = ip.into();
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            }
        } else {
            false
        };
        d.error = !valid;
        if valid {
            d.editing = 0;
        }
        a.paint();
        valid
    })
    .unwrap_or(false);
    ok
}
pub(super) unsafe fn read_json(owner: HWND) -> Option<serde_json::Value> {
    let mut file = vec![0u16; 32768];
    let filter = w("Navaa JSON\0*.json\0");
    let mut f: OPENFILENAMEW = zeroed();
    f.lStructSize = size_of::<OPENFILENAMEW>() as u32;
    f.hwndOwner = owner;
    f.lpstrFilter = filter.as_ptr();
    f.lpstrFile = file.as_mut_ptr();
    f.nMaxFile = file.len() as u32;
    f.Flags = OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER;
    if GetOpenFileNameW(&mut f) == 0 {
        return None;
    }
    let path = std::ffi::OsString::from_wide(&file[..file.iter().position(|&n| n == 0)?]);
    let data = std::fs::metadata(&path)
        .ok()
        .filter(|v| v.len() < 64_000_000)
        .and_then(|_| std::fs::read(path).ok())
        .and_then(|b| serde_json::from_slice(&b).ok());
    if data.is_none() {
        warning(msg("saveerr"))
    }
    data
}

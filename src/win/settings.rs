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
            ..Interaction::default()
        };
        a.choices = vec![(0, String::new())];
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
        a.ui = Interaction::default();
        a.choices.clear();
        a.paint();
    });
}
unsafe fn save() {
    let Some((Some(new), on)) = state(|a| (a.preview, a.ui.startup)) else {
        return;
    };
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
        a.ui = Interaction::default();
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
    let mut cc: CHOOSECOLORW = zeroed();
    cc.lStructSize = size_of::<CHOOSECOLORW>() as u32;
    cc.hwndOwner = h;
    cc.rgbResult = colors[i];
    cc.lpCustColors = colors.as_mut_ptr();
    cc.Flags = CC_RGBINIT | CC_FULLOPEN;
    if ChooseColorW(&mut cc) != 0 {
        state(|a| {
            if let Some(o) = &mut a.preview {
                o.colors[i] = cc.rgbResult.swap_bytes() >> 8;
            }
            a.paint();
        });
    }
}
pub(super) unsafe fn action(h: HWND, id: u16) {
    match id {
        APPLY => save(),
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
                    HOME => o.offset = 0,
                    DEFAULTS => {
                        *o = Options {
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
    let mut file = vec![0u16; 32768];
    let name = w(&format!("Navaa-{}.csv", day()));
    file[..name.len()].copy_from_slice(&name);
    let filter = w("CSV (*.csv)\0*.csv\0");
    let ext = w("csv");
    let title = w(msg("export"));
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

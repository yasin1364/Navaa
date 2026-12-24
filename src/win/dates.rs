use super::*;
use crate::calendar::*;
pub(super) unsafe fn show(_: HWND) {
    page(6);
    state(|a| {
        let d = &mut a.ui.desk;
        d.solar = a.opt.extra.solar;
        d.first = a.opt.extra.first;
        d.period = 2;
        d.period_dates(day());
    });
    action(267);
    open_dashboard()
}
pub(super) unsafe fn action(id: u16) {
    let result = state(|a| {
        let d = &mut a.ui.desk;
        match id {
            260 | 261 => {
                let old = d.bounds();
                let solar = id == 261;
                if d.solar != solar {
                    d.solar = solar;
                    d.first = if solar { 5 } else { 0 };
                    if let Some((a, b)) = old {
                        d.dates = [a, b].map(|k| fmt(k, d.solar))
                    }
                }
            }
            266 => {
                let old = a.opt;
                let mut o = old;
                o.extra.first = d.first;
                o.extra.solar = d.solar;
                if !o.save() {
                    return false;
                }
                a.opt = o;
                a.changed(old);
                return true;
            }
            _ => (),
        }
        d.period_dates(day());
        let Some((start, end)) = d.bounds() else {
            d.error = true;
            return true;
        };
        d.error = false;
        d.days = a.log.days(start, end);
        for &(k, p) in &a.meter.recent {
            d.days.insert(k, p);
        }
        d.days.insert(a.meter.day, a.meter.today);
        true
    });
    if result == Some(false) {
        warning(msg("saveerr"))
    } else if id == 266 {
        page(1)
    }
}
pub(super) unsafe fn export(h: HWND) {
    action(267);
    if let Some(Some(csv)) = state(|a| {
        let d = &a.ui.desk;
        let (x, y) = d.bounds()?;
        let (_, csv, _, n) = range(&d.days, x, y, d.solar);
        (n > 0).then_some(csv)
    }) {
        settings::save_as(h, "csv", &csv)
    }
}

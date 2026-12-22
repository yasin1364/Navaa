//! Windows and the offline preview share this renderer and the same hit regions.
#![allow(clippy::too_many_arguments)]
mod canvas;
mod icons;
mod pages;
mod prefs;
use crate::{core::*, i18n::*};
pub use canvas::Canvas;
use canvas::*;
#[cfg(any(windows, test))]
pub use prefs::{choose, items};
use tiny_skia::*;
pub const W: i32 = 680;
pub const H: i32 = 594;
const BG: u32 = 0x0f131c;
const FG: u32 = 0xf2f6ff;
const SUB: u32 = 0xa2aec4;
const DIM: u32 = 0x8390a8;
pub const MINT: u32 = 0x51e0c0;
pub const LILAC: u32 = 0xb09bff;
const EDGE: u32 = 0x2b3344;
const SURF: u32 = 0x1d2433;
pub const MIN: u16 = 1;
pub const CLOSE: u16 = 2;
pub const PIN: u16 = 3;
pub const SETTINGS: u16 = 4;
pub const CSV: u16 = 5;
pub const TAB: u16 = 10;
pub const START: u16 = 20;
pub const RESET: u16 = 21;
pub const PREV: u16 = 22;
pub const NEXT: u16 = 23;
pub const APPLY: u16 = 24;
pub const CANCEL: u16 = 25;
pub const DEFAULTS: u16 = 26;
pub const HOME: u16 = 27;
pub const DRAG: u16 = 28;
pub const FIELD: u16 = 100;
pub const PICK: u16 = 1000;
pub const BLOCK: u16 = 29;
pub const UPLOAD_FIRST: u16 = 129;
pub const CHART: [f32; 4] = [85., 264., 540., 106.];
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: u16,
    pub b: [f32; 4],
}
impl Hit {
    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        let [l, t, w, h] = self.b;
        x >= l && x < l + w && y >= t && y < t + h
    }
}
#[derive(Default)]
pub struct Interaction {
    pub cursor: (f32, f32),
    pub focus: u16,
    pub pressed: u16,
    pub hits: Vec<Hit>,
    pub popup: u16,
    pub scroll: usize,
    pub pref_page: usize,
    pub startup: bool,
}
impl Interaction {
    pub fn at(&self, pos: (f32, f32)) -> u16 {
        self.hits
            .iter()
            .rev()
            .find(|e| e.contains(pos))
            .map(|e| e.id)
            .unwrap_or_default()
    }
    pub fn cycle(&mut self, back: bool) {
        let ids: Vec<_> = self
            .hits
            .iter()
            .map(|e| e.id)
            .filter(|&id| id != DRAG && id != BLOCK && (self.popup == 0 || id >= PICK))
            .collect();
        if ids.is_empty() {
            return;
        }
        let n = ids.len();
        self.focus = ids[ids
            .iter()
            .position(|i| *i == self.focus)
            .map(|i| if back { (i + n - 1) % n } else { (i + 1) % n })
            .unwrap_or(if back { n - 1 } else { 0 })];
    }
}
pub struct Model<'a> {
    pub meter: &'a Meter,
    pub opt: Options,
    pub cpu: Option<u32>,
    pub ram: Option<u32>,
    pub page: usize,
    pub tcp: &'a [(String, u32, u32)],
    pub tcp_page: usize,
    pub settings: bool,
    pub adapters: &'a [(u128, String)],
}
impl Model<'_> {
    fn t(&self, key: &str) -> &'static str {
        tr(self.opt.lang, key)
    }
    fn names(&self) -> String {
        let m = self.meter;
        let s = m
            .links
            .iter()
            .filter(|l| m.active.contains(&l.id))
            .map(|l| l.name.as_str())
            .collect::<Vec<_>>()
            .join(" + ");
        if s.is_empty() {
            self.t("offline").to_owned()
        } else {
            s
        }
    }
}
impl Canvas {
    fn control(&mut self, id: u16, icon: &str, x: f32, y: f32, on: bool) {
        let b = [x - 17., y - 16., 34., 32.];
        let hot = self.hit(id, b);
        if hot || on {
            self.rect(
                b,
                9.,
                if id == CLOSE {
                    0xef596b
                } else if on {
                    MINT
                } else {
                    FG
                },
                if id == CLOSE { 210 } else { 26 },
            );
        }
        self.icon(
            icon,
            x,
            y,
            19.,
            if on {
                MINT
            } else if hot {
                FG
            } else {
                SUB
            },
        );
    }
    fn btn(&mut self, id: u16, b: [f32; 4], key: &str, label: &str, primary: bool) {
        let [x, y, w, h] = b;
        let hot = self.hit(id, b);
        let color = if primary {
            0x052720
        } else if hot {
            FG
        } else {
            0xd0d9ea
        };
        let pressed = self.pressed == id;
        self.rect(
            b,
            10.,
            if primary {
                if hot {
                    0x7ff2d6
                } else {
                    MINT
                }
            } else if hot {
                0x2d3749
            } else {
                SURF
            },
            255,
        );
        if pressed {
            self.rect(b, 10., 0x000000, 40);
        }
        if !primary {
            self.stroke(
                &rr(x, y, w, h, 10.),
                1.,
                0xb5c4db,
                if hot { 67 } else { 29 },
            );
        }
        let offset = if key.is_empty() { 0. } else { 11. };
        if !key.is_empty() {
            self.icon(
                key,
                if label.is_empty() {
                    x + w / 2.
                } else {
                    x + 20.
                },
                y + h / 2.,
                17.,
                color,
            );
        }
        self.text(
            x + w / 2. + offset,
            y + h / 2.,
            w - 16. - offset * 2.,
            label,
            13.,
            true,
            color,
            1,
        );
    }
    fn header(&mut self, v: &Model, ui: &Interaction) {
        let _ = self.hit(DRAG, [0., 0., 680., 66.]);
        if v.settings {
            self.control(CANCEL, "back", 39., 34., false);
            self.text(69., 34., 340., v.t("settings"), 21., true, FG, 0);
        } else {
            self.logo(25., 18., 32.);
            self.text(68., 34., 93., "Navaa", 21., true, FG, 0);
            self.line(&[(152., 24.), (152., 44.)], 1., EDGE, 255);
            let status = if v.meter.active.is_empty() { DIM } else { MINT };
            self.dot(174., 34., 6.5, status, 26);
            self.dot(174., 34., 3.3, status, 255);
            self.text(187., 34., 312., &v.names(), 13., false, SUB, 0);
            self.control(PIN, "pin", 535., 34., v.opt.pin);
        }
        self.line(&[(569.5, 25.), (569.5, 43.)], 1., EDGE, 240);
        self.control(MIN, "min", 600., 34., false);
        self.control(CLOSE, "close", 641., 34., false);
        let (labels, icons, page): (&[&str], &[&str], usize) = if v.settings {
            (
                &["appearance", "general", "network"],
                &["appearance", "general", "tcp"],
                ui.pref_page,
            )
        } else {
            (
                &["live", "reports", "timer", "tcp"],
                &["live", "reports", "timer", "tcp"],
                v.page,
            )
        };
        let area = [24., 70., 632., 46.];
        self.rect(area, 13., 0x191f2c, 255);
        self.stroke(&rr(24., 70., 632., 46., 13.), 1., 0x293041, 210);
        let tw = 624. / labels.len() as f32;
        for (i, &key) in labels.iter().enumerate() {
            let l = 28. + tw * i as f32;
            let on = i == page;
            let b = [l, 74., tw, 38.];
            let hot = self.hit(TAB + i as u16, b);
            if on || hot {
                self.rect(b, 10., if on { 0x23413f } else { 0x252e40 }, 255);
            }
            if on {
                self.stroke(&rr(l, 74., tw, 38., 10.), 1., MINT, 52);
            }
            let col = if on {
                MINT
            } else if hot {
                FG
            } else {
                SUB
            };
            let text = v.t(key);
            let guess = (text.chars().count() as f32
                * if v.opt.lang == 3 || v.opt.lang == 4 {
                    13.
                } else {
                    7.1
                }
                + 26.)
                .min(tw - 18.);
            let cx = l + tw / 2.;
            self.icon(icons[i], cx - guess / 2. + 8., 93., 18., col);
            self.text(cx + 13., 93., guess - 21., text, 13.5, true, col, 1);
        }
    }
    fn footer(&mut self, v: &Model) {
        self.line(&[(25., 526.5), (655., 526.5)], 1., EDGE, 220);
        for (j, (label, pct, icon, col)) in
            [("CPU", v.cpu, "cpu", MINT), ("RAM", v.ram, "ram", LILAC)]
                .into_iter()
                .enumerate()
        {
            let x = 35. + j as f32 * 163.;
            self.icon(icon, x, 559., 19., SUB);
            self.text(x + 16., 559., 37., label, 12., true, SUB, 0);
            self.rect([x + 55., 557., 45., 4.], 2., 0x30394b, 255);
            if let Some(n) = pct {
                self.rect([x + 55., 557., 45. * n as f32 / 100., 4.], 2., col, 255);
            }
            self.text(
                x + 108.,
                559.,
                39.,
                &pct.map(|n| format!("{n}%")).unwrap_or_else(|| "—".into()),
                12.5,
                true,
                FG,
                0,
            );
        }
        self.btn(CSV, [374., 540., 134., 38.], "export", v.t("export"), false);
        self.btn(
            SETTINGS,
            [520., 540., 136., 38.],
            "settings",
            v.t("settings"),
            false,
        );
    }
}
pub fn render(v: &Model, ui: &Interaction, w: u32, h: u32) -> Canvas {
    let mut c = Canvas::new(w, h, w as f32 / W as f32);
    c.cursor = ui.cursor;
    c.focus = ui.focus;
    c.pressed = ui.pressed;
    c.pix.fill(Color::from_rgba8(
        (BG >> 16) as u8,
        (BG >> 8) as u8,
        BG as u8,
        255,
    ));
    c.header(v, ui);
    if v.settings {
        c.settings(v, ui);
    } else {
        match v.page {
            0 => c.live(v),
            1 => c.reports(v),
            2 => c.timer(v),
            _ => c.tcp(v),
        }
        c.footer(v);
    }
    if let Some(h) = c.hits.iter().find(|h| h.id == c.focus && h.id != 0) {
        let [x, y, w, h] = h.b;
        c.stroke(&rr(x, y, w, h, 10.), 1.5, MINT, 244);
    }
    c.stroke(
        &rr(0.5, 0.5, W as f32 - 1., H as f32 - 1., 13.),
        1.,
        0x475167,
        140,
    );
    c
}
/// Compact Inter overlay, kept separate from the dashboard so it can be painted alone.
pub fn taskbar(
    m: &Meter,
    opt: Options,
    stats: [Option<u32>; 2],
    light: bool,
    h: u32,
    k: f32,
) -> Pixmap {
    let height = h as f32 / k;
    let row = height / if opt.two { 2. } else { 1. };
    let px = (opt.size as f32).min(row * 0.83);
    let n = if opt.two { 1. } else { 2. };
    let sw = if opt.stats { px * 6.7 + 12. } else { 0. };
    let sector = px * if opt.units == 2 { 5.95 } else { 5.5 } + 29.;
    let width = (sw + sector) * n;
    let mut c = Canvas::new((width * k).ceil() as u32, h, k);
    let (bg, fg, line) = if light {
        (0xf7f9ff, 0x202d40, 0xd2dbe8)
    } else {
        (0x121825, FG, 0x364053)
    };
    c.rect([0., 0., width, height], 0., bg, 4);
    if opt.panel {
        c.rect([0.5, 0.5, width - 1., height - 1.], 8., bg, 243);
        c.stroke(&rr(0.5, 0.5, width - 1., height - 1., 8.), 1., line, 190);
        if opt.two {
            c.line(&[(8., row), (width - 8., row)], 0.8, line, 170);
        } else {
            let x = sw * n + sector;
            c.line(&[(x, 6.), (x, height - 6.)], 1., line, 210);
        }
        if opt.stats {
            c.line(&[(sw * n, 4.), (sw * n, height - 4.)], 1., line, 210);
        }
    }
    for (i, &stat) in stats.iter().enumerate() {
        let y = row * (if opt.two { i as f32 } else { 0. } + 0.5);
        let dx = if opt.two { 0. } else { i as f32 };
        if opt.stats {
            let percent = stat.map(|n| format!("{n}%")).unwrap_or_else(|| "—".into());
            c.label(
                (dx + 0.5) * sw,
                y,
                sw - 10.,
                &format!("{}  {}", ["CPU", "RAM"][i], percent),
                px,
                opt.weight,
                fg,
                1,
            );
        }
        let i = opt.order()[i];
        let x = sw * n + dx * sector;
        let mut col = opt.colors[i];
        if light && col == [MINT, LILAC][i] {
            col = [0x007563, 0x6942b7][i];
        }
        c.icon(["down", "up"][i], x + 13., y, px + 4., col);
        c.label(
            x + sector - 9.,
            y,
            sector - 31.,
            &m.display(i, &opt),
            px,
            opt.weight,
            col,
            2,
        );
    }
    c.pix
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_views_all_languages() {
        let m = Meter {
            day: 20261222,
            ..Meter::default()
        };
        let mut v = Model {
            meter: &m,
            opt: Options::default(),
            cpu: None,
            ram: None,
            page: 0,
            tcp: &[],
            tcp_page: 0,
            settings: false,
            adapters: &[(0, String::new())],
        };
        for lang in 0..8 {
            v.opt.lang = lang;
            for i in 0..7usize {
                v.page = i.min(3);
                v.settings = i >= 4;
                let mut ui = Interaction {
                    pref_page: i.saturating_sub(4),
                    ..Interaction::default()
                };
                ui.hits = render(&v, &ui, 680, 594).hits;
                assert_eq!(ui.at((639., 32.)), CLOSE);
                assert_eq!(ui.at((70., 81.)), TAB);
                if i == 4 {
                    assert_eq!(ui.at((616., 481.)), UPLOAD_FIRST);
                    assert_eq!(ui.at((108., 481.)), UPLOAD_FIRST);
                }
                assert_eq!(
                    ui.at((626., 562.)),
                    if v.settings { APPLY } else { SETTINGS }
                );
            }
        }
    }
    #[test]
    fn menus_and_migration() {
        let adapters = [(0, String::new()), (154, "wifi".into())];
        let mut o = Options::parse("lang=0 face=1 px=11 down=16736861 up=12183100");
        assert_eq!((o.face, o.size), (3, 12));
        assert_eq!(o.colors, [MINT, LILAC]);
        for id in [
            110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 125, 126, 127,
        ] {
            let (names, _) = items(id, o, &adapters);
            assert!(!names.is_empty());
            for i in 0..names.len() {
                choose(&mut o, id, i, &adapters);
                assert_eq!(items(id, o, &adapters).1, i);
                assert_eq!(Options::parse(&o.encode()), o);
            }
        }
        o.colors = [0xff625d, 0xb9e63c];
        o.face = 1;
        o.size = 11;
        o.weight = 1;
        assert_eq!(Options::parse(&o.encode()), o);
    }
    #[test]
    fn overlay_layouts() {
        let m = Meter {
            valid: true,
            rates: [239000., 5.],
            ..Meter::default()
        };
        for two in [true, false] {
            for stats in [true, false] {
                for weight in 0..3 {
                    let p = taskbar(
                        &m,
                        Options {
                            two,
                            stats,
                            weight,
                            panel: false,
                            ..Options::default()
                        },
                        [Some(100), Some(19)],
                        false,
                        if two { 34 } else { 27 },
                        1.,
                    );
                    assert!(p.pixels().iter().any(|c| c.alpha() > 165));
                    assert!(p.pixels().iter().all(|c| c.alpha() > 0));
                }
            }
        }
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;
    #[test]
    fn display_order_only_changes_presentation() {
        let previous = Options::parse("skin=13 lang=7 two=1 down=123 up=456");
        assert_eq!(previous.order(), [0, 1]);
        let o = Options {
            upload_first: true,
            ..previous
        };
        let saved = Options::parse(&o.encode());
        assert_eq!(saved.order(), [1, 0]);
        assert_eq!(saved.colors, [123, 456]);
        assert_eq!(saved.lang, 7);
        assert!(saved.two);
        let meter = Meter {
            today: [210, 31],
            valid: true,
            rates: [210., 31.],
            ..Meter::default()
        };
        let snapshot = meter.csv();
        assert_eq!(
            saved.order().map(|i| meter.display(i, &saved)),
            ["31 B/s", "210 B/s"]
        );
        assert_eq!(snapshot, meter.csv());
        assert!(snapshot.contains(",210,31,241"));
    }
    #[test]
    fn first_panel_tracks_its_arrow_and_color_in_both_layouts() {
        let meter = Meter {
            valid: true,
            rates: [351012., 7125.],
            ..Meter::default()
        };
        for two in [true, false] {
            for upload_first in [true, false] {
                for stats in [true, false] {
                    let opt = Options {
                        two,
                        stats,
                        upload_first,
                        colors: [0xff0000, 0x0000ff],
                        ..Options::default()
                    };
                    let height = if two { 34 } else { 27 };
                    let p = taskbar(&meter, opt, [Some(7), Some(45)], false, height, 1.);
                    let mut count = [[0u32; 2]; 2];
                    for (i, c) in p.pixels().iter().enumerate() {
                        let x = i as u32 % p.width();
                        let y = i as u32 / p.width();
                        let slot = if two {
                            y >= height / 2
                        } else {
                            x >= p.width() - 95
                        };
                        if c.red() > 150 && c.blue() < 70 {
                            count[slot as usize][0] += 1
                        }
                        if c.blue() > 150 && c.red() < 70 {
                            count[slot as usize][1] += 1
                        }
                    }
                    for (j, dir) in opt.order().into_iter().enumerate() {
                        assert!(count[j][dir] > 25);
                        assert_eq!(count[j][1 - dir], 0);
                    }
                }
            }
        }
    }
}

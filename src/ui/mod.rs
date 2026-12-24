//! Windows and the offline preview share this renderer and the same hit regions.
#![allow(clippy::too_many_arguments)]
mod canvas;
mod icons;
mod pages;
mod prefs;
mod studio;
use crate::{core::*, i18n::*};
pub use canvas::Canvas;
use canvas::*;
#[cfg(any(windows, test))]
pub use prefs::{choose, items};
pub use studio::*;
use tiny_skia::*;
pub const W: i32 = 872;
pub const H: i32 = 620;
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
pub const ADVANCED: u16 = 30;
pub const TOOLS: u16 = 31;
pub const DATES: u16 = 32;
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
    pub desk: Desk,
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
            .filter(|&id| {
                id != DRAG
                    && id != BLOCK
                    && (self.popup == 0 || id >= PICK)
                    && (self.desk.picker == 0 || (600..609).contains(&id))
            })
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
}
pub fn virtual_width(collapsed: bool) -> i32 {
    if collapsed {
        736
    } else {
        W
    }
}
pub fn viewport(w: i32, h: i32, collapsed: bool) -> (i32, i32, i32, i32) {
    let width = virtual_width(collapsed);
    let scale = (w as f32 / width as f32).min(h as f32 / H as f32);
    let a = ((width as f32 * scale) as i32).max(1);
    let b = ((H as f32 * scale) as i32).max(1);
    ((w - a) / 2, (h - b) / 2, a, b)
}
pub fn render(v: &Model, ui: &Interaction, w: u32, h: u32) -> Canvas {
    let vw = virtual_width(ui.desk.hub.collapsed);
    let mut c = Canvas::new(w, h, w as f32 / vw as f32);
    c.rtl = v.opt.lang == 7;
    c.cursor = ui.cursor;
    if c.rtl {
        c.cursor.0 = vw as f32 - c.cursor.0;
    }
    c.focus = ui.focus;
    c.pressed = ui.pressed;
    c.pix.fill(Color::from_rgba8(
        (BG >> 16) as u8,
        (BG >> 8) as u8,
        BG as u8,
        255,
    ));
    c.studio(v, ui);
    if let Some(h) = c.hits.iter().find(|h| h.id == c.focus && h.id != 0) {
        let [x, y, w, h] = h.b;
        c.stroke(&rr(x, y, w, h, 10.), 1.5, MINT, 244);
    }
    c.stroke(
        &rr(0.5, 0.5, vw as f32 - 1., H as f32 - 1., 13.),
        1.,
        0x475167,
        140,
    );
    if c.rtl {
        for hit in &mut c.hits {
            hit.b[0] = vw as f32 - hit.b[0] - hit.b[2];
        }
        for row in c.pix.pixels_mut().chunks_exact_mut(w as usize) {
            row.reverse();
        }
    }
    let hub = &ui.desk.hub;
    if hub.cfg.theme == 1 || hub.cfg.theme == 2 && hub.light {
        for p in c.pix.data_mut().chunks_exact_mut(4) {
            let [r, g, b] = [p[0] as i32, p[1] as i32, p[2] as i32];
            let avg = (r * 3 + g * 6 + b) / 10;
            let target = if avg < 50 {
                (215 + avg).min(254)
            } else {
                (259 - avg).clamp(22, 205)
            };
            let l = if r.max(g).max(b) - r.min(g).min(b) > 45 {
                target.clamp(73, 144)
            } else {
                target
            };
            for k in 0..3 {
                p[k] = (l + (p[k] as i32 - avg) * 3 / 4).clamp(0, 255) as u8;
            }
        }
    }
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
    let fonts = m.style;
    let size = |i: usize| {
        if fonts[i + 2] == 0 {
            opt.size as f32
        } else {
            (8 + fonts[i + 2]) as f32
        }
        .min(row * 0.83)
    };
    let px = size(0).max(size(1)).max((opt.size as f32).min(row * 0.83));
    let n = if opt.two { 1. } else { 2. };
    let sw = if opt.stats { px * 6.7 + 12. } else { 0. };
    let sector = px * if opt.units == 2 { 5.95 } else { 5.5 } + 29.;
    let base = (sw + sector) * n;
    let width = base + extras_width(opt) + m.added_width as f32;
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
        let px = size(i);
        let x = sw * n + dx * sector;
        let mut col = opt.colors[i];
        if light && col == [MINT, LILAC][i] {
            col = [0x007563, 0x6942b7][i];
        }
        if opt.extra.arrows == 0 {
            c.icon(["down", "up"][i], x + 13., y, px + 4., col);
        } else {
            let sign = if i == 0 { 1. } else { -1. };
            let d = if opt.extra.arrows == 3 || opt.extra.arrows == 4 {
                3.
            } else {
                4.6
            };
            let t = |z: f32| {
                [
                    (x + 13. - d, y + sign * (z - d * 0.65)),
                    (x + 13., y + sign * (z + d * 0.7)),
                    (x + 13. + d, y + sign * (z - d * 0.65)),
                ]
            };
            if opt.extra.arrows == 5 {
                c.line(&t(-2.6), 1.5, col, 255);
                c.line(&t(2.6), 1.5, col, 255)
            } else {
                let mut path = PathBuilder::new();
                let [a, b, d] = t(0.);
                path.move_to(a.0, a.1);
                path.line_to(b.0, b.1);
                path.line_to(d.0, d.1);
                path.close();
                if let Some(p) = path.finish() {
                    if opt.extra.arrows % 2 == 1 {
                        c.fill(&p, &color(col, 255))
                    } else {
                        c.stroke(&p, 1.3, col, 255)
                    }
                }
            }
        }
        c.label(
            x + sector - 9.,
            y,
            sector - 31.,
            &readout(m, i, &opt),
            px,
            if fonts[i] == 0 {
                opt.weight
            } else {
                fonts[i] as u32 - 1
            },
            col,
            2,
        );
    }
    extras(&mut c, base, height, m, opt, fg);
    c.pix
}
pub fn readout(m: &Meter, i: usize, opt: &Options) -> String {
    let s = m.display(i, opt);
    if opt.extra.short {
        s.replace("/s", "").replace(" ", "")
    } else {
        s
    }
}
fn extras_width(o: Options) -> f32 {
    (if o.extra.graph > 0 { 78. } else { 0. })
        + (if o.extra.gpu || o.extra.cycle {
            110.
        } else {
            0.
        })
        + (if o.extra.wifi { 172. } else { 0. })
        + (if o.extra.ping { 58. } else { 0. })
}
fn extras(c: &mut Canvas, mut x: f32, h: f32, m: &Meter, o: Options, fg: u32) {
    let cfg = o.extra;
    if cfg.graph != 0 {
        let alpha = (cfg.graph_alpha * 255 / 100) as u8;
        for i in 0..2 {
            let split = cfg.graph == 3;
            let top = if split { i as f32 * h / 2. } else { 0. };
            let height = if split { h / 2. } else { h };
            let max = if cfg.scale > 0 {
                cfg.scale as f64 * 125000.
            } else {
                m.history
                    .iter()
                    .map(|s| if split { s[i] } else { s[0].max(s[1]) })
                    .fold(1., f64::max)
            };
            let mut points = vec![];
            for (j, p) in m.history.iter().enumerate() {
                let v = if cfg.graph == 1 {
                    let start = j.saturating_sub(3);
                    (start..=j).map(|k| m.history[k][i]).sum::<f64>() / (j - start + 1) as f64
                } else {
                    p[i]
                };
                points.push((
                    x + 72. - (m.history.len() - 1 - j) as f32 * 1.12,
                    top + height - 2. - (height - 4.) * (v / max).min(1.) as f32,
                ));
            }
            if points.len() > 1 {
                c.line(&points, 1.3, o.colors[i], alpha);
            }
        }
        x += 78.;
    }
    if cfg.gpu || cfg.cycle {
        let load = m.gpu[0]
            .map(|v| format!("{v}%"))
            .unwrap_or_else(|| "—".into());
        let ram = m.gpu[1]
            .map(|v| format!("{:.1} GiB", v as f64 / 1024.))
            .unwrap_or_else(|| "—".into());
        c.label(
            x + 55.,
            h / 2.,
            106.,
            &format!("GPU {load}  {ram}"),
            10.,
            1,
            fg,
            1,
        );
        x += 110.;
    }
    let width =
        m.added_width as f32 + if cfg.wifi { 172. } else { 0. } + if cfg.ping { 58. } else { 0. };
    if width > 0. {
        c.label(
            x + width / 2.,
            h / 2.,
            width - 9.,
            if m.badges.is_empty() {
                "—"
            } else {
                &m.badges
            },
            11.,
            1,
            fg,
            1,
        );
    }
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
            let at = |x: f32| if lang == 7 { W as f32 - x } else { x };
            for i in 0..17usize {
                v.page = i.min(9);
                v.settings = i >= 10;
                let mut ui = Interaction {
                    pref_page: i.saturating_sub(10).min(3),
                    ..Interaction::default()
                };
                ui.desk.section = i.saturating_sub(13);
                ui.desk.period_dates(m.day);
                ui.hits = render(&v, &ui, W as u32, H as u32).hits;
                if matches!(i, 0 | 4 | 5) {
                    assert_eq!(ui.at((at(797.), 85.)), SPAN + 3);
                }
                if i == 6 {
                    assert_eq!(ui.at((at(782.), 570.)), 268);
                }
                if i == 13 {
                    assert_eq!(ui.at((at(316.), 160.)), 301);
                }
                assert_eq!(ui.at((at(833.), 32.)), CLOSE);
                assert_eq!(ui.at((at(70.), 94.)), NAV);
                if i == 10 {
                    assert_eq!(ui.at((at(808.), 481.)), UPLOAD_FIRST);
                    assert_eq!(ui.at((at(300.), 481.)), UPLOAD_FIRST);
                }
                if v.settings {
                    assert_eq!(ui.at((at(818.), 562.)), APPLY);
                }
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

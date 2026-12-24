use super::*;
use std::collections::VecDeque;
pub const NAV: u16 = 200;
pub const PREF: u16 = 220;
pub const SECTION: u16 = 230;
pub const SPAN: u16 = 240;
pub const RUN: u16 = 250;
pub const JSON: u16 = 251;
pub const CLEAR: u16 = 252;
pub const REFRESH: u16 = 253;
pub const PAUSE: u16 = 254;
pub const CHECK: u16 = 255;
pub const AUTO: u16 = 256;

#[derive(Default)]
pub struct Desk {
    pub hub: crate::center::Center,
    pub history: VecDeque<[f64; 6]>,
    pub history_key: i64,
    pub picker: u16,
    pub samples: VecDeque<[f64; 6]>,
    pub processes: Vec<(String, f64, u64, Option<f64>)>,
    pub span: usize,
    pub section: usize,
    pub screens: usize,
    pub lines: Vec<String>,
    pub offset: usize,
    pub ping: Option<u32>,
    pub thermal: String,
    pub solar: bool,
    pub first: u32,
    pub period: u32,
    pub dates: [String; 2],
    pub days: crate::calendar::Days,
    pub editing: u16,
    pub buffer: String,
    pub error: bool,
    pub running: bool,
    pub selected: bool,
}
impl Model<'_> {
    fn l<'b>(&self, en: &'b str, fa: &'b str) -> &'b str {
        if self.opt.lang == 7 {
            fa
        } else {
            en
        }
    }
}
const BLUE: u32 = 0x68baff;
const GOLD: u32 = 0xffbc75;
const PALETTE: [u32; 4] = [BLUE, LILAC, MINT, GOLD];
const PAGES: [&str; 12] = [
    "overview", "reports", "timer", "tcp", "nettab", "hardware", "dates", "inspect", "hosts",
    "live", "center", "events",
];
const PREFS: [&str; 4] = ["appearance", "general", "network", "advanced"];
impl Canvas {
    pub(super) fn studio(&mut self, v: &Model, u: &Interaction) {
        let d = &u.desk;
        let fold = d.hub.collapsed;
        let sidebar = if fold { 56. } else { 192. };
        self.rect([0., 0., sidebar, 620.], 0., 0x141a26, 255);
        self.line(&[(sidebar - 0.5, 0.), (sidebar - 0.5, 620.)], 1., EDGE, 255);
        self.hit(DRAG, [0., 0., 192., 61.]);
        if fold {
            self.control(499, "next", 29., 33., false);
        } else {
            self.logo(18., 15., 32.);
            self.text(59., 31., 93., "Navaa", 21., true, FG, 0);
            self.control(499, "prev", 169., 33., false);
            for (y, name) in [(65., "monitor"), (217., "historytab"), (398., "settings")] {
                self.text(20., y, 150., v.t(name), 11.5, true, DIM, 0);
            }
        }
        for (id, y, icon) in [
            (200, 92., "live"),
            (204, 128., "tcp"),
            (205, 160., "cpu"),
            (210, 193., "peak"),
            (201, 241., "reports"),
            (206, 277., "today"),
            (203, 313., "tcp"),
            (202, 349., "timer"),
            (221, 425., "settings"),
            (220, 461., "appearance"),
            (222, 497., "peak"),
            (223, 533., "general"),
        ] {
            let (key, on) = if id < PREF {
                let i = (id - NAV) as usize;
                (
                    PAGES[i],
                    !v.settings && (v.page == i || matches!((v.page, i), (7, 4) | (8, 3) | (9, 0))),
                )
            } else {
                let i = (id - PREF) as usize;
                (PREFS[i], v.settings && i == u.pref_page)
            };
            let b = if fold {
                [8., y - 16., 42., 33.]
            } else {
                [11., y - 16., 170., 33.]
            };
            let hot = self.hit(id, b);
            if hot || on {
                self.rect(b, 9., if on { 0x203940 } else { SURF }, 255);
            }
            if on {
                self.rect([11., y - 9., 3., 18.], 1.5, MINT, 255);
            }
            let col = if on {
                MINT
            } else if hot {
                FG
            } else {
                0xbec8da
            };
            self.icon(icon, 31., y, 17., col);
            if !fold {
                self.text(49., y, 122., v.t(key), 13., on, col, 0);
            }
        }
        if fold {
            self.control(PAUSE, "stop", 28., 584., false);
        } else {
            self.btn(
                PAUSE,
                [12., 568., 168., 35.],
                if v.meter.paused { "start" } else { "stop" },
                v.t(if v.meter.paused { "continue" } else { "hold" }),
                false,
            );
        }
        self.dx = sidebar;
        self.cursor.0 -= sidebar;
        self.hit(DRAG, [0., 0., 680., 64.]);
        let title = if v.settings {
            PREFS[u.pref_page.min(3)]
        } else {
            PAGES[v.page.min(11)]
        };
        self.text(25., 33., 245., v.t(title), 21., true, FG, 0);
        self.dot(
            288.,
            33.,
            3.5,
            if v.meter.paused {
                GOLD
            } else if v.meter.active.is_empty() {
                DIM
            } else {
                MINT
            },
            255,
        );
        let name = v.names();
        self.text(
            299.,
            33.,
            126.,
            if v.meter.paused { v.t("hold") } else { &name },
            12.,
            false,
            SUB,
            0,
        );
        if !v.settings {
            self.control(TOOLS, "more", 490., 33., false);
            self.control(PIN, "pin", 534., 33., v.opt.pin);
        }
        self.control(MIN, "min", 600., 33., false);
        self.control(CLOSE, "close", 641., 33., false);
        if v.settings {
            if u.pref_page == 3 {
                self.advanced_panel(v, u)
            } else {
                self.card(24., 69., 632., 49.);
                for (k, i) in v.opt.order().into_iter().enumerate() {
                    let x = 46. + k as f32 * 174.;
                    self.icon(["down", "up"][i], x, 94., 17., v.opt.colors[i]);
                    self.text(
                        x + 16.,
                        94.,
                        138.,
                        &v.meter.display(i, &v.opt),
                        14.,
                        true,
                        v.opt.colors[i],
                        0,
                    );
                }
                self.text(
                    632.,
                    94.,
                    218.,
                    v.l("Taskbar preview", "پیش‌نمایش تسک‌بار"),
                    12.,
                    false,
                    SUB,
                    2,
                );
                self.settings(v, u);
            }
        } else {
            match v.page {
                0 | 4 | 5 => self.monitor_view(v, d),
                10 => self.hub(v, d),
                6 => self.date_panel(v, d),
                7 | 8 | 11 => self.info_view(v, d),
                _ => {
                    let action = match v.page {
                        1 => DATES,
                        3 => NAV + 8,
                        9 => NAV,
                        _ => NAV + 4,
                    };
                    let key = match v.page {
                        1 => "dates",
                        3 => "hosts",
                        9 => "overview",
                        _ => "nettab",
                    };
                    self.btn(action, [24., 77., 210., 36.], "next", v.t(key), false);
                    self.btn(CSV, [512., 77., 144., 36.], "export", v.t("export"), false);
                    match v.page {
                        1 => self.reports(v),
                        2 => self.timer(v),
                        3 => self.tcp(v),
                        _ => self.live(v),
                    }
                    if v.page != 3 {
                        self.btn(
                            NAV + 7,
                            [24., 548., 220., 38.],
                            "peak",
                            v.t("inspect"),
                            false,
                        );
                        self.btn(
                            NAV + 5,
                            [466., 548., 190., 38.],
                            "cpu",
                            v.t("hardware"),
                            false,
                        );
                    }
                }
            }
        }
        self.btn(500, [415., 16., 58., 33.], "", "Ctrl+F", false);
        if d.hub.finding {
            self.hit(BLOCK, [-192., 0., 872., 620.]);
            self.rect([-192., 0., 872., 620.], 0., 0x000411, 175);
            self.card(58., 74., 562., 466.);
            self.text(
                80.,
                107.,
                505.,
                v.l(
                    "Find settings    ·    Esc to close",
                    "جستجوی تنظیمات    ·    خروج با Esc",
                ),
                16.,
                true,
                MINT,
                0,
            );
            self.rect([79., 133., 519., 42.], 8., EDGE, 255);
            self.hit(501, [79., 133., 519., 42.]);
            self.text(
                95.,
                154.,
                480.,
                &format!("{} ▏", d.hub.query),
                15.,
                true,
                FG,
                0,
            );
            let results = crate::center::search(&d.hub.query);
            if results.is_empty() {
                self.text(
                    340.,
                    220.,
                    460.,
                    v.l("No matches", "موردی پیدا نشد"),
                    15.,
                    false,
                    SUB,
                    1,
                );
            }
            for (i, k) in results.into_iter().enumerate() {
                let (en, fa) = crate::center::SEARCH[k];
                self.btn(
                    510 + k as u16,
                    [79., 188. + i as f32 * 48., 519., 42.],
                    "next",
                    v.l(en, fa),
                    i == 0,
                );
            }
        } else if d.picker != 0 {
            self.options_list(v, d);
        }
        self.dx = 0.;
        self.cursor = u.cursor;
    }
    fn options_list(&mut self, v: &Model, d: &Desk) {
        let id = d.picker;
        let Some(hit) = self.hits.iter().find(|h| h.id == id).copied() else {
            return;
        };
        let labels: Vec<&str> = match id {
            262 => {
                if v.opt.lang == 7 {
                    vec![
                        "دوشنبه",
                        "سه‌شنبه",
                        "چهارشنبه",
                        "پنجشنبه",
                        "جمعه",
                        "شنبه",
                        "یکشنبه",
                    ]
                } else {
                    vec![
                        "Monday",
                        "Tuesday",
                        "Wednesday",
                        "Thursday",
                        "Friday",
                        "Saturday",
                        "Sunday",
                    ]
                }
            }
            263 => vec![
                v.t("today"),
                v.l("This week", "این هفته"),
                v.l("This month", "این ماه"),
                v.l("Previous month", "ماه قبل"),
                v.l("This year", "امسال"),
                v.l("Last 30 days", "۳۰ روز اخیر"),
                v.l("Custom", "دلخواه"),
            ],
            301 => vec![
                v.t("off"),
                v.l("Trend", "هموار"),
                v.l("Detailed", "دقیق"),
                v.l("Split", "جداگانه"),
            ],
            302 => vec!["↓ ↑", "▼ ▲", "▽ △", "▾ ▴", "▿ ▵", "⇊ ⇈"],
            308 => vec!["-4", "-3", "-2", "-1", "0", "+1", "+2", "+3", "+4"],
            _ => vec![
                if id == 307 {
                    v.t("tools")
                } else {
                    v.l("Single click", "تک‌کلیک")
                },
                v.t("dashboard"),
                v.t("settings"),
                v.t("hold"),
                v.t("off"),
            ],
        };
        let o = v.opt.extra;
        let chosen = match id {
            262 => d.first,
            263 => d.period,
            301 => o.graph,
            302 => o.arrows,
            308 => (o.gap + 4) as u32,
            307 => o.middle,
            _ => o.dbl,
        };
        let [l, t, w, h] = hit.b;
        let x = l - self.dx;
        let height = 12. + labels.len() as f32 * 34.;
        let y = (t + h + 3.).min(606. - height);
        self.hit(BLOCK, [-192., 0., 872., 620.]);
        self.rect([-192., 0., 872., 620.], 0., 0x000411, 110);
        self.card(x, y, w, height);
        for (i, val) in labels.iter().enumerate() {
            let b = [x + 6., y + 6. + i as f32 * 34., w - 12., 33.];
            let hot = self.hit(600 + i as u16, b);
            if hot || i == chosen as usize {
                self.rect(b, 8., if hot { EDGE } else { 0x23413f }, 255);
            }
            self.text(
                x + 16.,
                b[1] + 16.,
                w - 32.,
                val,
                14.,
                true,
                if chosen as usize == i { MINT } else { FG },
                0,
            );
        }
    }
    fn tabs(&mut self, items: &[&str], current: usize, id: u16, y: f32) {
        let w = 624. / items.len() as f32;
        self.rect([24., y, 632., 42.], 12., 0x191f2c, 255);
        for (i, label) in items.iter().enumerate() {
            let x = 28. + i as f32 * w;
            let b = [x, y + 4., w - 1., 34.];
            let on = i == current;
            let hot = self.hit(id + i as u16, b);
            if on || hot {
                self.rect(b, 9., if on { 0x23413f } else { EDGE }, 255);
            }
            self.text(
                x + w / 2.,
                y + 21.,
                w - 12.,
                label,
                13.,
                true,
                if on { MINT } else { SUB },
                1,
            );
        }
    }
    fn graph(&mut self, d: &Desk, idx: usize, area: [f32; 4], max: f64, col: u32) {
        let [x, y, w, h] = area;
        let n = [60, 300, 1200, 1440][d.span].min(d.series().len());
        if n == 0 {
            return;
        }
        let mut pts = vec![];
        for (i, p) in d.series().iter().skip(d.series().len() - n).enumerate() {
            let val = p[idx];
            if !val.is_finite() {
                if pts.len() == 1 {
                    let (a, b) = pts[0];
                    self.dot(a, b, 1.8, col, 255);
                }
                if pts.len() > 1 {
                    self.line(&pts, 1.8, col, 240)
                }
                pts.clear();
                continue;
            }
            let xx = x + w * (i + 1) as f32 / n as f32;
            let yy = y + h - h * (val / max.max(1.)).clamp(0., 1.) as f32;
            pts.push((xx, yy));
            if i + 1 == n {
                self.dot(xx, yy, 2.6, col, 255);
            }
        }
        if pts.len() > 1 {
            self.line(&pts, 1.8, col, 245);
        }
    }
    fn grid(&mut self, y: f32, h: f32) {
        for j in 0..=3 {
            let t = y + h * j as f32 / 3.;
            self.line(&[(44., t), (636., t)], 1., EDGE, 205);
        }
    }
    fn health(&mut self, v: &Model, d: &Desk, y: f32) {
        for (i, title) in ["CPU", "GPU", "RAM", "VRAM"].iter().enumerate() {
            let x = 24. + 160. * i as f32;
            self.card(x, y, 152., 94.);
            let val = [v.cpu, v.meter.gpu[0], v.ram, v.meter.gpu[1]][i];
            self.dot(x + 16., y + 19., 3., PALETTE[i], 255);
            self.text(x + 26., y + 19., 108., title, 12., true, SUB, 0);
            let label = val
                .map(|a| {
                    if i == 3 {
                        format!("{a} MiB")
                    } else {
                        format!("{a}%")
                    }
                })
                .unwrap_or("—".into());
            self.text(x + 14., y + 46., 126., &label, 19., true, FG, 0);
            self.graph(
                d,
                i + 2,
                [x + 12., y + 65., 126., 18.],
                if i == 3 {
                    d.series().iter().map(|p| p[5]).fold(1., f64::max)
                } else {
                    100.
                },
                PALETTE[i],
            );
        }
    }
    fn ranking(&mut self, v: &Model, x: f32, y: f32, w: f32, count: usize) {
        self.text(x, y, w - 100., v.t("tcp"), 14., true, FG, 0);
        self.btn(
            NAV + 3,
            [x + w - 82., y - 14., 82., 28.],
            "next",
            &v.tcp.len().to_string(),
            false,
        );
        if v.tcp.is_empty() {
            self.text(x, y + 53., w, "—", 16., false, DIM, 1);
        }
        for (i, (name, _, n)) in v.tcp.iter().take(count).enumerate() {
            let row = y + 34. + i as f32 * 24.;
            self.text(x, row, w * 0.48, name, 12., false, FG, 0);
            self.rect([x + w * 0.50, row - 2.5, w * 0.35, 5.], 3., EDGE, 255);
            self.rect(
                [
                    x + w * 0.50,
                    row - 2.5,
                    w * 0.35 * (*n as f32 / v.tcp[0].2.max(1) as f32).min(1.),
                    5.,
                ],
                3.,
                BLUE,
                255,
            );
            self.text(x + w, row, 44., &n.to_string(), 12., true, SUB, 2);
        }
    }
    fn monitor_view(&mut self, v: &Model, d: &Desk) {
        let m = v.meter;
        self.tabs(
            &[
                v.l("60 samples", "۶۰ نمونه"),
                v.l("300 samples", "۳۰۰ نمونه"),
                v.l("1,200 samples", "۱۲۰۰ نمونه"),
                v.l("24 hours", "۲۴ ساعت"),
            ],
            d.span,
            SPAN,
            64.,
        );
        let n = [60, 300, 1200, 1440][d.span];
        let peak = |idx: usize| {
            d.series()
                .iter()
                .rev()
                .take(n)
                .map(|p| p[idx])
                .fold(1., f64::max)
        };
        if v.page == 5 {
            self.health(v, d, 118.);
            self.card(24., 224., 632., 172.);
            for (i, key) in ["CPU", "GPU", "RAM"].iter().enumerate() {
                self.text(
                    43. + i as f32 * 64.,
                    246.,
                    56.,
                    key,
                    12.,
                    true,
                    PALETTE[i],
                    0,
                );
            }
            self.text(
                635.,
                246.,
                354.,
                if d.thermal.is_empty() {
                    "0 - 100%"
                } else {
                    &d.thermal
                },
                12.,
                false,
                SUB,
                2,
            );
            self.grid(269., 105.);
            for i in 0..3 {
                self.graph(d, i + 2, [44., 269., 590., 105.], 100., PALETTE[i]);
            }
            self.card(24., 408., 632., 191.);
            for (x, t) in [
                (43., v.l("Process", "فرایند")),
                (344., "CPU"),
                (448., "RAM"),
                (568., "GPU"),
            ] {
                self.text(x, 431., 123., t, 12., true, SUB, 0);
            }
            for (i, (name, cpu, mem, gpu)) in
                d.processes.iter().skip(d.offset * 5).take(5).enumerate()
            {
                let y = 458. + i as f32 * 24.;
                self.text(43., y, 185., name, 12., false, FG, 0);
                self.rect([235., y - 2., 89., 4.], 2., EDGE, 255);
                self.rect(
                    [235., y - 2., 0.89 * (*cpu as f32).min(100.), 4.],
                    2.,
                    BLUE,
                    255,
                );
                self.text(344., y, 94., &format!("{cpu:.1}%"), 12., true, BLUE, 0);
                self.text(
                    448.,
                    y,
                    110.,
                    &format!("{} MiB", mem / 1048576),
                    12.,
                    false,
                    FG,
                    0,
                );
                self.text(
                    568.,
                    y,
                    66.,
                    &gpu.map(|n| format!("{n:.1}%")).unwrap_or("—".into()),
                    12.,
                    false,
                    LILAC,
                    0,
                );
            }
            if d.processes.is_empty() {
                self.text(
                    340.,
                    505.,
                    560.,
                    v.l("Waiting for process counters", "در انتظار داده‌های فرایندها"),
                    14.,
                    false,
                    SUB,
                    1,
                );
            }
            self.pager(d, d.processes.len(), 5, 580.);
            return;
        }
        if v.page == 4 {
            for i in 0..2 {
                let y = 118. + i as f32 * 143.;
                self.card(24., y, 632., 133.);
                let c = v.opt.colors[i];
                self.icon(["down", "up"][i], 45., y + 24., 16., c);
                self.text(62., y + 24., 140., v.t(["down", "up"][i]), 14., true, c, 0);
                self.text(208., y + 24., 190., &m.display(i, &v.opt), 16., true, FG, 0);
                self.text(
                    635.,
                    y + 24.,
                    224.,
                    &format!("{}  {}", v.t("peak"), speed(peak(i), v.opt.units)),
                    12.,
                    false,
                    SUB,
                    2,
                );
                self.grid(y + 44., 54.);
                let count = d.series().len().min(n);
                let seconds = if d.span == 3 {
                    86400
                } else {
                    count.saturating_sub(1) * v.opt.interval as usize / 1000
                };
                for j in 0..5 {
                    let ago = seconds * (4 - j) / 4;
                    let t = if ago == 0 {
                        v.l("Now", "اکنون").to_string()
                    } else if ago >= 3600 {
                        format!("-{}h {:02}m", ago / 3600, (ago / 60) % 60)
                    } else {
                        format!("-{}:{:02}", ago / 60, ago % 60)
                    };
                    self.text(
                        64. + j as f32 * 138.,
                        y + 116.,
                        87.,
                        &t,
                        10.5,
                        false,
                        DIM,
                        1,
                    );
                }
                self.graph(d, i, [44., y + 44., 590., 54.], peak(i), c);
            }
            self.card(24., 406., 632., 145.);
            self.ranking(v, 44., 431., 592., 4);
            self.btn(
                NAV + 7,
                [24., 562., 236., 37.],
                "peak",
                v.t("inspect"),
                false,
            );
            self.btn(
                PREF + 2,
                [430., 562., 226., 37.],
                "settings",
                v.t("network"),
                false,
            );
            return;
        }
        self.card(24., 118., 632., 183.);
        for i in 0..2 {
            let x = 44. + i as f32 * 204.;
            let c = v.opt.colors[i];
            self.icon(["down", "up"][i], x + 7., 140., 17., c);
            self.text(x + 22., 140., 164., v.t(["down", "up"][i]), 13., true, c, 0);
            self.text(x, 169., 193., &m.display(i, &v.opt), 23., true, FG, 0);
        }
        self.btn(
            NAV + 7,
            [463., 133., 173., 32.],
            "peak",
            &d.ping
                .map(|a| format!("{a} ms"))
                .unwrap_or_else(|| v.t("inspect").into()),
            false,
        );
        self.grid(199., 65.);
        for i in 0..2 {
            self.graph(
                d,
                i,
                [44., 199., 590., 65.],
                peak(0).max(peak(1)),
                v.opt.colors[i],
            );
        }
        self.text(44., 283., 105., v.t("session"), 12., false, SUB, 0);
        for i in 0..2 {
            let x = 160. + i as f32 * 144.;
            self.icon(["down", "up"][i], x, 283., 14., v.opt.colors[i]);
            self.text(
                x + 16.,
                283.,
                115.,
                &volume(m.session[i]),
                12.,
                true,
                SUB,
                0,
            );
        }
        self.btn(NAV + 9, [506., 271., 131., 24.], "live", v.t("live"), false);
        self.health(v, d, 313.);
        self.card(24., 419., 301., 180.);
        self.card(337., 419., 319., 180.);
        self.text(43., 445., 220., v.t("reports"), 14., true, FG, 0);
        for (i, (key, n)) in [
            ("today", m.total()),
            ("week", m.period(true).into_iter().sum()),
            ("month", m.monthly_total()),
        ]
        .iter()
        .enumerate()
        {
            let y = 478. + i as f32 * 25.;
            self.text(44., y, 130., v.t(key), 13., false, SUB, 0);
            self.text(303., y, 128., &volume(*n), 13., true, FG, 2);
        }
        self.btn(
            NAV + 6,
            [41., 552., 266., 31.],
            "today",
            v.t("dates"),
            false,
        );
        self.ranking(v, 355., 445., 280., 5);
    }
    fn pager(&mut self, d: &Desk, n: usize, size: usize, y: f32) {
        self.control(PREV, "prev", 269., y, false);
        self.control(NEXT, "next", 411., y, false);
        self.text(
            340.,
            y,
            95.,
            &format!("{} / {}", d.offset + 1, n.div_ceil(size).max(1)),
            12.,
            true,
            SUB,
            1,
        );
    }
    fn field(
        &mut self,
        id: u16,
        b: [f32; 4],
        label: &str,
        value: &str,
        d: &Desk,
        toggle: Option<bool>,
    ) {
        let [x, y, w, h] = b;
        let hot = self.hit(id, b);
        let typing = d.editing == id;
        self.rect(b, 10., if hot || typing { 0x262f41 } else { SURF }, 255);
        if typing {
            self.stroke(
                &rr(x, y, w, h, 10.),
                1.,
                if d.error { GOLD } else { MINT },
                255,
            );
        }
        let mid = y + h / 2.;
        if let Some(on) = toggle {
            self.text(x + 13., mid, w - 69., label, 13., true, FG, 0);
            self.rect(
                [x + w - 50., mid - 10., 38., 20.],
                10.,
                if on { MINT } else { 0x44516b },
                255,
            );
            self.dot(
                x + w - if on { 22. } else { 40. },
                mid,
                7.,
                if on { BG } else { FG },
                255,
            );
        } else {
            self.text(x + 12., mid - 11., w - 23., label, 11.5, false, SUB, 0);
            let text = if typing {
                format!("{}|", d.buffer)
            } else {
                value.into()
            };
            self.text(
                x + 12.,
                mid + 10.,
                w - 41.,
                &text,
                14.,
                true,
                if typing && d.error { GOLD } else { FG },
                0,
            );
            if id == 316 || id == 318 {
                self.dot(
                    x + w - 24.,
                    mid,
                    9.,
                    u32::from_str_radix(value.trim_start_matches('#'), 16).unwrap_or(MINT),
                    255,
                )
            } else {
                self.icon(
                    if typing { "check" } else { "next" },
                    x + w - 20.,
                    mid,
                    14.,
                    DIM,
                )
            }
        }
    }
    fn advanced_panel(&mut self, v: &Model, u: &Interaction) {
        let d = &u.desk;
        let x = v.opt.extra;
        self.tabs(
            &[
                v.l("Widget", "نمایشگر"),
                v.l("Placement", "موقعیت"),
                v.l("Sensors", "حسگرها"),
                v.l("Speed & usage", "سرعت و مصرف"),
            ],
            d.section,
            SECTION,
            70.,
        );
        let list: &[u16] = match d.section {
            0 => &[301, 302, 303, 304, 306, 308, 310, 311],
            1 => &[305, 307, 328, 309, 324, 325],
            2 => &[312, 313, 314, 321, 322, 323, 326, 327],
            _ => &[315, 320, 317, 319, 316, 318, 256, 255],
        };
        for (i, &id) in list.iter().enumerate() {
            let (en, fa) = match id {
                301 => ("Mini graph", "نمودار کوچک"),
                302 => ("Arrow style", "شکل پیکان"),
                303 => (
                    "Graph limit · Mbps (0 = Auto)",
                    "سقف نمودار؛ صفر یعنی خودکار",
                ),
                304 => ("Graph opacity %", "وضوح نمودار ٪"),
                305 => ("Display", "مانیتور"),
                306 => ("Widget opacity %", "وضوح نمایشگر ٪"),
                307 => ("Middle click", "کلیک وسط"),
                308 => ("Row spacing · px", "فاصلهٔ سطرها"),
                309 => ("Free movement", "حرکت آزاد"),
                310 => ("Short units", "واحد کوتاه"),
                311 => ("Fixed units", "واحد ثابت"),
                312 => ("GPU + VRAM", "گرافیک و حافظهٔ گرافیکی"),
                313 => ("Wi-Fi name & signal", "نام و قدرت وای‌فای"),
                314 => ("Rotate CPU and GPU", "چرخش پردازنده و گرافیک"),
                315 => ("Color by speed", "رنگ بر اساس سرعت"),
                316 => ("Medium color", "رنگ سرعت متوسط"),
                317 => ("Medium · MB/s", "حد متوسط بر حسب مگابایت"),
                318 => ("High color", "رنگ سرعت زیاد"),
                319 => ("High · MB/s", "حد زیاد بر حسب مگابایت"),
                320 => ("Billing day · 1–31", "روز شروع دوره از ۱ تا ۳۱"),
                321 => ("Ping every 3 seconds", "پینگ هر سه ثانیه"),
                322 => ("Custom destination", "مقصد دلخواه"),
                323 => ("IPv4", "نشانی مقصد"),
                324 => ("All displays", "تمام مانیتورها"),
                325 => ("Show details on hover", "جزئیات هنگام مکث نشانگر"),
                326 => ("LibreHardwareMonitor", "حسگرهای محلی"),
                327 => ("Fahrenheit", "فارنهایت"),
                328 => ("Double click", "دوبار کلیک"),
                256 => ("Automatic updates", "به‌روزرسانی خودکار"),
                _ => ("Check for updates", "بررسی به‌روزرسانی"),
            };
            let toggle = match id {
                309 => Some(x.free),
                310 => Some(x.short),
                311 => Some(x.fixed),
                312 => Some(x.gpu),
                313 => Some(x.wifi),
                314 => Some(x.cycle),
                315 => Some(x.level),
                321 => Some(x.ping),
                322 => Some(x.public),
                324 => Some(x.mirror),
                325 => Some(x.hover),
                326 => Some(x.thermal),
                327 => Some(x.fahrenheit),
                256 => Some(x.auto_update),
                _ => None,
            };
            let val = match id {
                301 => [
                    v.t("off"),
                    v.l("Trend", "هموار"),
                    v.l("Detailed", "دقیق"),
                    v.l("Split", "جداگانه"),
                ][x.graph as usize]
                    .into(),
                302 => ["↓ ↑", "▼ ▲", "▽ △", "▾ ▴", "▿ ▵", "⇊ ⇈"][x.arrows as usize].into(),
                305 => format!("{} / {}", x.screen + 1, d.screens.max(1)),
                307 | 328 => {
                    let n = if id == 307 { x.middle } else { x.dbl };
                    [
                        if id == 307 {
                            v.t("tools")
                        } else {
                            v.l("Single click", "تک‌کلیک")
                        },
                        v.t("dashboard"),
                        v.t("settings"),
                        v.t("hold"),
                        v.t("off"),
                    ][n as usize]
                        .into()
                }
                308 => x.gap.to_string(),
                316 => format!("#{:06X}", x.medium_color),
                318 => format!("#{:06X}", x.high_color),
                255 => crate::release::CURRENT.into(),
                _ => number(id, x),
            };
            self.field(
                id,
                [
                    24. + (i % 2) as f32 * 321.,
                    133. + (i / 2) as f32 * 81.,
                    311.,
                    68.,
                ],
                v.l(en, fa),
                &val,
                d,
                toggle,
            );
        }
        self.text(
            339.,
            493.,
            610.,
            if d.error {
                v.l(
                    "Check the value and speed thresholds",
                    "مقدار یا آستانه‌های سرعت را اصلاح کنید",
                )
            } else if d.section == 2 {
                "LibreHardwareMonitor   ·   127.0.0.1:8085"
            } else {
                v.l(
                    "Click to switch options. Type numbers and press Enter.",
                    "برای تغییر گزینه کلیک کنید. عدد را بنویسید و اینتر بزنید.",
                )
            },
            13.,
            false,
            if d.error { GOLD } else { SUB },
            1,
        );
        self.btn(CANCEL, [378., 540., 128., 38.], "", v.t("cancel"), false);
        self.btn(APPLY, [518., 540., 138., 38.], "check", v.t("save"), true);
    }
    fn date_panel(&mut self, v: &Model, d: &Desk) {
        self.tabs(
            &[v.l("Gregorian", "میلادی"), v.l("Solar Hijri", "هجری شمسی")],
            d.solar as usize,
            260,
            67.,
        );
        let weekdays = if v.opt.lang == 7 {
            [
                "دوشنبه",
                "سه‌شنبه",
                "چهارشنبه",
                "پنجشنبه",
                "جمعه",
                "شنبه",
                "یکشنبه",
            ]
        } else {
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday",
            ]
        };
        let periods = [
            v.t("today"),
            v.l("This week", "این هفته"),
            v.l("This month", "این ماه"),
            v.l("Previous month", "ماه قبل"),
            v.l("This year", "امسال"),
            v.l("Last 30 days", "۳۰ روز اخیر"),
            v.l("Custom", "دلخواه"),
        ];
        for (i, (key, val)) in [
            (v.l("Week starts", "شروع هفته"), weekdays[d.first as usize]),
            (v.l("Period", "دوره"), periods[d.period as usize]),
            (v.l("From", "از تاریخ"), d.dates[0].as_str()),
            (v.l("Through", "تا تاریخ"), d.dates[1].as_str()),
        ]
        .into_iter()
        .enumerate()
        {
            self.field(
                262 + i as u16,
                [24. + i as f32 * 160., 121., 152., 59.],
                key,
                val,
                d,
                None,
            );
        }
        let rows = d
            .bounds()
            .filter(|_| !d.error)
            .map(|(a, b)| d.days.range(a..=b).rev().collect::<Vec<_>>())
            .unwrap_or_default();
        let mut sum = [0u64; 2];
        for (_, p) in &rows {
            for i in 0..2 {
                sum[i] = sum[i].saturating_add(p[i]);
            }
        }
        let total = |p: [u64; 2]| p[0].saturating_add(p[1]);
        for (i, (key, n)) in [
            (v.t("down"), sum[0]),
            (v.t("up"), sum[1]),
            (v.l("Total", "مجموع"), total(sum)),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 24. + i as f32 * 214.;
            self.card(x, 193., 204., 75.);
            self.text(x + 15., 213., 175., key, 12., false, SUB, 0);
            self.text(
                x + 15.,
                243.,
                174.,
                &volume(n),
                19.,
                true,
                [MINT, LILAC, FG][i],
                0,
            );
        }
        self.card(24., 280., 632., 257.);
        for (i, key) in [
            v.l("Date", "تاریخ"),
            v.t("down"),
            v.t("up"),
            v.l("Total", "مجموع"),
        ]
        .iter()
        .enumerate()
        {
            self.text(45. + i as f32 * 155., 303., 136., key, 12., true, SUB, 0);
        }
        if rows.is_empty() {
            self.text(
                340.,
                397.,
                560.,
                if d.error || d.bounds().is_none() {
                    v.l(
                        "Check dates · YYYY/MM/DD",
                        "تاریخ‌ها را به ترتیب سال، ماه و روز بررسی کنید",
                    )
                } else {
                    v.l("No recorded days", "در این بازه داده‌ای ثبت نشده است")
                },
                14.,
                true,
                SUB,
                1,
            );
        }
        for (i, (&date, &p)) in rows.iter().skip(d.offset * 6).take(6).enumerate() {
            let y = 337. + i as f32 * 30.;
            self.line(&[(43., y - 15.), (635., y - 15.)], 1., EDGE, 175);
            for (j, s) in [
                crate::calendar::fmt(date, d.solar),
                volume(p[0]),
                volume(p[1]),
                volume(total(p)),
            ]
            .iter()
            .enumerate()
            {
                self.text(
                    45. + j as f32 * 155.,
                    y,
                    141.,
                    s,
                    13.,
                    false,
                    [FG, MINT, LILAC, FG][j],
                    0,
                );
            }
        }
        self.pager(d, rows.len(), 6, 511.);
        self.btn(
            266,
            [24., 553., 226., 40.],
            "check",
            v.l("Save calendar & week", "ذخیرهٔ تقویم و شروع هفته"),
            true,
        );
        self.btn(
            267,
            [263., 553., 189., 40.],
            "reset",
            v.l("Run report", "نمایش گزارش"),
            false,
        );
        self.btn(268, [466., 553., 190., 40.], "export", v.t("export"), false);
    }
    fn info_view(&mut self, v: &Model, d: &Desk) {
        self.btn(
            if v.page == 11 { 486 } else { REFRESH },
            [24., 74., 141., 36.],
            "reset",
            v.t("refresh"),
            false,
        );
        if v.page == 7 {
            self.btn(
                RUN,
                [175., 74., 164., 36.],
                "peak",
                if d.running {
                    "…"
                } else {
                    v.l("20 pings", "آزمون ۲۰ پینگ")
                },
                false,
            );
            self.btn(JSON, [350., 74., 154., 36.], "export", "JSON", false);
            self.btn(
                CLEAR,
                [515., 74., 141., 36.],
                "",
                v.l("Clear", "پاک کردن"),
                false,
            );
        }
        self.card(24., 125., 632., 472.);
        for (i, line) in d.lines.iter().skip(d.offset * 14).take(14).enumerate() {
            let y = 150. + i as f32 * 29.;
            self.text(
                44.,
                y,
                590.,
                line,
                13.,
                false,
                if i == 0 { MINT } else { FG },
                0,
            );
            self.line(&[(44., y + 14.), (636., y + 14.)], 1., EDGE, 150);
        }
        self.pager(d, d.lines.len(), 14, 570.);
    }
}
pub fn number(id: u16, x: Extra) -> String {
    match id {
        303 => x.scale,
        304 => x.graph_alpha,
        306 => x.opacity,
        317 => x.mid,
        319 => x.high,
        320 => x.billing,
        323 => return std::net::Ipv4Addr::from(x.target).to_string(),
        _ => return String::new(),
    }
    .to_string()
}
impl Desk {
    fn series(&self) -> &VecDeque<[f64; 6]> {
        if self.span == 3 {
            &self.history
        } else {
            &self.samples
        }
    }
    pub fn bounds(&self) -> Option<(u32, u32)> {
        let a = crate::calendar::parse(&self.dates[0], self.solar)?;
        let b = crate::calendar::parse(&self.dates[1], self.solar)?;
        (a <= b).then_some((a, b))
    }
    pub fn period_dates(&mut self, day: u32) {
        if self.period != 6 {
            let (a, b) = crate::calendar::preset(day, self.solar, self.first, self.period);
            self.dates = [a, b].map(|date| crate::calendar::fmt(date, self.solar));
        }
        self.offset = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inclusive_dates() {
        let mut panel = Desk {
            solar: true,
            first: 5,
            period: 1,
            ..Default::default()
        };
        panel.period_dates(20260322);
        assert_eq!(panel.bounds(), Some((20260321, 20260322)));
        panel.dates.swap(0, 1);
        assert_eq!(panel.bounds(), None);
    }
    #[test]
    fn center_navigation() {
        let m = Meter {
            day: 20261224,
            ..Default::default()
        };
        let mut v = Model {
            meter: &m,
            opt: Options::default(),
            cpu: Some(15),
            ram: Some(21),
            page: 10,
            tcp: &[],
            tcp_page: 0,
            settings: false,
            adapters: &[],
        };
        let mut u = Interaction::default();
        u.desk.hub.init(m.day, true);
        for folded in [false, true] {
            v.opt.lang = if folded { 7 } else { 0 };
            u.desk.hub.collapsed = folded;
            u.desk.hub.cfg.theme = usize::from(folded);
            for index in 0..10 {
                u.desk.hub.tab = index;
                u.hits = render(&v, &u, virtual_width(folded) as u32, H as u32).hits;
                for k in 0..10 {
                    let left = if folded { 56. } else { 192. };
                    let x = left + 60. + 62.4 * k as f32;
                    assert_eq!(
                        u.at((
                            if folded {
                                virtual_width(true) as f32 - x
                            } else {
                                x
                            },
                            86.
                        )),
                        410 + k
                    );
                }
            }
        }
    }
    #[test]
    fn range_menu_captures_hits() {
        let m = Meter {
            day: 20261223,
            ..Default::default()
        };
        let v = Model {
            meter: &m,
            opt: Options::default(),
            cpu: None,
            ram: None,
            page: 6,
            tcp: &[],
            tcp_page: 0,
            settings: false,
            adapters: &[],
        };
        let mut u = Interaction::default();
        u.desk.picker = 263;
        u.desk.period_dates(m.day);
        for scale in [1, 2] {
            u.hits = render(&v, &u, (W * scale) as u32, (H * scale) as u32).hits;
            assert_eq!(u.at((430., 209.)), 600);
            assert_eq!(u.at((48., 92.)), BLOCK);
        }
    }
}
impl Canvas {
    fn hub(&mut self, v: &Model, d: &Desk) {
        use crate::calendar::*;
        use crate::center::*;
        let h = &d.hub;
        let p = &h.cfg;
        let solar = v.opt.extra.solar;
        let today = v.meter.day;
        self.tabs(
            &[
                v.l("Plans", "بسته‌ها"),
                v.l("Usage", "مصرف"),
                v.l("Calendar", "تقویم"),
                v.l("Quality", "کیفیت"),
                v.l("Devices", "دستگاه"),
                v.l("Controls", "کنترل"),
                v.l("More", "بیشتر"),
                "Wi-Fi",
                v.l("Design", "طراحی"),
                v.l("Apps", "برنامه‌ها"),
            ],
            h.tab,
            410,
            66.,
        );
        if let Some((from, start)) = h.motion {
            let progress = (start.elapsed().as_secs_f32() / 0.18).min(1.);
            let x = h.tab as f32 + (from as f32 - h.tab as f32) * (1. - progress).powi(3);
            self.rect([44. + x * 62.4, 105., 30., 2.5], 1., MINT, 255);
        }
        let input = |c: &mut Self, id, x, y, w, label: &str| {
            c.field(id, [x, y, w, 57.], label, &h.field(id, solar), d, None)
        };
        let toggle = |c: &mut Self, i: u16, x, y, w, label: &str| {
            c.field(450 + i, [x, y, w, 44.], label, "", d, Some(p.on(1u32 << i)))
        };
        match h.tab {
            0 => {
                self.tabs(
                    &[
                        v.l("Plan 1", "بسته ۱"),
                        v.l("Plan 2", "بسته ۲"),
                        v.l("Plan 3", "بسته ۳"),
                    ],
                    p.slot,
                    470,
                    120.,
                );
                let plan = p.plan();
                let u = h.usage(today);
                let currency = v.l(
                    if p.rial { "IRR" } else { "Toman" },
                    if p.rial { "ریال" } else { "تومان" },
                );
                for (i, k) in [
                    v.l("Quota · GB", "حجم گیگابایت"),
                    currency,
                    v.l("From", "از تاریخ"),
                    v.l("Expiry", "تا تاریخ"),
                    v.l("Night starts", "ساعت شروع شب"),
                    v.l("Night ends", "ساعت پایان شب"),
                    v.l("Night rate %", "درصد تعرفه شب"),
                ]
                .iter()
                .enumerate()
                {
                    input(
                        self,
                        420 + i as u16,
                        24. + 160. * (i % 4) as f32,
                        175. + 68. * (i / 4) as f32,
                        152.,
                        k,
                    );
                }
                self.btn(473, [504., 243., 152., 57.], "reset", currency, false);
                self.card(24., 310., 632., 137.);
                let pct = u.charged as f32 / (plan.gb.max(1) as f32 * GB as f32);
                self.text(
                    45.,
                    342.,
                    300.,
                    v.l("Billable estimate", "مصرف برآوردی بسته"),
                    14.,
                    true,
                    SUB,
                    0,
                );
                self.text(
                    635.,
                    342.,
                    270.,
                    &format!("{} / {} GB", volume(u.charged), plan.gb),
                    16.,
                    true,
                    MINT,
                    2,
                );
                self.rect([45., 367., 590., 7.], 4., EDGE, 255);
                if plan.gb > 0 {
                    self.rect(
                        [45., 367., 590. * pct.min(1.), 7.],
                        4.,
                        if pct > 0.8 { GOLD } else { MINT },
                        255,
                    );
                }
                for (i, (label, value)) in [
                    (v.l("Remaining", "مانده"), volume(u.left)),
                    (v.l("Night traffic", "حجم شبانه"), volume(u.night)),
                    (
                        v.l("Days at current rate", "روز تا اتمام حجم"),
                        u.days.map(|n| n.to_string()).unwrap_or("—".into()),
                    ),
                    (
                        if p.prepaid[p.slot] {
                            v.l("Prepaid ↔", "ثابت ↔")
                        } else {
                            v.l("Pro rata ↔", "تناسبی ↔")
                        },
                        (if p.rial { u.cost } else { u.cost / 10 }).to_string(),
                    ),
                ]
                .iter()
                .enumerate()
                {
                    let x = 45. + i as f32 * 150.;
                    if i == 3 {
                        let rect = [x - 6., 380., 142., 59.];
                        let hot = self.hit(568, rect);
                        self.rect(rect, 8., if hot { EDGE } else { SURF }, 255);
                    }
                    self.text(
                        x,
                        394.,
                        138.,
                        label,
                        12.,
                        false,
                        if i == 3 { MINT } else { SUB },
                        0,
                    );
                    self.text(x, 423., 139., value, 16., true, FG, 0);
                }
                input(
                    self,
                    429,
                    24.,
                    455.,
                    150.,
                    v.l("Domestic %", "ضریب داخلی ٪"),
                );
                input(
                    self,
                    427,
                    182.,
                    455.,
                    150.,
                    v.l("Extra / GB", "هر گیگ اضافه"),
                );
                input(
                    self,
                    428,
                    340.,
                    455.,
                    150.,
                    v.l("Invoice total", "مبلغ قبض"),
                );
                let bill = p.bills[p.slot];
                let delta = (bill as i128 - u.cost as i128) / if p.rial { 1 } else { 10 };
                self.text(
                    577.,
                    472.,
                    144.,
                    v.l("Invoice − estimate", "اختلاف قبض"),
                    12.,
                    false,
                    SUB,
                    1,
                );
                self.text(
                    577.,
                    497.,
                    144.,
                    &if bill > 0 {
                        format!("{delta:+}")
                    } else {
                        "—".into()
                    },
                    15.,
                    true,
                    FG,
                    1,
                );
                self.text(
                    24.,
                    527.,
                    625.,
                    if today > plan.end {
                        v.l("Expired", "منقضی شده")
                    } else if today < plan.start {
                        v.l("Not started", "شروع نشده")
                    } else {
                        if h.apps.etw {
                            v.l(
                                "Domestic rate applies to observed matches only",
                                "ضریب داخلی فقط برای مقصدهای شناسایی‌شده اعمال می‌شود",
                            )
                        } else {
                            v.l(
                                "Start Apps monitoring for domestic accounting",
                                "برای ثبت مصرف داخلی، پایش برنامه‌ها را فعال کنید",
                            )
                        }
                    },
                    12.,
                    false,
                    DIM,
                    0,
                );
            }
            1 => {
                self.tabs(
                    &[
                        v.l("Day", "روز"),
                        v.l("Week", "هفته"),
                        v.l("Month", "ماه"),
                        v.l("Year", "سال"),
                    ],
                    h.group,
                    474,
                    118.,
                );
                let bars = h.grouped(solar, v.opt.extra.first);
                self.card(24., 171., 632., 147.);
                let peak = bars.iter().map(|p| p.1).max().unwrap_or(0).max(1);
                let w = 592. / bars.len().max(1) as f32;
                let mut title = volume(peak);
                for (i, (date, n)) in bars.iter().enumerate() {
                    let x = 44. + i as f32 * w;
                    let t = 86. * *n as f32 / peak as f32;
                    let hot = self.hit(800 + i as u16, [x, 207., w, 100.]);
                    if hot {
                        title = format!("{}   {}", fmt(*date, solar), volume(*n));
                    }
                    self.rect(
                        [x + 2., 303. - t, w.min(48.) - 4., t.max(1.)],
                        4.,
                        if hot { GOLD } else { MINT },
                        230,
                    );
                }
                self.text(44., 192., 355., &title, 13., true, FG, 0);
                self.text(
                    632.,
                    192.,
                    220.,
                    v.l("Recent periods", "دوره‌های اخیر"),
                    12.,
                    false,
                    SUB,
                    2,
                );
                for j in 0..2 {
                    let x = 24. + j as f32 * 320.;
                    let (a, b) = (h.ranges[j * 2], h.ranges[j * 2 + 1]);
                    for k in 0..2 {
                        input(
                            self,
                            430 + (j * 2 + k) as u16,
                            x + k as f32 * 160.,
                            331.,
                            151.,
                            if k == 0 {
                                v.l("From", "از")
                            } else {
                                v.l("Through", "تا")
                            },
                        );
                    }
                    let (sum, n, day, _) = h.totals(a, b);
                    self.card(x, 399., 311., 128.);
                    self.text(
                        x + 14.,
                        423.,
                        275.,
                        &format!("{}  /  {} {}", volume(sum), n, v.l("days", "روز")),
                        15.,
                        true,
                        if j == 0 { MINT } else { LILAC },
                        0,
                    );
                    let hour = h
                        .hours
                        .iter()
                        .filter(|(k, _)| *k / 100 >= a && *k / 100 <= b)
                        .max_by_key(|p| p.1);
                    for (i, (label, value)) in [
                        (
                            v.l("Avg / day", "میانگین روز"),
                            volume(sum / n.max(1) as u64),
                        ),
                        (
                            v.l("Peak day", "اوج روز"),
                            if n == 0 {
                                "—".into()
                            } else {
                                fmt(day, solar)
                            },
                        ),
                        (
                            v.l("Peak hour", "اوج ساعت"),
                            hour.map(|(k, _)| {
                                format!("{}  {:02}:00", fmt(k / 100, solar), k % 100)
                            })
                            .unwrap_or("—".into()),
                        ),
                    ]
                    .iter()
                    .enumerate()
                    {
                        let y = 453. + i as f32 * 25.;
                        self.text(x + 14., y, 107., label, 12., false, SUB, 0);
                        self.text(x + 295., y, 169., value, 12., true, FG, 2);
                    }
                }
            }
            2 => {
                let month = h.month.max(18010101);
                let end = next(month, 1, solar);
                let n = ordinal(end).saturating_sub(ordinal(month)).min(31);
                let offset = ordinal(month) - week(month, v.opt.extra.first);
                self.control(478, "prev", 65., 144., false);
                self.control(479, "next", 615., 144., false);
                self.text(340., 144., 300., &fmt(month, solar)[..7], 19., true, FG, 1);
                let peak = h
                    .days
                    .range(month..end)
                    .map(|(_, a)| a[0].saturating_add(a[1]))
                    .max()
                    .unwrap_or(0)
                    .max(1);
                for j in 0..7 {
                    let i = (j + v.opt.extra.first as usize) % 7;
                    self.text(
                        66. + j as f32 * 90.,
                        185.,
                        86.,
                        v.l(
                            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i],
                            ["دو", "سه", "چهار", "پنج", "جمعه", "شنبه", "یک"][i],
                        ),
                        12.,
                        false,
                        SUB,
                        1,
                    );
                }
                for j in 0..n {
                    let k = from_ord(ordinal(month) + j);
                    let i = (offset + j) as usize;
                    let x = 25. + (i % 7) as f32 * 90.;
                    let y = 202. + (i / 7) as f32 * 48.;
                    let b = [x, y, 84., 42.];
                    let hot = self.hit(700 + j as u16, b);
                    self.rect(b, 8., SURF, 255);
                    if let Some(a) = h.days.get(&k) {
                        self.rect(
                            b,
                            8.,
                            0x008f76,
                            40 + (180. * (a[0].saturating_add(a[1]) as f32 / peak as f32)) as u8,
                        );
                    }
                    if h.holidays.contains_key(&k) {
                        self.dot(x + 72., y + 9., 3., GOLD, 255);
                    }
                    if k == h.selected || hot {
                        self.stroke(&rr(x, y, 84., 42., 8.), 1.5, MINT, 255);
                    }
                    self.text(
                        x + 42.,
                        y + 21.,
                        80.,
                        &(j + 1).to_string(),
                        14.,
                        true,
                        FG,
                        1,
                    );
                }
                let a = h.days.get(&h.selected).copied().unwrap_or_default();
                self.text(
                    340.,
                    514.,
                    610.,
                    &format!(
                        "{}   {}      ↓ {}      ↑ {}",
                        fmt(h.selected, solar),
                        h.holidays
                            .get(&h.selected)
                            .map(String::as_str)
                            .unwrap_or(""),
                        volume(a[0]),
                        volume(a[1])
                    ),
                    15.,
                    true,
                    FG,
                    1,
                );
            }
            3 => {
                for i in 0..2 {
                    input(
                        self,
                        440 + i,
                        24. + i as f32 * 207.,
                        119.,
                        197.,
                        if i == 0 {
                            v.l("Domestic IPv4", "مقصد داخلی")
                        } else {
                            v.l("Global IPv4", "مقصد خارجی")
                        },
                    );
                }
                toggle(
                    self,
                    5,
                    438.,
                    125.,
                    218.,
                    v.l("Probe targets", "پایش مقصدها"),
                );
                for (i, q) in h.q.iter().enumerate() {
                    let y = 190. + i as f32 * 92.;
                    self.card(24., y, 632., 83.);
                    self.text(
                        39.,
                        y + 20.,
                        113.,
                        [
                            v.l("Router", "روتر"),
                            v.l("Domestic", "داخلی"),
                            v.l("Global", "خارجی"),
                        ][i],
                        13.,
                        true,
                        FG,
                        0,
                    );
                    if let Some([avg, jit, loss, score]) = q.summary() {
                        self.text(
                            38.,
                            y + 52.,
                            118.,
                            &format!("{score} / 100"),
                            17.,
                            true,
                            if score > 70 { MINT } else { GOLD },
                            0,
                        );
                        self.text(
                            162.,
                            y + 22.,
                            464.,
                            &format!(
                                "{} {avg} ms    {} {jit} ms    {} {loss}%    {} × {}s",
                                v.l("Ping", "پینگ"),
                                v.l("Jitter", "نوسان"),
                                v.l("Loss", "اتلاف"),
                                q.cuts,
                                q.seconds
                            ),
                            12.,
                            false,
                            FG,
                            0,
                        );
                        let mut prev = None;
                        let mut prior = None;
                        let mut window = VecDeque::new();
                        for (j, &reading) in q.data.iter().enumerate() {
                            let x = 164. + j as f32 * 3.85;
                            window.push_back(reading.is_none());
                            if window.len() > 10 {
                                window.pop_front();
                            }
                            let loss =
                                window.iter().filter(|v| **v).count() as f32 / window.len() as f32;
                            let pt = (x, y + 71. - reading.unwrap_or(0).min(200) as f32 * 0.15);
                            if let Some(n) = reading {
                                if let Some(p) = prev {
                                    self.line(&[p, pt], 1.4, BLUE, 255);
                                }
                                if let Some(old) = prior {
                                    self.rect(
                                        [
                                            x,
                                            y + 71. - n.abs_diff(old).min(100) as f32 * 0.3,
                                            2.,
                                            n.abs_diff(old).min(100) as f32 * 0.3,
                                        ],
                                        1.,
                                        LILAC,
                                        225,
                                    );
                                }
                                prev = Some(pt);
                                prior = Some(n);
                            } else {
                                prev = None
                            }
                            self.dot(x, y + 71. - loss * 30., 1., GOLD, 255);
                        }
                    } else {
                        self.text(
                            162.,
                            y + 42.,
                            456.,
                            v.l("Waiting for ICMP samples", "در انتظار نمونه‌های پینگ"),
                            13.,
                            false,
                            DIM,
                            0,
                        );
                    }
                }
                let loss = |n: usize| h.q[n].summary().map(|r| r[2]);
                let msg = if !p.on(PROBE) {
                    v.l(
                        "Enter IPv4 targets. Zero disables a target.",
                        "مقصدها را وارد کنید. صفر یعنی غیرفعال.",
                    )
                } else if loss(0).is_some_and(|l| l >= 20) {
                    v.l(
                        "Check router or local link",
                        "پاسخ روتر ضعیف است؛ مسیر محلی را بررسی کنید",
                    )
                } else if loss(2).is_some_and(|l| l >= 20) && loss(1) == Some(0) {
                    v.l(
                        "Possible external route issue",
                        "احتمال اختلال مقصد یا مسیر خارجی",
                    )
                } else {
                    v.l("ICMP estimates only", "برآورد بر اساس پاسخ پینگ")
                };
                self.text(340., 478., 608., msg, 13., false, SUB, 1);
                if let Some([a, j, l, _]) = h.q[2].summary() {
                    let ok = |v: bool| if v { "OK" } else { "?" };
                    self.text(
                        340.,
                        508.,
                        602.,
                        &format!(
                            "{} {}       {} {}       {} {}",
                            v.l("Gaming", "بازی"),
                            ok(a < 80 && j < 20 && l < 2),
                            v.l("Calls", "تماس"),
                            ok(a < 150 && j < 40 && l < 4 && h.measured.is_none_or(|r| r[1] >= 1.)),
                            v.l("Streaming HD", "پخش ویدئو"),
                            if h.measured.is_none() {
                                "—"
                            } else {
                                ok(a < 250 && l < 5 && h.measured.is_some_and(|r| r[0] >= 5.))
                            }
                        ),
                        13.,
                        true,
                        MINT,
                        1,
                    );
                }
            }
            4 => {
                self.card(24., 124., 632., 125.);
                for (i, s) in [&h.wifi, &h.ip].iter().enumerate() {
                    self.text(43., 148. + i as f32 * 29., 593., s, 13., true, FG, 0);
                }
                self.text(
                    43.,
                    214.,
                    593.,
                    &format!(
                        "{}   ↓ {}       ↑ {}",
                        v.l("Disk", "دیسک"),
                        speed(h.io[0], 0),
                        speed(h.io[1], 0)
                    ),
                    14.,
                    true,
                    BLUE,
                    0,
                );
                for (i, k) in ["CPU", "GPU", "RAM", "VRAM"].iter().enumerate() {
                    let x = 24. + 160. * i as f32;
                    self.card(x, 265., 152., 80.);
                    self.text(x + 13., 286., 128., k, 13., true, PALETTE[i], 0);
                    let [l, a, m] = h.stats[i];
                    self.text(
                        x + 13.,
                        320.,
                        131.,
                        &if h.count[i] > 0 {
                            format!("{l:.0} / {a:.0} / {m:.0}")
                        } else {
                            "—".into()
                        },
                        13.,
                        false,
                        FG,
                        0,
                    );
                }
                self.text(
                    340.,
                    364.,
                    595.,
                    v.l(
                        "Min / Mean / Max   ·   CPU, GPU, RAM %   ·   VRAM MiB",
                        "کمینه، میانگین و بیشینه؛ حافظهٔ گرافیکی بر حسب مگابایت",
                    ),
                    12.,
                    false,
                    SUB,
                    1,
                );
                for (i, line) in std::iter::once(&h.freq)
                    .filter(|s| !s.is_empty())
                    .chain(h.sensors.iter())
                    .take(8)
                    .enumerate()
                {
                    self.text(
                        35. + (i % 2) as f32 * 320.,
                        397. + (i / 2) as f32 * 30.,
                        295.,
                        line,
                        12.,
                        false,
                        FG,
                        0,
                    );
                }
                self.field(
                    489,
                    [24., 525., 300., 44.],
                    v.l("Public IP · ipify", "آی‌پی عمومی با ipify"),
                    "",
                    d,
                    Some(p.on(4096)),
                );
                self.btn(
                    486,
                    [336., 525., 320., 44.],
                    "reports",
                    v.l("Event history", "تاریخچه رویدادها"),
                    false,
                );
            }
            9 => {
                let a = &h.apps;
                self.btn(
                    560,
                    [24., 124., 171., 38.],
                    if a.enabled { "stop" } else { "start" },
                    if a.enabled {
                        v.l("Stop", "توقف پایش")
                    } else {
                        v.l("Start", "شروع پایش")
                    },
                    !a.enabled,
                );
                self.btn(561, [205., 124., 110., 38.], "export", "CSV", false);
                self.btn(
                    564,
                    [325., 124., 151., 38.],
                    "",
                    &format!("{}  {}%", v.l("Matched", "داخلی"), a.pct),
                    false,
                );
                self.btn(
                    565,
                    [486., 124., 170., 38.],
                    "reset",
                    v.l("Reset & load", "بازنشانی"),
                    false,
                );
                self.text(
                    24.,
                    184.,
                    632.,
                    &format!(
                        "{}   {}   ·   {} {}   ·   {}",
                        if a.etw {
                            "TCP + UDP"
                        } else if a.enabled {
                            "TCP"
                        } else {
                            "—"
                        },
                        a.seen,
                        if a.etw {
                            v.l("Dropped", "ازدست‌رفته")
                        } else {
                            v.l("Unavailable", "ناموجود")
                        },
                        a.denied,
                        if a.ranges.empty() {
                            v.l(
                                "No domestic.txt ranges",
                                "فهرست محدوده‌های داخلی بارگذاری نشده",
                            )
                        } else {
                            v.l("CIDR list loaded", "فهرست داخلی فعال است")
                        }
                    ),
                    13.,
                    false,
                    if a.denied > 0 { GOLD } else { SUB },
                    0,
                );
                self.card(24., 206., 632., 290.);
                for (i, label) in [
                    v.l("Application", "برنامه"),
                    "↓ / s",
                    "↑ / s",
                    "↓",
                    "↑",
                    v.l("Matched", "داخلی"),
                ]
                .iter()
                .enumerate()
                {
                    self.text(
                        [37., 195., 289., 383., 475., 567.][i],
                        228.,
                        90.,
                        label,
                        12.,
                        true,
                        SUB,
                        0,
                    );
                }
                let mut rows = a.rows.iter().collect::<Vec<_>>();
                rows.sort_by_key(|(_, u)| std::cmp::Reverse(u.bytes[0].saturating_add(u.bytes[1])));
                for (i, (name, u)) in rows.iter().skip(a.page * 7).take(7).enumerate() {
                    let y = 261. + 34. * i as f32;
                    self.text(37., y, 148., name, 12., true, FG, 0);
                    for (j, label) in [
                        speed(u.rate[0], 0),
                        speed(u.rate[1], 0),
                        volume(u.bytes[0]),
                        volume(u.bytes[1]),
                        if a.ranges.empty() {
                            "—".into()
                        } else {
                            volume(u.matched)
                        },
                    ]
                    .iter()
                    .enumerate()
                    {
                        self.text(
                            195. + j as f32 * 93.,
                            y,
                            87.,
                            label,
                            11.5,
                            false,
                            [MINT, LILAC, FG, FG, BLUE][j],
                            0,
                        );
                    }
                }
                self.btn(
                    562,
                    [24., 514., 141., 38.],
                    "prev",
                    v.l("Previous", "قبلی"),
                    false,
                );
                self.btn(
                    563,
                    [516., 514., 140., 38.],
                    "next",
                    v.l("Next", "بعدی"),
                    false,
                );
                self.text(
                    340.,
                    533.,
                    306.,
                    &format!("{} / {}", a.page + 1, rows.len().div_ceil(7).max(1)),
                    14.,
                    true,
                    FG,
                    1,
                );
                self.text(
                    340.,
                    574.,
                    625.,
                    &if a.etw {
                        format!(
                            "VPN  {}     ·     {}  {}     ·     {}  {}",
                            volume(a.tunnel),
                            v.l("Matched", "داخلی"),
                            volume(
                                a.rows
                                    .iter()
                                    .filter(|(k, _)| !k.starts_with("[VPN] "))
                                    .map(|(_, u)| u.matched)
                                    .sum()
                            ),
                            v.l("Other", "سایر"),
                            volume(
                                a.rows
                                    .iter()
                                    .filter(|(k, _)| !k.starts_with("[VPN] "))
                                    .map(|(_, u)| u.other)
                                    .sum()
                            )
                        )
                    } else if a.enabled {
                        format!(
                            "ETW {}  ·  {}",
                            a.status,
                            v.l(
                                "Sampled TCP only, UDP unavailable",
                                "فقط نمونه‌های TCP، بدون UDP"
                            )
                        )
                    } else {
                        v.l("Session monitoring off", "پایش نشست خاموش است").into()
                    },
                    12.,
                    true,
                    SUB,
                    1,
                );
            }
            8 => {
                self.text(
                    24.,
                    138.,
                    630.,
                    v.l(
                        "Drag the two cards to change order · Click to cycle font and size",
                        "برای جابه‌جایی کارت‌ها را بکشید · برای تغییر قلم و اندازه کلیک کنید",
                    ),
                    13.,
                    true,
                    FG,
                    0,
                );
                for (col, i) in v.opt.order().iter().copied().enumerate() {
                    let x = 24. + 320. * col as f32;
                    let b = [x, 159., 312., 65.];
                    let hover = self.hit(550 + i as u16, b);
                    self.rect(b, 10., if hover { EDGE } else { SURF }, 255);
                    let weight = p.style[i];
                    let sz = p.style[2 + i];
                    self.icon(["down", "up"][i], x + 30., 191., 21., v.opt.colors[i]);
                    self.label(
                        x + 162.,
                        191.,
                        234.,
                        &v.meter.display(i, &v.opt),
                        1.5 * if sz == 0 {
                            v.opt.size as f32
                        } else {
                            (sz + 8) as f32
                        },
                        if weight == 0 {
                            v.opt.weight
                        } else {
                            weight as u32 - 1
                        },
                        v.opt.colors[i],
                        1,
                    );
                    self.btn(
                        552 + i as u16,
                        [x, 236., 188., 38.],
                        "appearance",
                        [
                            v.l("Default", "پیش‌فرض"),
                            "Inter Light",
                            "Inter",
                            "Inter Semi",
                            "Vazir",
                        ][weight as usize],
                        false,
                    );
                    self.btn(
                        554 + i as u16,
                        [x + 195., 236., 117., 38.],
                        "",
                        &if sz == 0 {
                            "Auto".into()
                        } else {
                            format!("{} px", sz + 8)
                        },
                        false,
                    );
                }
                self.btn(
                    557,
                    [24., 286., 312., 37.],
                    "reset",
                    v.l("Reset fonts", "بازنشانی قلم‌ها"),
                    false,
                );
                self.btn(
                    559,
                    [344., 286., 312., 37.],
                    "live",
                    if p.on(STILL) {
                        v.l("Motion off", "حرکت خاموش")
                    } else {
                        v.l("Animate tabs", "حرکت زبانه‌ها")
                    },
                    !p.on(STILL),
                );
                self.text(
                    24.,
                    357.,
                    390.,
                    v.l("Local dashboard plugins", "افزونه‌های محلی داشبورد"),
                    16.,
                    true,
                    FG,
                    0,
                );
                self.btn(
                    556,
                    [439., 338., 217., 40.],
                    "reset",
                    v.l("Reload", "بارگذاری مجدد"),
                    false,
                );
                if h.tiles.is_empty() {
                    self.text(
                        340.,
                        457.,
                        602.,
                        "%LOCALAPPDATA%\\Navaa\\Plugins\\*.json",
                        14.,
                        false,
                        SUB,
                        1,
                    );
                }
                for (i, t) in h.tiles.iter().enumerate() {
                    let x = 24. + 320. * (i % 2) as f32;
                    let y = 391. + 62. * (i / 2) as f32;
                    self.card(x, y, 312., 55.);
                    let val = t.read(v.meter, v.cpu, v.ram);
                    self.text(x + 12., y + 26., 144., &t.name, 13., true, SUB, 0);
                    self.text(
                        x + 298.,
                        y + 26.,
                        139.,
                        &val.map(|n| format!("{n:.2} {}", t.suffix))
                            .unwrap_or_else(|| "—".into()),
                        14.,
                        true,
                        if val.is_some_and(|n| n >= t.warn) {
                            GOLD
                        } else {
                            MINT
                        },
                        2,
                    );
                }
            }
            7 => {
                let w = &h.wlan;
                self.text(
                    24.,
                    142.,
                    630.,
                    v.l(
                        "Wi-Fi totals · Click a network to change its metered label",
                        "مصرف وای‌فای · برای تغییر برچسب محدودیت روی شبکه کلیک کنید",
                    ),
                    14.,
                    true,
                    FG,
                    0,
                );
                self.text(
                    24.,
                    173.,
                    630.,
                    v.l(
                        "Enable Wi-Fi in Sensors. Counts start when monitoring begins.",
                        "وای‌فای را در حسگرها فعال کنید. ثبت مصرف از زمان پایش آغاز می‌شود.",
                    ),
                    12.,
                    false,
                    SUB,
                    0,
                );
                for (i, (ssid, (b, limited))) in
                    w.totals.iter().skip(w.page * 7).take(7).enumerate()
                {
                    let y = 201. + 45. * i as f32;
                    let rect = [24., y, 632., 39.];
                    let hot = self.hit(530 + i as u16, rect);
                    self.rect(rect, 8., if hot { EDGE } else { SURF }, 255);
                    let active = w.last.as_ref().is_some_and(|t| t.0 == *ssid);
                    self.text(
                        39.,
                        y + 20.,
                        196.,
                        ssid,
                        13.,
                        true,
                        if active { MINT } else { FG },
                        0,
                    );
                    self.text(
                        249.,
                        y + 20.,
                        252.,
                        &format!("↓ {}     ↑ {}", volume(b[0]), volume(b[1])),
                        13.,
                        false,
                        SUB,
                        0,
                    );
                    self.text(
                        644.,
                        y + 20.,
                        132.,
                        if *limited {
                            v.l("Metered", "محدود")
                        } else {
                            v.l("Unlimited", "نامحدود")
                        },
                        13.,
                        true,
                        if *limited { GOLD } else { BLUE },
                        2,
                    );
                }
                self.btn(
                    537,
                    [24., 528., 140., 38.],
                    "prev",
                    v.l("Previous", "قبلی"),
                    false,
                );
                self.btn(
                    538,
                    [516., 528., 140., 38.],
                    "next",
                    v.l("Next", "بعدی"),
                    false,
                );
                self.text(
                    340.,
                    547.,
                    190.,
                    &format!("{} / {}", w.page + 1, w.totals.len().div_ceil(7).max(1)),
                    13.,
                    true,
                    FG,
                    1,
                );
            }
            5 => {
                let names = [
                    ("Hide when idle", "مخفی شدن در بیکاری"),
                    ("Power saver", "کم‌مصرف"),
                    ("Adaptive sampling", "نمونه‌برداری خودکار"),
                    ("Traffic spike alert", "هشدار جهش مصرف"),
                    ("Plan on taskbar", "بسته روی تسک‌بار"),
                    ("Probe targets", "پایش مقصدها"),
                    ("Quality colors", "رنگ کیفیت"),
                    ("Taskbar temperatures", "دمای تسک‌بار"),
                    ("Weak Wi-Fi alert", "هشدار وای‌فای ضعیف"),
                    ("Heat alert", "هشدار دما"),
                    ("Month-end CSV", "گزارش پایان ماه"),
                    ("Local API", "رابط محلی"),
                ];
                for (i, (en, fa)) in names.iter().enumerate() {
                    toggle(
                        self,
                        i as u16,
                        24. + (i % 2) as f32 * 320.,
                        125. + (i / 2) as f32 * 56.,
                        311.,
                        v.l(en, fa),
                    );
                }
                input(self, 442, 24., 466., 201., v.l("Alert °C", "آستانه دما"));
                self.btn(
                    487,
                    [234., 466., 203., 57.],
                    "appearance",
                    [
                        v.l("Dark", "تیره"),
                        v.l("Light", "روشن"),
                        v.l("System", "سیستم"),
                    ][p.theme],
                    false,
                );
                self.btn(
                    488,
                    [446., 466., 210., 57.],
                    "appearance",
                    &format!("{}  {}", v.l("Palette", "پالت"), p.palette + 1),
                    false,
                );
            }
            _ => {
                self.card(24., 122., 632., 78.);
                self.text(
                    44.,
                    145.,
                    562.,
                    "Navaa   1.8.0    /    Windows x64    /    Rust",
                    16.,
                    true,
                    MINT,
                    0,
                );
                self.text(
                    44.,
                    178.,
                    590.,
                    v.l(
                        "New in 1.8   •   Network events, billing, RTL layout and Android link",
                        "تازه‌ها در نسخهٔ ۱٫۸   •   پایش رویدادها، تعرفه، راست‌چین و اتصال اندروید",
                    ),
                    13.,
                    false,
                    SUB,
                    0,
                );
                for (i, (en, fa)) in [
                    ("Save settings", "ذخیره تنظیمات"),
                    ("Restore settings", "بازیابی تنظیمات"),
                    ("Backup history", "پشتیبان تاریخچه"),
                    ("Restore history", "بازیابی تاریخچه"),
                    ("Compact widget", "طرح فشرده"),
                    ("Dual row", "طرح دو ردیفه"),
                    ("Graph widget", "طرح نمودار"),
                    ("System widget", "طرح سیستم"),
                ]
                .iter()
                .enumerate()
                {
                    self.btn(
                        490 + i as u16,
                        [
                            24. + (i % 2) as f32 * 320.,
                            220. + (i / 2) as f32 * 59.,
                            311.,
                            47.,
                        ],
                        if i < 4 { "export" } else { "appearance" },
                        v.l(en, fa),
                        false,
                    );
                }
                self.btn(
                    566,
                    [24., 540., 308., 39.],
                    "tcp",
                    if h.phone.is_empty() {
                        if v.meter.paused {
                            v.l("Resume monitoring first", "ابتدا پایش را ادامه دهید")
                        } else {
                            v.l("Phone link · USB", "اتصال گوشی با USB")
                        }
                    } else {
                        v.l("Disconnect phone", "قطع اتصال گوشی")
                    },
                    !h.phone.is_empty(),
                );
                self.btn(
                    567,
                    [24., 461., 308., 42.],
                    "appearance",
                    [v.l("Solid", "یکدست"), "Mica", "Acrylic"][p.backdrop as usize],
                    false,
                );
                self.text(
                    494.,
                    482.,
                    310.,
                    v.l("Window material · Windows 11", "جلوهٔ پنجره در ویندوز ۱۱"),
                    13.,
                    true,
                    SUB,
                    1,
                );
                if !h.phone.is_empty() {
                    self.text(490., 559., 260., &h.phone, 19., true, MINT, 1);
                } else {
                    self.text(
                        494.,
                        559.,
                        310.,
                        "adb reverse tcp:18762 tcp:18762",
                        13.,
                        false,
                        SUB,
                        1,
                    );
                }
                self.text(340.,521.,602.,v.l("F10   Settings      F11   Fullscreen      Ctrl+B   Sidebar      Ctrl+P   Pause","تنظیمات F10    تمام‌صفحه F11    منو Ctrl+B    توقف Ctrl+P"),12.,false,SUB,1);
            }
        }
        if h.tab <= 2 {
            let step = if h.tab == 0 { 128. } else { 160. };
            if h.tab == 0 {
                self.btn(
                    569,
                    [536., 542., 120., 36.],
                    "export",
                    v.l("Bill CSV", "صورتحساب"),
                    false,
                );
            }
            for (i, name) in ["XLSX", "PDF", "CSV", "JSON"].iter().enumerate() {
                self.btn(
                    480 + i as u16,
                    [24. + i as f32 * step, 542., step - 9., 36.],
                    "export",
                    name,
                    false,
                );
            }
        } else if h.tab == 3 {
            self.btn(
                539,
                [24., 542., 214., 36.],
                "peak",
                v.l("Speed · 5 MB", "سرعت · ۵ مگابایت"),
                false,
            );
            self.btn(
                540,
                [246., 542., 183., 36.],
                "tcp",
                v.l("Compare DNS", "مقایسه DNS"),
                false,
            );
            self.btn(
                486,
                [437., 542., 219., 36.],
                "reports",
                v.l("Event history", "رویدادها"),
                false,
            );
        } else if h.tab == 5 {
            self.btn(
                486,
                [24., 542., 300., 36.],
                "reports",
                v.l("Event history", "تاریخچه رویدادها"),
                false,
            );
            self.btn(
                222,
                [339., 542., 317., 36.],
                "settings",
                v.t("network"),
                false,
            );
        }
        self.text(
            340.,
            597.,
            610.,
            if d.error {
                v.l("Invalid input or date range", "مقدار یا بازه نامعتبر است")
            } else if h.tab <= 2 {
                v.l(
                    "Export all recorded days · Enter to save edits",
                    "خروجی همهٔ روزهای ثبت‌شده؛ اینتر برای ثبت تغییر",
                )
            } else {
                &h.notice
            },
            12.,
            false,
            if d.error { GOLD } else { DIM },
            1,
        );
    }
}

use super::*;
fn split_amount(s: &str) -> (&str, &str) {
    s.split_once(' ').unwrap_or((s, ""))
}
impl Canvas {
    fn amount(&mut self, s: &str, x: f32, y: f32, px: f32, max: f32) {
        let (val, unit) = split_amount(s);
        let w = self.text(x, y, max - px * 1.6, val, px, true, FG, 0);
        self.text(
            x + w + px * 0.21,
            y + px * 0.15,
            px * 1.55,
            unit,
            px * 0.48,
            false,
            SUB,
            0,
        );
    }
    fn arrow(&mut self, x: f32, y: f32, i: usize, col: u32) {
        self.rect([x - 15., y - 15., 30., 30.], 10., col, 30);
        self.icon(["down", "up"][i], x, y, 18., col);
    }
    pub(super) fn live(&mut self, v: &Model) {
        let o = v.opt;
        let m = v.meter;
        self.card(24., 134., 632., 278.);
        self.line(&[(340., 157.), (340., 218.)], 1., EDGE, 255);
        for (slot, i) in o.order().into_iter().enumerate() {
            let col = o.colors[i];
            let x = 48. + slot as f32 * 314.;
            self.arrow(x + 14., 169., i, col);
            self.text(
                x + 39.,
                169.,
                170.,
                v.t(["down", "up"][i]),
                14.,
                true,
                col,
                0,
            );
            self.amount(&m.speed(i, o.units), x, 209., 35., 249.);
        }
        self.chart(v);
        for (j, (name, tot)) in [("today", m.today), ("session", m.session)]
            .into_iter()
            .enumerate()
        {
            let x = 24. + j as f32 * 324.;
            self.card(x, 428., 308., 82.);
            self.icon(name, x + 29., 451., 17., DIM);
            self.text(x + 45., 451., 132., v.t(name), 13., true, SUB, 0);
            self.text(
                x + 288.,
                451.,
                97.,
                &volume(tot[0].saturating_add(tot[1])),
                13.,
                true,
                FG,
                2,
            );
            self.line(&[(x + 153.5, 473.), (x + 153.5, 491.)], 1., 0x333c50, 255);
            for (slot, i) in o.order().into_iter().enumerate() {
                let value = tot[i];
                let l = x + 27. + slot as f32 * 143.;
                self.icon(["down", "up"][i], l, 482., 17., o.colors[i]);
                self.text(l + 15., 482., 100., &volume(value), 15., true, FG, 0);
            }
        }
    }
    fn chart(&mut self, v: &Model) {
        let data = &v.meter.history;
        let max = data.iter().flatten().copied().fold(0., f64::max);
        let unit = if v.opt.units == 1 { 8. } else { 1. };
        let base = if v.opt.units == 2 { 1024. } else { 1000. };
        let mut factor = 1.;
        while max * unit / factor >= base {
            factor *= base;
        }
        let upper = ((max * unit / factor * 1.10 / 3.).ceil().max(1.) * 3.) * factor / unit;
        let [x, y, w, h] = CHART;
        for j in 0..4 {
            let yy = (y + j as f32 * h / 3.).floor() + 0.5;
            let label = if j == 3 {
                "0".to_string()
            } else {
                speed(upper * (3 - j) as f64 / 3., v.opt.units).replace("/s", "")
            };
            self.text(x - 10., yy, 44., &label, 10.5, false, DIM, 2);
            if j == 3 {
                self.line(&[(x, yy), (x + w, yy)], 1., 0x435069, 160);
            } else {
                for n in 0..90 {
                    self.line(
                        &[(x + 6. * n as f32, yy), (x + 6. * n as f32 + 2., yy)],
                        0.85,
                        0x53647c,
                        128,
                    );
                }
            }
        }
        for j in 0..=4 {
            let s = if j == 4 {
                v.t("now").to_owned()
            } else {
                format!("−{}s", 15 * (4 - j) * v.opt.interval / 1000)
            };
            self.text(
                x + w * j as f32 / 4.,
                390.,
                72.,
                &s,
                11.,
                false,
                DIM,
                if j == 4 { 2 } else { 1 },
            );
        }
        let project = |j: usize, r: f64| {
            (
                x + w * (j + 60 - data.len()) as f32 / 59.,
                y + h - (r / upper) as f32 * h,
            )
        };
        for (i, col) in v.opt.colors.into_iter().enumerate() {
            let pts: Vec<_> = data
                .iter()
                .enumerate()
                .map(|(j, v)| project(j, v[i]))
                .collect();
            let Some(&(xx, yy)) = pts.last() else {
                continue;
            };
            if pts.len() > 1 {
                let mut b = PathBuilder::new();
                b.move_to(pts[0].0, pts[0].1);
                // Each cubic stays between adjacent samples, without inventing peaks.
                for span in pts.windows(2) {
                    let (x1, y1) = span[0];
                    let (x2, y2) = span[1];
                    let dx = (x2 - x1) * 0.39;
                    b.cubic_to(x1 + dx, y1, x2 - dx, y2, x2, y2);
                }
                let path = b.clone().finish().unwrap();
                let mut area = b;
                area.line_to(xx, y + h);
                area.line_to(pts[0].0, y + h);
                area.close();
                self.fill(
                    &area.finish().unwrap(),
                    &gradient(x, y, x, y + h, [(col, 85), (col, 2)]),
                );
                self.stroke(&path, 6., col, 16);
                self.stroke(&path, 2.05, col, 255);
            }
            self.dot(xx, yy, 7., col, 32);
            self.dot(xx, yy, 4.6, 0x18212d, 255);
            self.dot(xx, yy, 3.3, col, 255);
        }
        self.text(x, 245., 160., v.t("activity"), 11.5, false, DIM, 0);
        self.icon("peak", x + w - 134., 245., 14., DIM);
        self.text(
            x + w,
            245.,
            124.,
            &format!("{}  {}", v.t("peak"), speed(max, v.opt.units)),
            11.5,
            false,
            SUB,
            2,
        );
        let (mx, my) = self.cursor;
        if mx >= x && mx <= x + w && my >= y - 4. && my <= y + h + 4. && !data.is_empty() {
            let idx = (((mx - x) / w * 59.).round() as usize)
                .saturating_sub(60 - data.len())
                .min(data.len() - 1);
            let xx = project(idx, 0.).0;
            self.line(&[(xx, y), (xx, y + h)], 1., SUB, 180);
            let left = if xx > x + w / 2. { xx - 162. } else { xx + 12. };
            self.rect([left, 271., 150., 78.], 11., 0x0a0e17, 249);
            let offset = (data.len() - 1 - idx) as f32 * v.opt.interval as f32 / 1000.;
            self.text(
                left + 14.,
                287.,
                125.,
                &format!("−{offset:.1} s"),
                11.,
                false,
                SUB,
                0,
            );
            for (slot, i) in v.opt.order().into_iter().enumerate() {
                let col = v.opt.colors[i];
                let row = 310. + slot as f32 * 22.;
                self.dot(xx, project(idx, data[idx][i]).1, 4., col, 255);
                self.icon(["down", "up"][i], left + 20., row, 15., col);
                self.text(
                    left + 34.,
                    row,
                    110.,
                    &speed(data[idx][i], v.opt.units),
                    13.,
                    true,
                    FG,
                    0,
                );
            }
        }
    }
    fn column_titles(&mut self, v: &Model, y: f32) {
        for (i, x) in v.opt.order().into_iter().zip([366., 626.]) {
            self.text(
                x,
                y,
                150.,
                v.t(["down", "up"][i]),
                13.,
                true,
                v.opt.colors[i],
                2,
            );
        }
    }
    fn row(&mut self, v: &Model, y: f32, title: &str, values: [String; 2]) {
        self.text(49., y, 158., title, 14., false, SUB, 0);
        for (i, x) in v.opt.order().into_iter().zip([366., 626.]) {
            self.text(x, y, 156., &values[i], 15., true, FG, 2);
        }
    }
    pub(super) fn reports(&mut self, v: &Model) {
        let m = v.meter;
        self.card(24., 134., 632., 203.);
        self.text(
            49.,
            158.,
            159.,
            &crate::calendar::fmt(m.day, v.opt.extra.solar),
            15.,
            true,
            FG,
            0,
        );
        self.column_titles(v, 158.);
        for (j, (key, n)) in [
            ("hour", m.hours[m.hour]),
            ("today", m.today),
            ("week", m.period(true)),
            ("month", m.period(false)),
        ]
        .into_iter()
        .enumerate()
        {
            let y = 198. + j as f32 * 37.;
            self.line(&[(48., y - 19.), (630., y - 19.)], 1., EDGE, 210);
            self.row(v, y, v.t(key), n.map(volume));
        }
        self.card(24., 353., 355., 157.);
        self.icon("reports", 54., 379., 17., MINT);
        self.text(72., 379., 257., v.t("today"), 14., true, FG, 0);
        let max = m.hours.iter().flatten().copied().max().unwrap_or(1).max(1);
        for (j, vals) in m.hours.iter().enumerate() {
            let x = 46. + j as f32 * 13.;
            for (slot, i) in v.opt.order().into_iter().enumerate() {
                let n = vals[i];
                let h = (66. * n as f64 / max as f64) as f32;
                self.rect(
                    [x + 5.5 * slot as f32, 469. - h, 4., h + 2.],
                    2.,
                    if n > 0 { v.opt.colors[i] } else { DIM },
                    210,
                );
            }
            if j % 6 == 0 {
                self.text(x, 488., 46., &format!("{j:02}:00"), 10., false, DIM, 0);
            }
        }
        self.card(395., 353., 261., 157.);
        self.text(417., 378., 214., v.t("forecast"), 13., false, SUB, 0);
        self.amount(&volume(m.forecast()), 417., 411., 26., 218.);
        let cap = v.opt.monthly as u64 * 1_000_000_000;
        self.text(417., 453., 128., v.t("monthly"), 12., false, SUB, 0);
        let lim = volume(cap);
        self.text(
            635.,
            453.,
            76.,
            if cap > 0 { &lim } else { v.t("off") },
            13.,
            true,
            FG,
            2,
        );
        self.rect([417., 477., 218., 6.], 3., EDGE, 255);
        if cap > 0 {
            let f = (m.monthly_total() as f32 / cap as f32).min(1.);
            self.rect(
                [417., 477., 218. * f, 6.],
                3.,
                if f >= 0.8 { 0xffaf79 } else { MINT },
                255,
            );
        }
    }
    pub(super) fn timer(&mut self, v: &Model) {
        let s = &v.meter.timer;
        let secs = s.elapsed as u64;
        self.card(24., 134., 632., 191.);
        self.icon("timer", 340., 164., 22., MINT);
        self.text(
            340.,
            211.,
            501.,
            &format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
            49.,
            true,
            FG,
            1,
        );
        let key = if s.running { "stop" } else { "start" };
        self.btn(START, [196., 262., 138., 40.], key, v.t(key), true);
        self.btn(RESET, [346., 262., 138., 40.], "reset", v.t("reset"), false);
        self.card(24., 341., 632., 169.);
        self.column_titles(v, 367.);
        self.line(&[(48., 386.), (630., 386.)], 1., EDGE, 255);
        self.row(v, 406., v.t("total"), s.bytes.map(volume));
        self.row(
            v,
            445.,
            v.t("average"),
            [0, 1].map(|i| speed(s.avg(i), v.opt.units)),
        );
        self.row(v, 484., v.t("peak"), s.peak.map(|n| speed(n, v.opt.units)));
    }
    pub(super) fn tcp(&mut self, v: &Model) {
        self.card(24., 134., 632., 376.);
        self.icon("tcp", 58., 164., 20., MINT);
        self.text(81., 164., 508., v.t("established"), 16., true, FG, 0);
        self.text(
            631.,
            164.,
            44.,
            &v.tcp.iter().map(|r| r.2).sum::<u32>().to_string(),
            16.,
            true,
            MINT,
            2,
        );
        self.rect([39., 187., 602., 33.], 9., 0x232b3d, 255);
        for (x, k) in [(53., v.t("app")), (424., "PID"), (563., "TCP")] {
            self.text(x, 203., 168., k, 12., true, SUB, 0);
        }
        if v.tcp.is_empty() {
            self.icon("tcp", 340., 307., 41., DIM);
            self.text(340., 355., 536., v.t("empty"), 15., false, SUB, 1);
        }
        for (j, (name, pid, n)) in v.tcp.iter().skip(v.tcp_page * 6).take(6).enumerate() {
            let y = 239. + j as f32 * 38.;
            self.dot(60., y, 3.5, MINT, 220);
            self.text(75., y, 318., name, 14., false, FG, 0);
            self.text(424., y, 101., &pid.to_string(), 13., false, SUB, 0);
            self.text(564., y, 68., &n.to_string(), 14., true, FG, 0);
            self.line(&[(49., y + 19.), (630., y + 19.)], 1., EDGE, 175);
        }
        let n = v.tcp.len().div_ceil(6).max(1);
        if v.tcp_page > 0 {
            self.btn(PREV, [248., 463., 36., 32.], "prev", "", false);
        }
        if n > v.tcp_page + 1 {
            self.btn(NEXT, [396., 463., 36., 32.], "next", "", false);
        }
        self.text(
            340.,
            479.,
            98.,
            &format!("{}  /  {}", v.tcp_page + 1, n),
            13.,
            false,
            SUB,
            1,
        );
    }
}

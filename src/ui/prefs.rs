use super::*;
pub fn items(id: u16, o: Options, adapters: &[(u128, String)]) -> (Vec<String>, usize) {
    let t = |k| tr(o.lang, k);
    let idx = |a: &[u32], n| a.iter().position(|&v| v == n).unwrap_or(0);
    let (v, i) = match id {
        110 => (FONTS.to_vec(), o.face as usize),
        111 => (
            vec!["9 px", "10 px", "11 px", "12 px", "13 px", "14 px"],
            (o.size - 9) as usize,
        ),
        112 => (
            vec![t("lightweight"), t("regular"), t("semibold")],
            o.weight as usize,
        ),
        113 => (vec![t("single"), t("double")], o.two as usize),
        114 => (vec![t("auto"), t("dark"), t("light")], o.theme as usize),
        115 => (vec![t("auto"), "0.0", "0"], o.precision as usize),
        116 => {
            return (
                adapters
                    .iter()
                    .map(|(id, name)| {
                        if *id == 0 {
                            format!("{} · {}", t("auto"), t("physical"))
                        } else {
                            name.clone()
                        }
                    })
                    .collect(),
                adapters.iter().position(|a| a.0 == o.adapter).unwrap_or(0),
            )
        }
        117 => (vec!["KB/s", "Mb/s", "KiB/s"], o.units as usize),
        118 => (vec!["0.5 s", "1 s", "2 s", "3 s"], idx(&TICKS, o.interval)),
        119 => (
            vec![
                t("off"),
                "500 MB",
                "1 GB",
                "2 GB",
                "5 GB",
                "10 GB",
                "20 GB",
                "50 GB",
                "100 GB",
            ],
            idx(&LIMIT_MB, o.limit),
        ),
        125 => (vec![t("live"), "3 ×", "5 ×"], idx(&SMOOTH, o.smooth)),
        126 => (LANGUAGES.to_vec(), o.lang as usize),
        127 => (
            vec![
                t("off"),
                "1 GB",
                "5 GB",
                "10 GB",
                "20 GB",
                "50 GB",
                "100 GB",
                "200 GB",
                "500 GB",
                "1 TB",
            ],
            idx(&MONTH_GB, o.monthly),
        ),
        _ => (vec![], 0),
    };
    (v.into_iter().map(str::to_owned).collect(), i)
}
pub fn choose(o: &mut Options, id: u16, i: usize, adapters: &[(u128, String)]) {
    if i >= items(id, *o, adapters).0.len() {
        return;
    }
    let n = i as u32;
    match id {
        110 => o.face = n,
        111 => o.size = n + 9,
        112 => o.weight = n,
        113 => o.two = i == 1,
        114 => o.theme = n,
        115 => o.precision = n,
        116 => o.adapter = adapters[i].0,
        117 => o.units = n,
        118 => o.interval = TICKS[i],
        119 => o.limit = LIMIT_MB[i],
        125 => o.smooth = SMOOTH[i],
        126 => o.lang = n,
        127 => o.monthly = MONTH_GB[i],
        _ => {}
    }
}
impl Canvas {
    pub(super) fn settings(&mut self, v: &Model, ui: &Interaction) {
        let o = v.opt;
        let fields: &[(u16, &str)] = match ui.pref_page {
            0 => &[
                (110, "font"),
                (111, "size"),
                (112, "weight"),
                (113, "layout"),
                (115, "digits"),
                (114, "theme"),
                (134, "down"),
                (135, "up"),
                (120, "stats"),
                (121, "panel"),
            ],
            1 => &[
                (126, "language"),
                (124, "startwin"),
                (128, "top"),
                (122, "lock"),
                (123, "hidefull"),
                (HOME, "home"),
            ],
            _ => &[
                (116, "adapter"),
                (117, "units"),
                (118, "refresh"),
                (125, "smooth"),
                (119, "daily"),
                (127, "monthly"),
            ],
        };
        let compact = ui.pref_page == 0;
        let mut pop = [0.; 4];
        if compact {
            self.card(24., 134., 308., 306.);
            self.card(348., 134., 308., 306.);
        } else {
            self.card(24., 134., 632., 376.)
        }
        for (j, &(id, key)) in fields.iter().enumerate() {
            let x = if compact && j >= 5 { 364. } else { 40. };
            let r = if compact { j % 5 } else { j };
            let y = if compact {
                169. + r as f32 * 59.
            } else {
                172. + r as f32 * 60.
            };
            let width = if compact { 276. } else { 600. };
            if r > 0 {
                let t = y - if compact { 29.5 } else { 30. };
                self.line(&[(x, t), (x + width, t)], 1., EDGE, 204);
            }
            if id == HOME {
                self.btn(id, [x, y - 18., width, 36.], "reset", v.t(key), false);
                continue;
            }
            let on = match id {
                120 => Some(o.stats),
                121 => Some(o.panel),
                122 => Some(o.lock),
                123 => Some(o.hide_full),
                124 => Some(ui.startup),
                128 => Some(o.pin),
                _ => None,
            };
            let chip = if on.is_some() {
                45.
            } else if compact {
                140.
            } else if id == 116 {
                352.
            } else {
                222.
            };
            let l = x + width - chip;
            let b = [l, y - 18., chip, 36.];
            let hot = self.hit(id, b) || ui.popup == id;
            let iscolor = id == 134 || id == 135;
            let icon = if iscolor {
                self.icon(key, x + 8., y, 18., o.colors[(id - 134) as usize]);
                23.
            } else {
                0.
            };
            self.text(
                x + icon,
                y,
                width - chip - 10. - icon,
                v.t(key),
                13.5,
                false,
                FG,
                0,
            );
            if let Some(on) = on {
                self.rect(
                    [l + 1., y - 12., 44., 24.],
                    12.,
                    if on {
                        MINT
                    } else if hot {
                        0x54627c
                    } else {
                        0x354158
                    },
                    255,
                );
                self.dot(
                    l + if on { 33. } else { 13. },
                    y,
                    8.5,
                    if on { 0x11332f } else { FG },
                    255,
                );
                continue;
            }
            self.rect(b, 9., if hot { 0x29394a } else { 0x222b3b }, 255);
            self.stroke(
                &rr(l, y - 18., chip, 36., 9.),
                1.,
                if hot { MINT } else { 0x3c485f },
                170,
            );
            if iscolor {
                let c = o.colors[(id - 134) as usize];
                self.dot(l + 19., y, 7., c, 255);
                self.text(
                    l + 37.,
                    y,
                    chip - 43.,
                    &format!("#{c:06X}"),
                    13.,
                    true,
                    FG,
                    0,
                );
            } else {
                let (list, i) = items(id, o, v.adapters);
                self.text(
                    l + 12.,
                    y,
                    chip - 44.,
                    list.get(i).map(String::as_str).unwrap_or("—"),
                    13.,
                    true,
                    FG,
                    0,
                );
                self.icon("more", l + chip - 18., y, 16., SUB);
                if ui.popup == id {
                    pop = b
                }
            }
        }
        if compact {
            self.card(24., 452., 632., 58.);
            let hot = self.hit(UPLOAD_FIRST, [24., 452., 632., 58.]);
            if hot {
                self.rect([24., 452., 632., 58.], 16., MINT, 12);
            }
            self.text(42., 481., 251., v.t("upload_first"), 14., true, FG, 0);
            for (slot, i) in o.order().into_iter().enumerate() {
                let key = ["down", "up"][i];
                let x = 318. + slot as f32 * 134.;
                self.icon(key, x, 481., 18., o.colors[i]);
                self.text(x + 15., 481., 106., v.t(key), 13., true, o.colors[i], 0);
            }
            self.rect(
                [596., 469., 44., 24.],
                12.,
                if o.upload_first { MINT } else { 0x40506a },
                255,
            );
            self.dot(
                if o.upload_first { 628. } else { 608. },
                481.,
                8.5,
                if o.upload_first { 0x11332f } else { FG },
                255,
            );
        }
        self.line(&[(25., 526.5), (655., 526.5)], 1., EDGE, 220);
        if compact {
            self.btn(
                DEFAULTS,
                [24., 540., 229., 38.],
                "reset",
                v.t("resetlook"),
                false,
            );
        }
        self.btn(CANCEL, [378., 540., 128., 38.], "", v.t("cancel"), false);
        self.btn(APPLY, [518., 540., 138., 38.], "check", v.t("save"), true);
        if ui.popup != 0 {
            self.hit(BLOCK, [0., 0., 680., 594.]);
            self.rect([0., 0., 680., 594.], 0., 0x040711, 128);
            let (labels, i) = items(ui.popup, o, v.adapters);
            let extra = labels.len() > 10;
            let n = labels.len().min(10);
            let h = n as f32 * 35. + 12. + if extra { 42. } else { 0. };
            let w = pop[2].max(192.);
            let x = pop[0] + pop[2] - w;
            let y = (pop[1] + pop[3] + 5.).min(574. - h);
            self.card(x, y, w, h);
            for (j, label) in labels.iter().enumerate().skip(ui.scroll).take(10) {
                let y = y + 6. + (j - ui.scroll) as f32 * 35.;
                let b = [x + 6., y, w - 12., 34.];
                let hot = self.hit(PICK + j as u16, b);
                if j == i || hot {
                    self.rect(b, 9., if j == i { 0x23413f } else { EDGE }, 255);
                }
                if j == i {
                    self.icon("check", x + w - 24., y + 17., 17., MINT);
                }
                self.text(
                    x + 19.,
                    y + 17.,
                    w - 59.,
                    label,
                    13.5,
                    false,
                    if j == i { MINT } else { FG },
                    0,
                );
            }
            if extra {
                if ui.scroll > 0 {
                    self.btn(PREV, [x + 8., y + h - 40., 69., 32.], "prev", "", false);
                }
                if ui.scroll + n < labels.len() {
                    self.btn(
                        NEXT,
                        [x + w - 77., y + h - 40., 69., 32.],
                        "next",
                        "",
                        false,
                    );
                }
            }
        }
    }
}

use super::*;
impl Canvas {
    pub fn logo(&mut self, x: f32, y: f32, d: f32) {
        let s = d / 32.;
        self.fill(
            &rr(x, y, d, d, 9. * s),
            &gradient(x, y, x + d, y + d, [(0x78fadd, 255), (0x19c5ac, 255)]),
        );
        let mut p = PathBuilder::new();
        p.move_to(x + 6. * s, y + 20. * s);
        p.line_to(x + 11. * s, y + 10. * s);
        p.cubic_to(
            x + 11.7 * s,
            y + 8.4 * s,
            x + 12.7 * s,
            y + 8.4 * s,
            x + 13.5 * s,
            y + 10. * s,
        );
        p.line_to(x + 18.6 * s, y + 22. * s);
        p.cubic_to(
            x + 19.2 * s,
            y + 23.4 * s,
            x + 20.3 * s,
            y + 23.4 * s,
            x + 21. * s,
            y + 22. * s,
        );
        p.line_to(x + 26. * s, y + 12. * s);
        let p = p.finish().unwrap();
        let p = if self.rtl {
            p.transform(Transform::from_scale(-1., 1.).post_translate(2. * x + d, 0.))
                .unwrap()
        } else {
            p
        };
        self.stroke(&p, 3.1 * s, 0x092827, 255);
    }
    pub fn icon(&mut self, key: &str, x: f32, y: f32, d: f32, col: u32) {
        let s = d / 24.;
        let w = s * 1.85;
        let a = x - 12. * s;
        let b = y - 12. * s;
        let flip = self.rtl
            && matches!(
                key,
                "check" | "start" | "peak" | "pin" | "reset" | "timer" | "live" | "reports"
            );
        let xy = |u: f32, v: f32| (a + s * if flip { 24. - u } else { u }, b + s * v);
        let ln = |c: &mut Canvas, ps: &[(f32, f32)]| {
            c.line(
                &ps.iter().map(|&(u, v)| xy(u, v)).collect::<Vec<_>>(),
                w,
                col,
                255,
            )
        };
        let boxy = |c: &mut Canvas, u, v, ww, hh, r| {
            c.stroke(
                &rr(a + s * u, b + s * v, s * ww, s * hh, s * r),
                w,
                col,
                255,
            )
        };
        match key {
            "close" => {
                ln(self, &[(6., 6.), (18., 18.)]);
                ln(self, &[(6., 18.), (18., 6.)]);
            }
            "min" => ln(self, &[(5., 12.), (19., 12.)]),
            "up" | "down" | "live" | "reports" | "export" => {
                // Only compile-time, single-viewBox polyline assets are accepted.
                let svg = match key {
                    "up" => include_str!("assets/up.svg"),
                    "down" => include_str!("assets/down.svg"),
                    "live" => include_str!("assets/live.svg"),
                    "reports" => include_str!("assets/reports.svg"),
                    "export" => include_str!("assets/export.svg"),
                    _ => return,
                };
                for line in svg.split("points=\"").skip(1) {
                    let points: Vec<_> = line
                        .split('"')
                        .next()
                        .unwrap_or_default()
                        .split_whitespace()
                        .filter_map(|p| {
                            let (x, y) = p.split_once(',')?;
                            Some((x.parse::<f32>().ok()?, y.parse::<f32>().ok()?))
                        })
                        .collect();
                    ln(self, &points);
                }
            }
            "timer" => {
                self.ring(x, y + 1.7 * s, 8.1 * s, w, col);
                ln(self, &[(10., 2.), (14., 2.)]);
                ln(self, &[(18., 7.), (20., 5.)]);
                ln(self, &[(12., 14.), (15., 10.)]);
            }
            "tcp" => {
                for (u, v) in [(5., 17.), (19., 17.), (12., 5.)] {
                    let (xx, yy) = xy(u, v);
                    self.ring(xx, yy, 3. * s, w, col);
                }
                ln(self, &[(12., 8.), (12., 11.)]);
                ln(self, &[(5., 14.), (5., 11.), (19., 11.), (19., 14.)]);
            }
            "pin" => {
                ln(
                    self,
                    &[
                        (15., 2.5),
                        (21.5, 9.),
                        (19., 10.),
                        (14., 15.),
                        (13.5, 19.),
                        (5., 10.5),
                        (9., 10.),
                        (14., 5.),
                        (15., 2.5),
                    ],
                );
                ln(self, &[(9., 15.), (3., 21.)]);
            }
            "settings" => {
                self.ring(x, y, 3. * s, w, col);
                let mut pts = vec![];
                for i in 0..=8 {
                    for (da, r) in [
                        (-0.39, 8.),
                        (-0.23, 8.),
                        (-0.13, 10.),
                        (0.13, 10.),
                        (0.23, 8.),
                    ] {
                        let angle = i as f32 * std::f32::consts::FRAC_PI_4 + da;
                        pts.push((x + s * r * angle.cos(), y + s * r * angle.sin()));
                    }
                }
                self.line(&pts[..41], w * 0.92, col, 255);
            }
            "cpu" => {
                boxy(self, 5., 5., 14., 14., 3.);
                boxy(self, 9., 9., 6., 6., 1.);
                for t in [9., 15.] {
                    for (u, v) in [(2., 5.), (19., 22.)] {
                        ln(self, &[(t, u), (t, v)]);
                        ln(self, &[(u, t), (v, t)]);
                    }
                }
            }
            "ram" => {
                boxy(self, 2., 6., 20., 12., 2.);
                for t in [7., 12., 17.] {
                    ln(self, &[(t, 10.), (t, 13.)]);
                }
                ln(self, &[(6., 18.), (6., 20.)]);
                ln(self, &[(18., 18.), (18., 20.)]);
            }
            "today" => {
                boxy(self, 3., 5., 18., 16., 3.);
                ln(self, &[(3., 10.), (21., 10.)]);
                for i in [8., 16.] {
                    ln(self, &[(i, 3.), (i, 7.)]);
                }
                ln(self, &[(8., 15.), (11., 15.)]);
            }
            "session" => {
                self.ring(x, y, 9. * s, w, col);
                ln(self, &[(12., 7.), (12., 12.), (16., 14.)]);
            }
            "peak" => ln(
                self,
                &[
                    (3., 17.),
                    (9., 11.),
                    (13., 15.),
                    (21., 6.),
                    (15., 6.),
                    (21., 6.),
                    (21., 12.),
                ],
            ),
            "back" => {
                ln(self, &[(20., 12.), (4., 12.)]);
                ln(self, &[(10., 6.), (4., 12.), (10., 18.)]);
            }
            "next" => ln(self, &[(9., 6.), (15., 12.), (9., 18.)]),
            "prev" => ln(self, &[(15., 6.), (9., 12.), (15., 18.)]),
            "more" => ln(self, &[(6., 9.), (12., 15.), (18., 9.)]),
            "check" => ln(self, &[(4., 12.), (10., 18.), (20., 6.)]),
            "start" => ln(self, &[(7., 4.), (20., 12.), (7., 20.), (7., 4.)]),
            "stop" => boxy(self, 5., 5., 14., 14., 2.),
            "reset" => {
                let v: Vec<_> = (0..=28)
                    .map(|i| {
                        let t = 3.85 + i as f32 * 0.18;
                        (12. + t.cos() * 8., 12. + t.sin() * 8.)
                    })
                    .collect();
                ln(self, &v);
                ln(self, &[(5., 2.), (5., 8.), (11., 8.)]);
            }
            "appearance" => {
                self.ring(x, y, 9. * s, w, col);
                for (u, v) in [(8., 10.), (12., 7.), (16., 10.), (11., 15.)] {
                    let (q, r) = xy(u, v);
                    self.dot(q, r, s * 1.4, col, 255);
                }
            }
            _ => {
                for (u, v) in [(8., 7.), (16., 17.)] {
                    ln(self, &[(3., v), (u - 3., v)]);
                    ln(self, &[(u + 3., v), (21., v)]);
                    let (x, y) = xy(u, v);
                    self.ring(x, y, 2.7 * s, w, col);
                }
            }
        }
    }
}

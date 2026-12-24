use super::*;
use rustybuzz::{
    ttf_parser::{GlyphId, OutlineBuilder},
    Face, UnicodeBuffer,
};
thread_local! {
    static FACES:[Face<'static>;6]=[
        include_bytes!("../../fonts/Inter.font").as_slice(),include_bytes!("../../fonts/InterSemi.font").as_slice(),
        include_bytes!("../../fonts/Vazir.font").as_slice(),include_bytes!("../../fonts/VazirSemi.font").as_slice(),
        include_bytes!("../../fonts/CJK.font").as_slice(),include_bytes!("../../fonts/InterLight.font").as_slice(),
    ].map(|b|Face::from_slice(b,0).expect("bundled typeface"));
}

struct Glyph<'a> {
    path: &'a mut PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}
impl OutlineBuilder for Glyph<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.x + x * self.k, self.y - y * self.k)
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.x + x * self.k, self.y - y * self.k)
    }
    fn quad_to(&mut self, u: f32, v: f32, x: f32, y: f32) {
        self.path.quad_to(
            self.x + u * self.k,
            self.y - v * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        )
    }
    fn curve_to(&mut self, u: f32, v: f32, a: f32, b: f32, x: f32, y: f32) {
        self.path.cubic_to(
            self.x + u * self.k,
            self.y - v * self.k,
            self.x + a * self.k,
            self.y - b * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        )
    }
    fn close(&mut self) {
        self.path.close()
    }
}
fn rgb(c: u32, a: u8) -> Color {
    Color::from_rgba8((c >> 16) as u8, (c >> 8) as u8, c as u8, a)
}
pub fn rr(x: f32, y: f32, w: f32, h: f32, r: f32) -> Path {
    let mut b = PathBuilder::new();
    let r = r.min(w / 2.).min(h / 2.);
    let k = r * 0.447715;
    b.move_to(x + r, y);
    b.line_to(x + w - r, y);
    b.cubic_to(x + w - k, y, x + w, y + k, x + w, y + r);
    b.line_to(x + w, y + h - r);
    b.cubic_to(x + w, y + h - k, x + w - k, y + h, x + w - r, y + h);
    b.line_to(x + r, y + h);
    b.cubic_to(x + k, y + h, x, y + h - k, x, y + h - r);
    b.line_to(x, y + r);
    b.cubic_to(x, y + k, x + k, y, x + r, y);
    b.close();
    b.finish().unwrap()
}
pub fn color(c: u32, a: u8) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(rgb(c, a));
    p
}
pub fn gradient(x: f32, y: f32, x2: f32, y2: f32, col: [(u32, u8); 2]) -> Paint<'static> {
    Paint {
        shader: LinearGradient::new(
            Point::from_xy(x, y),
            Point::from_xy(x2, y2),
            col.into_iter()
                .enumerate()
                .map(|(i, (c, a))| GradientStop::new(i as f32, rgb(c, a)))
                .collect(),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap(),
        ..Paint::default()
    }
}
pub struct Canvas {
    pub rtl: bool,
    pub pix: Pixmap,
    pub hits: Vec<Hit>,
    pub dx: f32,
    pub k: f32,
    pub cursor: (f32, f32),
    pub focus: u16,
    pub pressed: u16,
}
impl Canvas {
    pub fn new(width: u32, height: u32, k: f32) -> Self {
        Self {
            rtl: false,
            pix: Pixmap::new(width, height).unwrap(),
            dx: 0.,
            k,
            hits: vec![],
            cursor: (-1., -1.),
            focus: 0,
            pressed: 0,
        }
    }
    pub fn hit(&mut self, id: u16, b: [f32; 4]) -> bool {
        let h = Hit { id, b };
        let hot = h.contains(self.cursor) || self.focus == id;
        let mut h = h;
        h.b[0] += self.dx;
        self.hits.push(h);
        hot
    }
    pub fn fill(&mut self, path: &Path, paint: &Paint) {
        self.pix.fill_path(
            path,
            paint,
            FillRule::Winding,
            Transform::from_scale(self.k, self.k).post_translate(self.dx * self.k, 0.),
            None,
        )
    }
    pub fn stroke(&mut self, path: &Path, width: f32, c: u32, a: u8) {
        let st = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        self.pix.stroke_path(
            path,
            &color(c, a),
            &st,
            Transform::from_scale(self.k, self.k).post_translate(self.dx * self.k, 0.),
            None,
        )
    }
    pub fn line(&mut self, pts: &[(f32, f32)], width: f32, c: u32, a: u8) {
        let mut b = PathBuilder::new();
        b.move_to(pts[0].0, pts[0].1);
        for &(x, y) in &pts[1..] {
            b.line_to(x, y);
        }
        if let Some(p) = b.finish() {
            self.stroke(&p, width, c, a);
        }
    }
    pub fn rect(&mut self, b: [f32; 4], rad: f32, c: u32, a: u8) {
        let [x, y, w, h] = b;
        if w > 0. && h > 0. {
            self.fill(&rr(x, y, w, h, rad), &color(c, a));
        }
    }
    pub fn ring(&mut self, x: f32, y: f32, r: f32, w: f32, c: u32) {
        self.stroke(&PathBuilder::from_circle(x, y, r).unwrap(), w, c, 255);
    }
    pub fn dot(&mut self, x: f32, y: f32, r: f32, c: u32, a: u8) {
        self.fill(&PathBuilder::from_circle(x, y, r).unwrap(), &color(c, a));
    }
    pub fn card(&mut self, x: f32, y: f32, w: f32, h: f32) {
        let path = rr(x, y, w, h, 10.);
        self.rect([x, y + 2., w, h], 10., 0x000000, 17);
        self.fill(
            &path,
            &gradient(x, y, x + w, y + h, [(0x1b2130, 255), (0x151a26, 255)]),
        );
        self.stroke(&path, 1., 0xdbe7ff, 22);
    }
    /// Position by optical vertical center. align: 0 left, 1 center, 2 right.
    pub fn text(
        &mut self,
        x: f32,
        cy: f32,
        max: f32,
        s: &str,
        px: f32,
        semi: bool,
        col: u32,
        align: u8,
    ) -> f32 {
        self.label(x, cy, max, s, px, if semi { 2 } else { 1 }, col, align)
    }
    pub fn label(
        &mut self,
        x: f32,
        cy: f32,
        max: f32,
        s: &str,
        px: f32,
        weight: u32,
        col: u32,
        align: u8,
    ) -> f32 {
        let semi = weight == 2;
        if s.is_empty() || max <= 0. {
            return 0.;
        }
        let arab = s.chars().any(|v| matches!(v as u32, 0x600..=0x6ff));
        let cjk = s.chars().any(|v| matches!(v as u32, 0x3000..=0x9fff));
        let index = if cjk {
            4
        } else if weight == 3 {
            2
        } else if weight == 0 {
            5
        } else {
            usize::from(arab) * 2 + usize::from(semi)
        };
        FACES.with(|faces| {
            let face = &faces[index];
            // The UI translations contain ASCII acronyms and speeds within RTL labels.
            // Shape the number/unit or acronym as a left-to-right island.
            let mut text = if arab {
                let mut value = String::new();
                let mut run = String::new();
                for ch in s.chars().chain(['\0']) {
                    if (ch.is_ascii() || matches!(ch,'۰'..='۹'|'٠'..='٩')) && ch != '\0' {
                        run.push(ch);
                        continue;
                    }
                    if !run.is_empty() {
                        let core = run.trim();
                        if core.is_empty() {
                            value.push_str(&run);
                        } else {
                            value.push_str(&run[..run.len() - run.trim_start().len()]);
                            value.extend(core.chars().rev());
                            value.push_str(&run[run.trim_end().len()..]);
                        }
                        run.clear();
                    }
                    if ch != '\0' {
                        value.push(ch);
                    }
                }
                value
            } else {
                s.to_owned()
            };
            let size = px * if arab { 1.095 } else { 1. };
            let mut k = size / face.units_per_em() as f32;
            let (shaped, width) = loop {
                let mut b = UnicodeBuffer::new();
                b.push_str(&text);
                b.guess_segment_properties();
                if arab {
                    b.set_direction(rustybuzz::Direction::RightToLeft);
                }
                let shaped = rustybuzz::shape(face, &[], b);
                let advance = shaped
                    .glyph_positions()
                    .iter()
                    .map(|g| g.x_advance)
                    .sum::<i32>() as f32;
                let pixels = advance * k;
                if pixels <= max * 1.22 || text.chars().count() < 3 {
                    if pixels > max {
                        k *= max / pixels
                    }
                    break (shaped, advance * k);
                }
                let n = ((text.chars().count() as f32 * max / pixels) as usize)
                    .saturating_sub(1)
                    .max(1);
                text = text.chars().take(n).chain(['…']).collect();
            };
            let mut xpos = x - width * align as f32 / 2.;
            let base = cy + k * (face.ascender() + face.descender()) as f32 * 0.5;
            let mut p = PathBuilder::new();
            for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
                let mut g = Glyph {
                    path: &mut p,
                    x: xpos + pos.x_offset as f32 * k,
                    y: base - pos.y_offset as f32 * k,
                    k,
                };
                face.outline_glyph(GlyphId(info.glyph_id as u16), &mut g);
                xpos += pos.x_advance as f32 * k;
            }
            if let Some(path) = p.finish() {
                // The outer layout is reflected. Restore the natural glyph direction within its box.
                if self.rtl {
                    let axis = 2. * (x - width * align as f32 / 2.) + width;
                    if let Some(p) =
                        path.transform(Transform::from_scale(-1., 1.).post_translate(axis, 0.))
                    {
                        self.fill(&p, &color(col, 255));
                    }
                } else {
                    self.fill(&path, &color(col, 255));
                }
            }
            width
        })
    }
}

//! Render text into a grayscale mask, then compose a premultiplied BGRA surface.
//! Per-pixel alpha preserves the actual taskbar material between the glyphs.
use super::*;
use windows_sys::Win32::Graphics::Gdi::*;
fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    data: *mut u32,
    w: i32,
    h: i32,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}
impl Surface {
    unsafe fn new(width: i32, height: i32) -> Option<Self> {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut bmi: BITMAPINFO = zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &bmi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if bitmap.is_null() {
            DeleteDC(dc);
            return None;
        }
        let old = SelectObject(dc, bitmap);
        SetBkMode(dc, TRANSPARENT as i32);
        Some(Self {
            dc,
            bitmap,
            old,
            data: bits.cast(),
            w: width,
            h: height,
        })
    }
    unsafe fn fill(&self, x: i32, y: i32, r: i32, b: i32, color: u32) {
        let brush = CreateSolidBrush(bgr(color));
        FillRect(
            self.dc,
            &RECT {
                left: x,
                top: y,
                right: r,
                bottom: b,
            },
            brush,
        );
        DeleteObject(brush);
    }
}
pub(super) struct Geometry {
    pub y: i32,

    pub height: i32,
    pub anchor: i32,
    pub left: i32,
    pub right: i32,
    pub dpi: i32,
    pub show: bool,
}
unsafe fn rect(hwnd: HWND) -> Option<RECT> {
    let mut r = zeroed();
    (!hwnd.is_null() && GetWindowRect(hwnd, &mut r) != 0).then_some(r)
}
unsafe fn fullscreen(sw: i32, sh: i32, bar: HWND) -> bool {
    let f = GetForegroundWindow();
    if f.is_null()
        || f == bar
        || f == GetDesktopWindow()
        || f == GetShellWindow()
        || IsIconic(f) != 0
    {
        return false;
    }
    let Some(r) = rect(f) else { return false };
    if r.left > 0 || r.top > 0 || r.right < sw || r.bottom < sh {
        return false;
    }
    let mut cls = [0u16; 128];
    GetClassNameW(f, cls.as_mut_ptr(), 128);
    !matches!(
        utf16(&cls).as_str(),
        "Progman" | "WorkerW" | "Shell_TrayWnd" | "Windows.UI.Core.CoreWindow"
    ) && ((GetWindowLongW(f, GWL_STYLE) as u32 & WS_CAPTION) == 0 || (r.top == 0 && r.bottom == sh))
}
pub(super) unsafe fn geometry(o: &Options) -> Geometry {
    let sw = GetSystemMetrics(SM_CXSCREEN);
    let sh = GetSystemMetrics(SM_CYSCREEN);
    let bar = FindWindowW(w("Shell_TrayWnd").as_ptr(), null());
    let dpi = if bar.is_null() {
        GetDpiForSystem()
    } else {
        GetDpiForWindow(bar)
    }
    .clamp(96, 768) as i32;
    let d = dpi as f64 / 96.;
    let mut show = !(o.hide_full && fullscreen(sw, sh, bar));
    let mut anchor = sw - (255. * d) as i32;
    let mut band = RECT {
        left: 0,
        right: sw,
        top: sh - (42. * d) as i32,
        bottom: sh,
    };
    if let Some(r) = rect(bar) {
        let vertical = r.bottom - r.top > r.right - r.left;
        if vertical {
            // A two-line readout cannot fit inside a narrow vertical taskbar.
            anchor = if r.left > sw / 2 { r.left - 4 } else { sw - 4 };
            show &= r.right.min(sw) - r.left.max(0) > (6. * d) as i32;
        } else {
            band = r;
            band.left = band.left.max(0);
            band.right = band.right.min(sw);
            show &= r.bottom.min(sh) - r.top.max(0) > (12. * d) as i32;
            let tray = FindWindowExW(bar, null_mut(), w("TrayNotifyWnd").as_ptr(), null());
            if let Some(t) = rect(tray) {
                if t.left > sw / 2 && t.left < sw - (20. * d) as i32 {
                    anchor = t.left - (5. * d) as i32;
                } else if t.right < sw / 2 {
                    anchor = sw - (12. * d) as i32;
                }
            }
        }
        show &= IsWindowVisible(bar) != 0;
    }
    let height = if o.two {
        ((o.size as f64 + 5.) * d).round() as i32 * 2
    } else {
        ((o.size as f64 + 15.) * d).round() as i32
    };
    let height = height.min((band.bottom - band.top).max(16));
    let y = (band.top + band.bottom - height) / 2;
    Geometry {
        anchor,
        left: band.left,
        right: band.right,
        y,
        height,
        dpi,
        show,
    }
}
/// Draw on a 3x mask. Integrating coverage avoids colored subpixel fringes when
/// the shell composites the translucent, non-activating taskbar window.
pub(super) unsafe fn overlay(a: &App, g: &Geometry, o: &Options) {
    if o.face == 3 {
        let light = match o.theme {
            1 => false,
            2 => true,
            _ => a.light,
        };
        let mut pix = ui::taskbar(
            &a.meter,
            *o,
            [a.cpu_pct, a.ram_pct],
            light,
            g.height as u32,
            g.dpi as f32 / 96.,
        );
        let width = pix.width() as i32;
        let x = taskbar_x(
            g.left,
            g.right,
            g.anchor,
            width,
            (o.offset as f64 * g.dpi as f64 / 96.).round() as i32,
        );
        if let Some(c) = Surface::new(width, g.height) {
            for p in pix.data_mut().chunks_exact_mut(4) {
                p.swap(0, 2)
            }
            std::ptr::copy_nonoverlapping(pix.data().as_ptr(), c.data.cast(), pix.data().len());
            present(a, g, &c, x);
        }
        return;
    }
    const S: i32 = 3;
    let p = |n: i32| ((n * g.dpi + 48) / 96).max(1);
    let h = g.height;
    let row = if o.two { h / 2 } else { h };
    let font_px = p(o.size as i32).min(row * 4 / 5);
    let font = CreateFontW(
        -font_px * S,
        0,
        0,
        0,
        [300, 400, 600][o.weight as usize],
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        0,
        0,
        ANTIALIASED_QUALITY as u32,
        0,
        w(FONTS[o.face as usize]).as_ptr(),
    );
    let dc = CreateCompatibleDC(null_mut());
    if dc.is_null() {
        DeleteObject(font);
        return;
    }
    let old = SelectObject(dc, font);
    let measure = |s: &str| {
        let data = w(s);
        let mut sz = zeroed();
        GetTextExtentPoint32W(dc, data.as_ptr(), (data.len() - 1) as i32, &mut sz);
        (sz.cx + S - 1) / S
    };
    let rate = measure(if o.units == 2 {
        "88.8 MiB/s"
    } else {
        "88.8 MB/s"
    })
    .max(measure("1023 B/s"))
        + p(2);
    let stats_w = if o.stats {
        measure("RAM 100%").max(measure("CPU 100%")) + p(12)
    } else {
        0
    };
    let stats = stats_w * if o.two { 1 } else { 2 };
    let sector = rate + p(26);
    let width = stats + sector * if o.two { 1 } else { 2 };
    let x = taskbar_x(
        g.left,
        g.right,
        g.anchor,
        width,
        (o.offset as f64 * g.dpi as f64 / 96.).round() as i32,
    );
    SelectObject(dc, old);
    DeleteDC(dc);
    let Some(mask) = Surface::new(width * S, h * S) else {
        DeleteObject(font);
        return;
    };
    let old = SelectObject(mask.dc, font);
    mask.fill(0, 0, mask.w, mask.h, 0);
    SetTextColor(mask.dc, 0xffffff);
    let pen = CreatePen(PS_SOLID, (font_px * S / 9).max(2), 0xffffff);
    let brush = CreateSolidBrush(0xffffff);
    let op = SelectObject(mask.dc, pen);
    let ob = SelectObject(mask.dc, brush);
    for i in 0..2 {
        let y = if o.two { i as i32 * row } else { 0 };
        let dx = if o.two { 0 } else { i as i32 };
        let text = |l, r, s: &str| {
            let mut area = RECT {
                left: l * S,
                right: r * S,
                top: y * S,
                bottom: (y + row) * S,
            };
            DrawTextW(
                mask.dc,
                w(s).as_ptr(),
                -1,
                &mut area,
                DT_SINGLELINE | DT_VCENTER | DT_RIGHT | DT_NOPREFIX,
            );
        };
        if o.stats {
            let value = [a.cpu_pct, a.ram_pct][i]
                .map(|n| format!("{n}%"))
                .unwrap_or_else(|| "—".into());
            text(
                dx * stats_w,
                (dx + 1) * stats_w - p(5),
                &format!("{}  {}", ["CPU", "RAM"][i], value),
            );
        }
        let i = o.order()[i];
        let start = stats + dx * sector;
        text(start + p(17), start + sector - p(8), &a.meter.display(i, o));
        let unit = (font_px as f64 / 11.).max(0.75);
        let direction = if i == 0 { 1. } else { -1. };
        let pts = [(0., -5.), (0., 5.), (-4., 1.), (0., 5.), (4., 1.)].map(|(u, v)| POINT {
            x: ((start + p(10)) as f64 * 3. + u * unit * 3.).round() as i32,
            y: ((y as f64 + row as f64 / 2.) * 3. + direction * v * unit * 3.).round() as i32,
        });
        Polyline(mask.dc, pts.as_ptr(), 5);
    }
    SelectObject(mask.dc, op);
    SelectObject(mask.dc, ob);
    SelectObject(mask.dc, old);
    DeleteObject(brush);
    DeleteObject(pen);
    DeleteObject(font);
    GdiFlush();
    let Some(c) = Surface::new(width, h) else {
        return;
    };
    let light = match o.theme {
        1 => false,
        2 => true,
        _ => a.light,
    };
    let (bg, line, fg) = if light {
        (0xf5f8fa, 0xced9e0, 0x344456)
    } else {
        (0x121825, 0x364053, 0xd7e3e9)
    };
    let input = std::slice::from_raw_parts(mask.data, (mask.w * mask.h) as usize);
    let out = std::slice::from_raw_parts_mut(c.data, (width * h) as usize);
    let radius = p(6).min(h / 2) as f64;
    for y in 0..h {
        for xx in 0..width {
            let mut sum = 0u32;
            for k in 0..S {
                let b = ((y * S + k) * mask.w + xx * S) as usize;
                sum += (input[b] & 255) + (input[b + 1] & 255) + (input[b + 2] & 255);
            }
            let intensity = (sum + 4) / 9;
            let second = if o.two {
                y >= row
            } else {
                xx >= stats + sector
            };
            let col = if xx < stats {
                fg
            } else {
                o.colors[o.order()[second as usize]]
            };
            let divider = (if o.two {
                y == row && xx >= p(5) && xx < width - p(5)
            } else {
                xx == stats + sector && y > p(3) && y < h - p(3)
            }) || (stats > 0 && xx == stats && y > p(3) && y < h - p(3));
            let mut base = bg;
            let mut coverage = 1f64;
            if o.panel {
                let dx = (radius - xx.min(width - 1 - xx) as f64 - 0.5).max(0.);
                let dy = (radius - y.min(h - 1 - y) as f64 - 0.5).max(0.);
                let distance = radius - dx.hypot(dy);
                coverage = (distance + 0.5).clamp(0., 1.);
                if divider || distance < 1. {
                    base = line;
                }
            }
            let mut pixel = masked_pixel(intensity, col, base, o.panel);
            if coverage < 1. {
                pixel = u32::from_le_bytes(
                    pixel
                        .to_le_bytes()
                        .map(|v| (v as f64 * coverage).round() as u8),
                );
            }
            out[(y * width + xx) as usize] = pixel;
        }
    }
    present(a, g, &c, x);
}
unsafe fn present(a: &App, g: &Geometry, c: &Surface, x: i32) {
    let (width, h) = (c.w, c.h);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    UpdateLayeredWindow(
        a.hwnd,
        null_mut(),
        &POINT { x, y: g.y },
        &SIZE { cx: width, cy: h },
        c.dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    );
}

pub(super) unsafe fn dashboard(a: &mut App, dc: HDC) {
    let mut r: RECT = zeroed();
    if GetClientRect(a.dash, &mut r) == 0 || r.right < 1 || r.bottom < 1 || IsIconic(a.dash) != 0 {
        return;
    }
    let (w, h) = (r.right, r.bottom);
    let model = ui::Model {
        meter: &a.meter,
        opt: a.preview.unwrap_or(a.opt),
        cpu: a.cpu_pct,
        ram: a.ram_pct,
        page: a.page,
        tcp: &a.tcp,
        tcp_page: a.tcp_page,
        settings: a.preview.is_some(),
        adapters: &a.choices,
    };
    let mut c = ui::render(&model, &a.ui, w as u32, h as u32);
    a.ui.hits = c.hits;
    for p in c.pix.data_mut().chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    let mut bmi: BITMAPINFO = zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    StretchDIBits(
        dc,
        0,
        0,
        w,
        h,
        0,
        0,
        w,
        h,
        c.pix.data().as_ptr().cast(),
        &bmi,
        DIB_RGB_COLORS,
        SRCCOPY,
    );
}

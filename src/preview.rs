//! Headless renderer with deterministic demo counters. Excluded from Windows.
use crate::{core::*, ui::*};
pub fn save(path: &str, p: &tiny_skia::Pixmap) {
    let f = std::fs::File::create(path).unwrap();
    let mut enc = png::Encoder::new(f, p.width(), p.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(p.data())
        .unwrap();
}
pub fn run() {
    icon();
    let mut m = Meter {
        day: 20261222,
        hour: 15,
        active: vec![1],
        valid: true,
        rates: [24600000., 5320000.],
        today: [3910000000, 913000000],
        session: [1130000000, 274000000],
        ..Meter::default()
    };
    m.links.push(Link {
        name: "Ethernet".into(),
        id: 1,
        up: true,
        ..Link::default()
    });
    for i in 0..60 {
        let x = i as f64;
        let pulse = |a: f64, b: f64| (-((x - a) / b).powi(2)).exp();
        let d = 8.3
            + 7. * pulse(6., 3.)
            + 12. * pulse(14., 2.)
            + 17. * pulse(19., 4.)
            + 8. * pulse(31., 3.)
            + 21. * pulse(39., 3.)
            + 14. * pulse(44., 4.)
            + 17. * pulse(55., 5.)
            + (1.9 * x).sin()
            + (0.8 * x).sin() * 2.;
        let u = 2.3
            + 3. * pulse(6., 3.)
            + 5. * pulse(16., 3.)
            + 3. * pulse(25., 3.)
            + 5. * pulse(38., 4.)
            + 3. * pulse(51., 5.)
            + (1.3 * x).cos() * 0.7;
        m.history.push_back([d * 1e6, u * 1e6]);
    }
    *m.history.back_mut().unwrap() = m.rates;
    m.timer.elapsed = 734.;
    m.timer.bytes = m.session;
    m.timer.peak = [28750330., 7503000.];
    for i in 0..=15 {
        m.hours[i] = [
            (i * 25714143 % 73350000) as u64,
            (i * 3020013 % 13000000) as u64,
        ];
    }
    let tcp = [
        "Browser",
        "Cloud sync",
        "Music",
        "Terminal",
        "System",
        "Chat",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, n)| (n.to_owned(), 2300 + i as u32, 12 - i as u32))
    .collect::<Vec<_>>();
    let mut ui = Interaction {
        startup: true,
        ..Interaction::default()
    };
    m.gpu = [Some(24), Some(1578)];
    for (i, p) in m.history.iter().enumerate() {
        let t = i as f64;
        ui.desk.samples.push_back([
            p[0],
            p[1],
            p[0] / 750000.,
            10. + (t * 0.5).sin() * 8. + p[1] / 540000.,
            46. + (t * 0.13).cos() * 3.,
            1278. + t * 5.,
        ]);
    }
    ui.desk.processes = tcp
        .iter()
        .enumerate()
        .map(|(i, p)| {
            (
                p.0.clone(),
                34. / (i + 1) as f64,
                1375731712 / (i + 1) as u64,
                Some(11. / (i + 1) as f64),
            )
        })
        .collect();
    ui.desk.ping = Some(12);
    ui.desk.solar = true;
    ui.desk.first = 5;
    ui.desk.period = 5;
    ui.desk.period_dates(m.day);
    for i in 0..15 {
        ui.desk.days.insert(
            m.day - i,
            [3910000000 / (i + 1) as u64, 913000000 / (i + 1) as u64],
        );
    }
    let mut v = Model {
        meter: &m,
        opt: Options::default(),
        cpu: Some(18),
        ram: Some(46),
        page: 0,
        tcp: &tcp,
        tcp_page: 0,
        settings: false,
        adapters: &[(0, "Automatic".into()), (1, "Ethernet".into())],
    };
    let mut demo = v.opt;
    demo.extra.graph = 2;
    demo.extra.arrows = 2;
    demo.extra.level = true;
    save(
        "advanced.png",
        &taskbar(&m, demo, [None, None], false, 54, 2.),
    );
    v.opt.upload_first = true;
    v.settings = true;
    v.opt.lang = 7;
    save("order-fa.png", &render(&v, &ui, W as u32, H as u32).pix);
    v.opt.lang = 0;
    save("order-en.png", &render(&v, &ui, W as u32, H as u32).pix);
    save(
        "upload-first.png",
        &taskbar(&m, v.opt, [None, None], false, 54, 2.),
    );
    v.settings = false;
    save("upload-live.png", &render(&v, &ui, W as u32, H as u32).pix);
    v.opt.upload_first = false;
    for i in 0..8 {
        v.page = i.min(3);
        v.settings = i >= 4;
        ui.pref_page = i.saturating_sub(4);
        if i == 0 {
            save("preview.png", &render(&v, &ui, 1308, 930).pix);
            save(
                "taskbar.png",
                &taskbar(&m, v.opt, [Some(17), Some(46)], false, 54, 2.),
            );
        }
        v.opt.lang = 7;
        v.opt.extra.solar = true;
        save(
            &format!("samplefa{i}.png"),
            &render(&v, &ui, W as u32, H as u32).pix,
        );
        v.opt.lang = 0;
        v.opt.extra.solar = false;
        let c = render(&v, &ui, W as u32, H as u32);
        save(&format!("sample{i}.png"), &c.pix);
    }
    v.opt.lang = 7;
    v.opt.extra.solar = true;
    for i in [0, 4, 5, 6, 7, 10, 11, 12, 13] {
        v.settings = i >= 10;
        v.page = i;
        ui.pref_page = 3;
        ui.desk.section = i.saturating_sub(10);
        save(
            &format!("new{i}.png"),
            &render(&v, &ui, W as u32, H as u32).pix,
        );
    }
    v.settings = false;
    v.page = 10;
    let h = &mut ui.desk.hub;
    h.init(m.day, true);
    h.holidays = crate::calendar::holidays_1405();
    h.apps.pct = 100;
    h.cfg.flags |= crate::center::PROBE;
    h.cfg.targets = [
        u32::from_be_bytes([192, 0, 2, 1]),
        u32::from_be_bytes([203, 0, 113, 2]),
    ];
    h.days = ui.desk.days.clone();
    h.cfg.plans[0].start = m.day - 21;
    h.cfg.plans[0].gb = 25;
    h.cfg.plans[0].price = 2000000;
    h.hours = h
        .days
        .iter()
        .map(|(&date, &[a, b])| (date * 100 + 14, a + b))
        .collect();
    for (j, q) in h.q.iter_mut().enumerate() {
        for n in 0..120 {
            q.push(Some(7 + 22 * j as u32 + (n * 17 % 23) as u32), n);
        }
    }
    h.apps.enabled = true;
    h.apps.etw = true;
    h.apps.ranges = crate::traffic::Ranges::read(include_str!("ir.txt")).unwrap();
    for (i, name) in ["Browser", "Cloud sync", "Video call", "Mail"]
        .iter()
        .enumerate()
    {
        let n = 1 << i;
        h.apps.rows.insert(
            name.to_string(),
            crate::traffic::Usage {
                bytes: [1420000000 / n, 27000000 / n],
                rate: [18e6 / n as f64, 3e6 / n as f64],
                matched: 900000000 / n,
                other: 547000000 / n,
            },
        );
    }
    h.apps.seen = 17;
    h.cfg.pct = 50;
    h.apps.pct = 50;
    h.domestic = h.hours.iter().map(|(k, n)| (*k, *n / 3)).collect();
    h.cfg.bills[0] = 1200000;
    for i in 0..10 {
        ui.desk.hub.tab = i;
        save(
            &format!("center{i}.png"),
            &render(&v, &ui, W as u32, H as u32).pix,
        );
    }
    ui.desk.hub.finding = true;
    save("search.png", &render(&v, &ui, W as u32, H as u32).pix);
    ui.desk.hub.finding = false;
    ui.desk.hub.cfg.theme = 1;
    v.page = 0;
    save("light.png", &render(&v, &ui, W as u32, H as u32).pix);
}
fn icon() {
    let sizes = [16u32, 20, 24, 32, 40, 48, 64, 128];
    let mut header = vec![0, 0, 1, 0, sizes.len() as u8, 0];
    let mut images = Vec::new();
    for n in sizes {
        let mut c = Canvas::new(n, n, n as f32 / 32.);
        c.logo(0., 0., 32.);
        let mask = n.div_ceil(32) * 4 * n;
        let len = 40 + n * n * 4 + mask;
        header.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
        header.extend(len.to_le_bytes());
        header.extend((6 + sizes.len() as u32 * 16 + images.len() as u32).to_le_bytes());
        for d in [40, n, n * 2, 0x00200001, 0, n * n * 4, 0, 0, 0, 0] {
            images.extend(d.to_le_bytes());
        }
        for row in c.pix.pixels().chunks_exact(n as usize).rev() {
            for p in row {
                let q = p.demultiply();
                images.extend([q.blue(), q.green(), q.red(), q.alpha()]);
            }
        }
        images.resize(images.len() + mask as usize, 0);
    }
    header.extend(images);
    std::fs::write("navaa.ico", header).unwrap();
}

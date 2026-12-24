pub fn read(body: &str, fahrenheit: bool) -> Option<String> {
    fn visit(v: &serde_json::Value, out: &mut Vec<String>, fahrenheit: bool, device: &str) {
        let name = v["Text"].as_str().unwrap_or_default();
        let value = v["Value"].as_str().unwrap_or_default();
        let device = if v["ImageURL"].as_str().is_some_and(|u| {
            ["hdd", "ssd", "battery", "storage", "nvme"]
                .iter()
                .any(|key| u.to_lowercase().contains(key))
        }) {
            name
        } else {
            device
        };
        if value.ends_with(" RPM")
            || [
                "Remaining Life",
                "Drive Life Remaining",
                "Available Spare",
                "Estimated Remaining Life",
                "Critical Warning",
                "Battery Health",
                "Degradation Level",
                "Full Charge Capacity",
                "Design Capacity",
                "Drive Remaining Life",
                "Percentage Used",
                "Wear Level",
                "Charge Level",
                "Discharge Rate",
                "Charge Rate",
                "Remaining Capacity",
                "Full Charged Capacity",
                "Designed Capacity",
                "Battery Voltage",
                "Battery Level",
            ]
            .iter()
            .any(|k| name.eq_ignore_ascii_case(k))
            || ((name.starts_with("CPU") || name.starts_with("GPU"))
                && (value.ends_with("°C")
                    || value.ends_with(" W")
                    || value.ends_with("°F")
                    || value.ends_with(" MHz")
                    || value.ends_with(" GHz")))
        {
            let mut text = value.to_string();
            if fahrenheit && value.ends_with("°C") {
                if let Ok(c) = value
                    .trim_end_matches("°C")
                    .trim()
                    .replace(',', ".")
                    .parse::<f32>()
                {
                    text = format!("{:.1} °F", c * 1.8 + 32.)
                }
            }
            let line = if !device.is_empty() {
                format!("{device} · {name}   {text}")
            } else {
                format!("{name}   {text}")
            };
            out.push(line);
        }
        if let Some(items) = v["Children"].as_array() {
            for child in items {
                visit(child, out, fahrenheit, device);
            }
        }
    }

    let mut lines = Vec::new();
    visit(
        &serde_json::from_str(body).ok()?,
        &mut lines,
        fahrenheit,
        "",
    );
    let mut caps = std::collections::BTreeMap::<String, [f64; 2]>::new();
    for l in &lines {
        if let Some((label, value)) = l.split_once("   ") {
            let (device, k) = label.rsplit_once(" · ").unwrap_or(("Battery", label));
            let i = match k {
                "Full Charged Capacity" | "Full Charge Capacity" => 0,
                "Designed Capacity" | "Design Capacity" => 1,
                _ => continue,
            };
            let mut fields = value.split_whitespace();
            let Ok(mut n) = fields
                .next()
                .unwrap_or_default()
                .replace(',', ".")
                .parse::<f64>()
            else {
                continue;
            };
            match fields.next() {
                Some("mWh") => {}
                Some("Wh") => n *= 1000.,
                _ => continue,
            }
            caps.entry(device.into()).or_default()[i] = n;
        }
    }
    for (device, [full, design]) in caps {
        if full > 0. && design > 0. {
            lines.insert(
                0,
                format!("{device} · Battery health   {:.1} %", 100. * full / design),
            );
        }
    }
    (!lines.is_empty()).then(|| lines.join("\r\n"))
}
#[test]
fn battery() {
    let r=read(r#"{"Text":"Battery A","ImageURL":"battery.png","Children":[{"Text":"Design Capacity","Value":"50 Wh"},{"Text":"Full Charged Capacity","Value":"42000 mWh"},{"Text":"Discharge Rate","Value":"10 W"},{"Text":"CPU Package","Value":"50 °C"}]}"#,true).unwrap();
    assert!(r.contains("84.0 %") && r.contains("10 W") && r.contains("122.0 °F"));
    let r=read(r#"{"Text":"disk 1","ImageURL":"ssd.png","Children":[{"Text":"Remaining Life","Value":"94 %"}]}"#,false).unwrap();
    assert!(r.contains("disk 1 · Remaining Life   94 %"));
}

// Offline numeric reports only. No arbitrary strings or formulas are embedded.
use crate::calendar::{fmt, Days};
use std::fmt::Write;
fn zip(files: &[(&str, &str)]) -> Vec<u8> {
    fn put(b: &mut Vec<u8>, n: usize, len: usize) {
        b.extend_from_slice(&n.to_le_bytes()[..len]);
    }
    let mut b = vec![];
    let mut directory = vec![];
    for &(name, data) in files {
        let offset = b.len();
        let mut crc = 0xffffffffu32;
        for c in data.bytes() {
            crc ^= c as u32;
            for _ in 0..8 {
                crc = (crc >> 1) ^ if crc & 1 == 1 { 0xedb88320 } else { 0 }
            }
        }
        for central in [false, true] {
            let dest = if central { &mut directory } else { &mut b };
            if central {
                put(dest, 0x02014b50, 4);
                put(dest, 20, 2)
            } else {
                put(dest, 0x04034b50, 4)
            }
            for n in [20, 0, 0, 0, 33] {
                put(dest, n, 2)
            }
            for n in [(!crc) as usize, data.len(), data.len()] {
                put(dest, n, 4)
            }
            put(dest, name.len(), 2);
            put(dest, 0, 2);
            if central {
                for _ in 0..5 {
                    put(dest, 0, 2)
                }
                put(dest, offset, 4)
            }
            dest.extend(name.as_bytes());
        }
        b.extend(data.as_bytes());
    }
    let start = b.len();
    b.extend(&directory);
    put(&mut b, 0x06054b50, 4);
    put(&mut b, 0, 4);
    for _ in 0..2 {
        put(&mut b, files.len(), 2)
    }
    put(&mut b, directory.len(), 4);
    put(&mut b, start, 4);
    put(&mut b, 0, 2);
    b
}
pub fn xlsx(days: &Days) -> Vec<u8> {
    let mut body=r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="5" width="22" customWidth="1"/></cols><sheetData><row>"#.to_owned();
    for h in [
        "Gregorian",
        "Solar Hijri",
        "Download bytes",
        "Upload bytes",
        "Total bytes",
    ] {
        write!(body, r#"<c t="inlineStr"><is><t>{h}</t></is></c>"#).unwrap()
    }
    body += "</row>";
    for (&day, &[a, b]) in days {
        body += "<row>";
        for v in [false, true] {
            write!(
                body,
                r#"<c t="inlineStr"><is><t>{}</t></is></c>"#,
                fmt(day, v)
            )
            .unwrap()
        }
        for n in [a, b, a.saturating_add(b)] {
            write!(body, "<c><v>{n}</v></c>").unwrap()
        }
        body += "</row>"
    }
    body += "</sheetData></worksheet>";
    zip(&[
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Navaa" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
        ("xl/worksheets/sheet1.xml", &body),
    ])
}
pub fn pdf(days: &Days) -> Vec<u8> {
    let rows = days.iter().collect::<Vec<_>>();
    let pages = rows.len().div_ceil(32);
    let kids = (0..pages)
        .map(|i| format!("{} 0 R ", 4 + 2 * i))
        .collect::<String>();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {pages} >>"),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>".into(),
    ];
    let sum: u128 = days.values().map(|a| a[0] as u128 + a[1] as u128).sum();
    for (i, chunk) in rows.chunks(32).enumerate() {
        let mut stream=format!("0.05 0.10 0.17 rg 0 738 595 104 re f 0.37 0.96 0.8 rg BT /F 22 Tf 36 795 Td (NAVAA    /    Data usage) Tj ET 1 1 1 rg BT /F 11 Tf 36 761 Td ({} recorded days    |    {} bytes    |    Page {} of {}) Tj ET\n",rows.len(),sum,i+1,pages);
        stream+="0.08 0.2 0.28 rg BT /F 10 Tf 36 707 Td (Gregorian     Solar Hijri        Download          Upload           Total) Tj ET\n";
        for (j, &(&day, &[a, b])) in chunk.iter().enumerate() {
            let y = 680 - j * 20;
            if j % 2 == 0 {
                writeln!(stream, "0.93 0.97 0.98 rg 30 {} 535 20 re f", y - 6).unwrap()
            }
            writeln!(
                stream,
                "0.1 0.16 0.25 rg BT /F 10 Tf 36 {y} Td ({}    {}   {:>14}  {:>14}  {:>14}) Tj ET",
                fmt(day, false),
                fmt(day, true),
                a,
                b,
                a.saturating_add(b)
            )
            .unwrap();
        }
        stream += "BT /F 9 Tf 36 27 Td (Local dates  /  All volumes in bytes) Tj ET\n";
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F 3 0 R >> >> /Contents {} 0 R >>",5+2*i));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }
    let mut pdf = "%PDF-1.4\n".to_owned();
    let mut offsets = String::new();
    for (i, obj) in objects.iter().enumerate() {
        writeln!(offsets, "{:010} 00000 n ", pdf.len()).unwrap();
        writeln!(pdf, "{} 0 obj\n{}\nendobj", i + 1, obj).unwrap();
    }
    let start = pdf.len();
    let n = objects.len() + 1;
    write!(pdf,"xref\n0 {n}\n0000000000 65535 f \n{offsets}trailer\n<< /Size {n} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n").unwrap();
    pdf.into_bytes()
}
#[cfg(test)]
mod tests {
    #[test]
    fn export() {
        let data = crate::calendar::Days::from_iter((0..65).map(|i| {
            (
                crate::calendar::from_ord(crate::core::ordinal(20250320) + i),
                [100, 25],
            )
        }));
        let a = super::xlsx(&data);
        let b = super::pdf(&data);
        assert!(a.starts_with(b"PK"));
        assert!(b.starts_with(b"%PDF"));
        if let Ok(root) = std::env::var("NAVAA_TEST_EXPORT") {
            std::fs::write(format!("{root}/test.xlsx"), a).unwrap();
            std::fs::write(format!("{root}/test.pdf"), b).unwrap();
        }
    }
}

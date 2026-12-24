use super::*;
use windows_sys::Win32::{
    NetworkManagement::{IpHelper::*, Ndis::IfOperStatusUp},
    System::{Registry::*, SystemInformation::*},
};

pub(super) const KEY: &str = r"Software\NavaaSpeed";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ENTRY: &str = "NavaaSpeed";
pub(super) unsafe fn string(key: &str, name: &str) -> Option<String> {
    let mut buf = vec![
        0u16;
        if matches!(name, "Recent" | "WiFiUsage") {
            24576
        } else {
            2048
        }
    ];
    let mut n = buf.len() as u32 * 2;
    if RegGetValueW(
        HKEY_CURRENT_USER,
        w(key).as_ptr(),
        w(name).as_ptr(),
        RRF_RT_REG_SZ,
        null_mut(),
        buf.as_mut_ptr().cast(),
        &mut n,
    ) == 0
    {
        Some(utf16(&buf))
    } else {
        None
    }
}
pub(super) unsafe fn put(key: &str, name: &str, value: &str) -> bool {
    let s = w(value);
    RegSetKeyValueW(
        HKEY_CURRENT_USER,
        w(key).as_ptr(),
        w(name).as_ptr(),
        REG_SZ,
        s.as_ptr().cast(),
        (s.len() * 2) as u32,
    ) == 0
}
pub(super) unsafe fn starts() -> bool {
    string(RUN, ENTRY).is_some()
}
pub(super) unsafe fn set_start(on: bool) -> bool {
    if !on {
        let rc = RegDeleteKeyValueW(HKEY_CURRENT_USER, w(RUN).as_ptr(), w(ENTRY).as_ptr());
        return rc == 0 || rc == ERROR_FILE_NOT_FOUND;
    }
    let Ok(path) = std::env::current_exe() else {
        return false;
    };
    let cmd = format!("\"{}\" --startup", path.display());
    cmd.encode_utf16().count() < 260 && put(RUN, ENTRY, &cmd)
}
pub(super) unsafe fn light() -> bool {
    let mut val = 0u32;
    let mut len = 4;
    let key = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    RegGetValueW(
        HKEY_CURRENT_USER,
        w(key).as_ptr(),
        w("SystemUsesLightTheme").as_ptr(),
        RRF_RT_REG_DWORD,
        null_mut(),
        (&mut val as *mut u32).cast(),
        &mut len,
    ) == 0
        && val == 1
}
impl Options {
    pub unsafe fn load() -> Self {
        let saved = string(KEY, "Display").unwrap_or_default();
        let mut o = Self::parse(&saved);
        if !saved.split_whitespace().any(|n| n.starts_with("lang=")) {
            let lang = string(KEY, "SetupLanguage").unwrap_or_default();
            o.lang = [
                "1033", "1036", "1031", "2052", "1041", "1049", "1025", "1065",
            ]
            .iter()
            .position(|&v| v == lang)
            .unwrap_or(0) as u32;
        }
        if o.lang == 7 && !saved.contains("solar=") {
            o.extra.solar = true;
            o.extra.first = 5;
        }
        o
    }
    pub unsafe fn save(&self) -> bool {
        put(KEY, "Display", &self.encode())
    }
}
pub(super) unsafe fn clock() -> (u32, usize, u16) {
    let mut t: SYSTEMTIME = zeroed();
    GetLocalTime(&mut t);
    (
        t.wYear as u32 * 10000 + t.wMonth as u32 * 100 + t.wDay as u32,
        t.wHour as usize,
        t.wMinute,
    )
}
pub(super) unsafe fn day() -> u32 {
    clock().0
}
pub(super) unsafe fn restore() -> Meter {
    let mut m = Meter {
        day: day(),
        ..Meter::default()
    };
    let data = string(KEY, "Today").unwrap_or_default();
    let mut it = data.split_whitespace();
    let saved: u32 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut totals = [0u64; 2];
    for n in &mut totals {
        *n = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    }
    let mut recent = string(KEY, "Recent").unwrap_or_default();
    if saved == m.day {
        m.today = totals;
        m.alert_mb = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
    } else if saved > 0 && saved < m.day {
        recent = format!("{} {} {};{}", saved, totals[0], totals[1], recent);
    }
    let x = Options::load().extra;
    m.reset_day = x.billing;
    m.solar = x.solar;
    m.first = x.first;
    if crate::calendar::cycle(saved, m.reset_day, m.solar) == m.start() {
        let mut meta = data.split_whitespace().skip(4);
        m.month_alert = meta.next().and_then(|v| v.parse().ok()).unwrap_or_default();
        if saved == m.day {
            for x in m.hours.iter_mut().flatten() {
                *x = meta.next().and_then(|v| v.parse().ok()).unwrap_or_default();
            }
        }
    }
    m.load_recent(&recent);
    m
}
pub(super) unsafe fn flush(m: &Meter) {
    put(KEY, "Recent", &m.encode_recent());
    put(
        KEY,
        "Today",
        &format!(
            "{} {} {} {} {} {}",
            m.day,
            m.today[0],
            m.today[1],
            m.alert_mb,
            m.month_alert,
            m.hours
                .iter()
                .flatten()
                .map(u64::to_string)
                .collect::<Vec<_>>()
                .join(" ")
        ),
    );
}
pub(super) unsafe fn links() -> Vec<Link> {
    let mut table = null_mut();
    if GetIfTable2(&mut table) != 0 || table.is_null() {
        return vec![];
    }
    let mut items = Vec::new();
    let rows = std::slice::from_raw_parts(
        std::ptr::addr_of!((*table).Table).cast::<MIB_IF_ROW2>(),
        (*table).NumEntries as usize,
    );
    for a in rows {
        let bits = a.InterfaceAndOperStatusFlags._bitfield;
        if a.Type == IF_TYPE_SOFTWARE_LOOPBACK || bits & 2 != 0 {
            continue;
        }
        let id = u128::from_le_bytes(std::mem::transmute::<windows_sys::core::GUID, [u8; 16]>(
            a.InterfaceGuid,
        ));
        let name = utf16(&a.Alias);
        items.push(Link {
            id: if id == 0 {
                a.InterfaceLuid.Value as u128
            } else {
                id
            },
            name: if name.is_empty() {
                utf16(&a.Description)
            } else {
                name
            },
            up: a.OperStatus == IfOperStatusUp,
            hardware: bits & 1 != 0
                && a.Type != IF_TYPE_TUNNEL
                && a.Type != 23
                && !tunnel_name(&format!("{} {}", utf16(&a.Alias), utf16(&a.Description))),
            preferred: false,
            bytes: [a.InOctets, a.OutOctets],
        });
    }
    {
        // Local route lookup only. The documentation-only destination receives no packets.
        let mut best = 0;
        if GetBestInterface(u32::from_ne_bytes([192, 0, 2, 1]), &mut best) == 0 {
            if let Some(row) = rows.iter().find(|a| a.InterfaceIndex == best) {
                let id = u128::from_le_bytes(std::mem::transmute::<
                    windows_sys::core::GUID,
                    [u8; 16],
                >(row.InterfaceGuid));
                for item in &mut items {
                    item.preferred = item.id == id;
                }
            }
        }
    }
    FreeMibTable(table.cast());
    items.sort_by_key(|a| (!a.up, !a.hardware, a.id));
    items
}
pub(super) unsafe fn cpu() -> Option<[u64; 3]> {
    let mut t: [FILETIME; 3] = zeroed();
    if GetSystemTimes(&mut t[0], &mut t[1], &mut t[2]) == 0 {
        return None;
    }
    Some(t.map(|v| ((v.dwHighDateTime as u64) << 32) | v.dwLowDateTime as u64))
}
pub(super) unsafe fn ram() -> Option<u32> {
    let mut x: MEMORYSTATUSEX = zeroed();
    x.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
    (GlobalMemoryStatusEx(&mut x) != 0).then_some(x.dwMemoryLoad)
}

// Local TCP snapshot only, grouped by owning process. Avoid collecting peer
// addresses. No remote lookups or background connection log.
pub(super) unsafe fn connections() -> Vec<(String, u32, u32)> {
    scan_tcp(None, None)
}
pub(super) unsafe fn tcp_rows(hosts: &mut Vec<(u32, String)>) -> Vec<(String, u32, u32)> {
    scan_tcp(Some(hosts), None)
}
type Flow = (u32, Vec<u32>, std::net::IpAddr, [u64; 2]);
unsafe fn scan_tcp(
    mut hosts: Option<&mut Vec<(u32, String)>>,
    mut stats: Option<(&mut Vec<Flow>, &mut usize)>,
) -> Vec<(String, u32, u32)> {
    use std::collections::BTreeMap;
    let mut counts = BTreeMap::<u32, u32>::new();
    for family in [2, 23] {
        let mut size = 0;
        GetExtendedTcpTable(null_mut(), &mut size, 0, family, TCP_TABLE_OWNER_PID_ALL, 0);
        if !(4..=64_000_000).contains(&size) {
            continue;
        }
        let mut buf = vec![0u32; (size as usize).div_ceil(4)];
        if GetExtendedTcpTable(
            buf.as_mut_ptr().cast(),
            &mut size,
            0,
            family,
            TCP_TABLE_OWNER_PID_ALL,
            0,
        ) != 0
        {
            continue;
        }
        let row = if family == 2 {
            size_of::<MIB_TCPROW_OWNER_PID>()
        } else {
            size_of::<MIB_TCP6ROW_OWNER_PID>()
        } / 4;
        for r in buf[1..].chunks_exact(row).take(buf[0] as usize) {
            let (status, pid) = if family == 2 {
                let a = std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCPROW_OWNER_PID>());
                (a.dwState, a.dwOwningPid)
            } else {
                let a = std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCP6ROW_OWNER_PID>());
                (a.dwState, a.dwOwningPid)
            };
            if status == 5 && pid != 0 {
                *counts.entry(pid).or_default() += 1;
                if let Some((out, denied)) = stats.as_mut() {
                    match e_stats(family, r) {
                        Ok(Some((ip, b))) => out.push((pid, r.to_vec(), ip, b)),
                        Err(()) => **denied += 1,
                        _ => (),
                    }
                }
                if let Some(hosts) = hosts.as_mut() {
                    let addr = if family == 2 {
                        let a = std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCPROW_OWNER_PID>());
                        format!(
                            "{}:{}",
                            std::net::Ipv4Addr::from(a.dwRemoteAddr.to_ne_bytes()),
                            u16::from_be(a.dwRemotePort as u16)
                        )
                    } else {
                        let a =
                            std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCP6ROW_OWNER_PID>());
                        format!(
                            "[{}]:{}",
                            std::net::Ipv6Addr::from(a.ucRemoteAddr),
                            u16::from_be(a.dwRemotePort as u16)
                        )
                    };
                    hosts.push((pid, addr));
                }
            }
        }
    }
    let mut rows = Vec::new();
    for (pid, n) in counts {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        let mut path = [0u16; 1024];
        let mut len = 1024;
        let mut name = String::from("—");
        if !h.is_null() {
            if QueryFullProcessImageNameW(h, 0, path.as_mut_ptr(), &mut len) != 0 {
                name = utf16(&path).rsplit('\\').next().unwrap_or("—").to_owned();
            }
            CloseHandle(h);
        }
        rows.push((name, pid, n));
    }
    rows.sort_by_key(|r| std::cmp::Reverse(r.2));
    rows
}
pub(super) unsafe fn traffic() -> (Vec<crate::traffic::Sample>, usize) {
    let mut rows = Vec::new();
    let mut denied = 0;
    let names = scan_tcp(None, Some((&mut rows, &mut denied)))
        .into_iter()
        .map(|(n, p, _)| (p, n))
        .collect::<std::collections::BTreeMap<_, _>>();
    (
        rows.into_iter()
            .map(|(pid, k, ip, b)| {
                let name = names
                    .get(&pid)
                    .filter(|n| n.as_str() != "—")
                    .cloned()
                    .unwrap_or_else(|| format!("PID {pid}"));
                (name, k, ip, b)
            })
            .collect(),
        denied,
    )
}
unsafe fn e_stats(family: u32, r: &[u32]) -> Result<Option<(std::net::IpAddr, [u64; 2])>, ()> {
    let mut rw: TCP_ESTATS_DATA_RW_v0 = zeroed();
    let mut data: TCP_ESTATS_DATA_ROD_v0 = zeroed();
    macro_rules! read {
        ($row:expr,$get:ident,$set:ident) => {{
            let result = $get(
                &$row,
                TcpConnectionEstatsData,
                (&mut rw as *mut TCP_ESTATS_DATA_RW_v0).cast(),
                0,
                size_of_val(&rw) as u32,
                null_mut(),
                0,
                0,
                (&mut data as *mut TCP_ESTATS_DATA_ROD_v0).cast(),
                0,
                size_of_val(&data) as u32,
            );
            if result != 0 || rw.EnableCollection == 0 {
                rw.EnableCollection = 1;
                if $set(
                    &$row,
                    TcpConnectionEstatsData,
                    (&rw as *const TCP_ESTATS_DATA_RW_v0).cast(),
                    0,
                    size_of_val(&rw) as u32,
                    0,
                ) != 0
                {
                    return Err(());
                }
                return Ok(None);
            }
        }};
    }
    let ip = if family == 2 {
        let row = std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCPROW_LH>());
        let addr = std::net::Ipv4Addr::from(row.dwRemoteAddr.to_ne_bytes());
        if addr.is_loopback() {
            return Ok(None);
        }
        read!(row, GetPerTcpConnectionEStats, SetPerTcpConnectionEStats);
        std::net::IpAddr::V4(addr)
    } else {
        let a = std::ptr::read_unaligned(r.as_ptr().cast::<MIB_TCP6ROW_OWNER_PID>());
        let ip = std::net::Ipv6Addr::from(a.ucRemoteAddr);
        if ip.is_loopback() {
            return Ok(None);
        }
        let mut row: MIB_TCP6ROW = zeroed();
        row.State = 5;
        row.LocalAddr.u.Byte = a.ucLocalAddr;
        row.RemoteAddr.u.Byte = a.ucRemoteAddr;
        row.dwLocalScopeId = a.dwLocalScopeId;
        row.dwRemoteScopeId = a.dwRemoteScopeId;
        row.dwLocalPort = a.dwLocalPort;
        row.dwRemotePort = a.dwRemotePort;
        read!(row, GetPerTcp6ConnectionEStats, SetPerTcp6ConnectionEStats);
        std::net::IpAddr::V6(ip)
    };
    Ok(Some((ip, [data.DataBytesIn, data.DataBytesOut])))
}

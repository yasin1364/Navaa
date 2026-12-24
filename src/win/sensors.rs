//! All network probes and performance counters run away from the shell UI.
use super::*;
use std::{
    collections::{BTreeMap, VecDeque},
    net::Ipv4Addr,
    sync::mpsc,
    thread,
    time::Duration,
};
use windows_sys::Win32::{
    NetworkManagement::{IpHelper::*, WiFi::*},
    System::Performance::*,
};

#[derive(Default)]
pub(super) struct Monitor {
    control: Option<mpsc::Sender<Extra>>,
    incoming: Option<mpsc::Receiver<Reading>>,
    pub history: VecDeque<Reading>,
    pub missed: u32,
    pub outages: u32,
    pub down_since: Option<Instant>,
    pub events: VecDeque<String>,
    ever_up: bool,
    previous: Option<Instant>,
}
#[derive(Default)]
pub(super) struct Reading {
    pub wifi: String,
    pub thermal: String,
    pub gpu: Option<u32>,
    pub memory: Option<u32>,
    pub target: Option<Ipv4Addr>,
    pub ping: Option<u32>,
    pub rates: [f64; 2],
    pub stamp: String,
}
impl Monitor {
    pub fn stop(&mut self) {
        self.control.take();
        self.incoming.take();
    }
    pub fn refresh(&mut self, opt: &Options) {
        self.stop();
        self.history.clear();
        self.ever_up = false;
        self.missed = 0;
        self.down_since = None;
        let cfg = opt.extra;
        if !(cfg.gpu || cfg.wifi || cfg.ping || cfg.cycle || cfg.thermal) {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let (stop, quit) = mpsc::channel();
        self.incoming = Some(rx);
        self.control = Some(stop);
        thread::spawn(move || unsafe {
            let gpu = if cfg.gpu || cfg.cycle {
                Gpu::open()
            } else {
                None
            };
            loop {
                let mut row = Reading::default();
                if let Some(g) = &gpu {
                    (row.gpu, row.memory) = g.read();
                }
                if cfg.thermal {
                    row.thermal = local_sensors(cfg.fahrenheit).unwrap_or_else(|| "—".into());
                }
                if cfg.wifi {
                    row.wifi = wifi().unwrap_or_default();
                }
                if cfg.ping {
                    row.target = destination(cfg);
                    row.ping = row.target.and_then(|ip| probe(ip));
                }
                if tx.send(row).is_err()
                    || !matches!(
                        quit.recv_timeout(Duration::from_secs(3)),
                        Err(mpsc::RecvTimeoutError::Timeout)
                    )
                {
                    break;
                }
            }
        });
    }
    pub unsafe fn poll(&mut self, o: &Options, m: &mut Meter) {
        m.badges.clear();
        if let Some(rx) = &self.incoming {
            while let Ok(mut row) = rx.try_recv() {
                let mut tm: SYSTEMTIME = zeroed();
                windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut tm);
                row.stamp = format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                    tm.wYear, tm.wMonth, tm.wDay, tm.wHour, tm.wMinute, tm.wSecond
                );
                if self.previous.is_some_and(|t| t.elapsed().as_secs() > 15)
                    || self.history.back().is_some_and(|v| v.target != row.target)
                {
                    self.missed = 0;
                    self.ever_up = false;
                    self.down_since = None;
                }
                self.previous = Some(Instant::now());
                if row.ping.is_some() {
                    if let Some(t) = self.down_since.take() {
                        self.events.push_front(format!(
                            "{}  •  {} s  •  {}",
                            row.stamp,
                            t.elapsed().as_secs(),
                            row.target.unwrap()
                        ));
                        self.events.truncate(50);
                    }
                    self.ever_up = true;
                    self.missed = 0;
                } else if self.ever_up {
                    self.missed += 1;
                    if self.missed == 2 {
                        self.outages += 1;
                        self.down_since = Some(Instant::now() - Duration::from_secs(3));
                    }
                }
                row.rates = m.rates;
                self.history.push_back(row);
                if self.history.len() > 1200 {
                    self.history.pop_front();
                }
            }
        }
        m.gpu = [None, None];
        if let Some(r) = self.history.back() {
            m.gpu = [r.gpu, r.memory];
            if o.extra.wifi && !r.wifi.is_empty() {
                m.badges
                    .push_str(r.wifi.split("   ").next().unwrap_or_default());
            }
            if o.extra.ping {
                if !m.badges.is_empty() {
                    m.badges.push_str("   ")
                }
                m.badges.push_str(
                    &r.ping
                        .map(|ms| format!("{ms} ms"))
                        .unwrap_or_else(|| "— ms".into()),
                );
            }
        }
    }
}
pub(super) unsafe fn destination(cfg: Extra) -> Option<Ipv4Addr> {
    if cfg.public {
        return Some(Ipv4Addr::from(cfg.target));
    }
    let mut route: MIB_IPFORWARDROW = zeroed();
    if GetBestRoute(u32::from_ne_bytes([192, 0, 2, 1]), 0, &mut route) != 0
        || route.dwForwardNextHop == 0
    {
        return None;
    }
    Some(Ipv4Addr::from(route.dwForwardNextHop.to_ne_bytes()))
}
pub(super) unsafe fn probe(target: Ipv4Addr) -> Option<u32> {
    let h = IcmpCreateFile();
    if h == INVALID_HANDLE_VALUE || h.is_null() {
        return None;
    }
    let mut buf = [0u64; 64];
    let n = IcmpSendEcho(
        h,
        u32::from_ne_bytes(target.octets()),
        b"Navaa".as_ptr().cast(),
        5,
        null(),
        buf.as_mut_ptr().cast(),
        512,
        700,
    );
    IcmpCloseHandle(h);
    let reply = &*buf.as_ptr().cast::<ICMP_ECHO_REPLY>();
    (n > 0 && reply.Status == 0).then_some(reply.RoundTripTime)
}
pub(super) unsafe fn wifi() -> Option<String> {
    association().0
}
pub(super) unsafe fn association() -> (Option<String>, Option<(String, u128)>) {
    let mut pair = None;
    let mut h = null_mut();
    let mut version = 0;
    if WlanOpenHandle(2, null(), &mut version, &mut h) != 0 {
        return (None, None);
    }
    let mut list = null_mut();
    let mut result = None;
    if WlanEnumInterfaces(h, null(), &mut list) == 0 && !list.is_null() {
        let rows = std::slice::from_raw_parts(
            (*list).InterfaceInfo.as_ptr(),
            (*list).dwNumberOfItems as usize,
        );
        for item in rows
            .iter()
            .filter(|i| i.isState == wlan_interface_state_connected)
        {
            let mut len = 0;
            let mut data = null_mut();
            if WlanQueryInterface(
                h,
                &item.InterfaceGuid,
                wlan_intf_opcode_current_connection,
                null(),
                &mut len,
                &mut data,
                null_mut(),
            ) == 0
                && !data.is_null()
            {
                if len as usize >= size_of::<WLAN_CONNECTION_ATTRIBUTES>() {
                    let net =
                        &(*data.cast::<WLAN_CONNECTION_ATTRIBUTES>()).wlanAssociationAttributes;
                    let id = &net.dot11Ssid;
                    let name =
                        String::from_utf8_lossy(&id.ucSSID[..id.uSSIDLength.min(32) as usize])
                            .replace(char::is_control, "");
                    if !name.is_empty() {
                        pair = Some((
                            name.clone(),
                            u128::from_le_bytes(std::mem::transmute::<
                                windows_sys::core::GUID,
                                [u8; 16],
                            >(item.InterfaceGuid)),
                        ))
                    }
                    result = Some(format!(
                        "{}  {}%",
                        name.chars().take(18).collect::<String>(),
                        net.wlanSignalQuality
                    ));
                    let mut bss = null_mut();
                    if WlanGetNetworkBssList(
                        h,
                        &item.InterfaceGuid,
                        null(),
                        dot11_BSS_type_any,
                        0,
                        null(),
                        &mut bss,
                    ) == 0
                        && !bss.is_null()
                    {
                        let count = ((*bss).dwNumberOfItems as usize).min(
                            ((*bss).dwTotalSize as usize).saturating_sub(8)
                                / size_of::<WLAN_BSS_ENTRY>(),
                        );
                        let entries =
                            std::slice::from_raw_parts((*bss).wlanBssEntries.as_ptr(), count);
                        if let Some(ap) = entries.iter().find(|a| a.dot11Bssid == net.dot11Bssid) {
                            let band = match ap.ulChCenterFrequency / 1000 {
                                2400..=2500 => "  2.4 GHz",
                                4900..=5924 => "  5 GHz",
                                5925..=7125 => "  6 GHz",
                                _ => "",
                            };
                            if let Some(name) = result.as_mut() {
                                name.push_str(band);
                                name.push_str(&format!(
                                    "   {} dBm   ↓ {} / ↑ {} Mbps",
                                    ap.lRssi,
                                    net.ulRxRate / 1000,
                                    net.ulTxRate / 1000
                                ));
                            }
                        }
                        WlanFreeMemory(bss.cast());
                    }
                }
                WlanFreeMemory(data);
                data = null_mut();
            }
            if WlanQueryInterface(
                h,
                &item.InterfaceGuid,
                wlan_intf_opcode_channel_number,
                null(),
                &mut len,
                &mut data,
                null_mut(),
            ) == 0
                && !data.is_null()
            {
                if len >= 4 {
                    let channel = *data.cast::<u32>();
                    let name = result.get_or_insert_with(String::new);
                    name.push_str(&format!("  Ch {channel}"));
                }
                WlanFreeMemory(data);
            }
            break;
        }
        WlanFreeMemory(list.cast());
    }
    WlanCloseHandle(h, null());
    (result, pair)
}
struct Gpu {
    query: isize,
    engines: isize,
    mem: isize,
}
impl Drop for Gpu {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.query);
        }
    }
}
impl Gpu {
    unsafe fn open() -> Option<Self> {
        let mut q = 0;
        if PdhOpenQueryW(null(), 0, &mut q) != 0 {
            return None;
        }
        let mut g = Self {
            query: q,
            engines: 0,
            mem: 0,
        };
        PdhAddEnglishCounterW(
            q,
            w(r"\GPU Engine(*)\Utilization Percentage").as_ptr(),
            0,
            &mut g.engines,
        );
        PdhAddEnglishCounterW(
            q,
            w(r"\GPU Adapter Memory(*)\Dedicated Usage").as_ptr(),
            0,
            &mut g.mem,
        );
        PdhCollectQueryData(q);
        Some(g)
    }
    unsafe fn read(&self) -> (Option<u32>, Option<u32>) {
        if PdhCollectQueryData(self.query) != 0 {
            return (None, None);
        }
        let mut totals = BTreeMap::new();
        for (name, n) in values(self.engines) {
            let key = name.split_once("_luid_").map(|(_, v)| v).unwrap_or(&name);
            *totals.entry(key.to_owned()).or_insert(0.) += n;
        }
        let load = totals
            .into_values()
            .reduce(f64::max)
            .map(|v| v.round().clamp(0., 100.) as u32);
        let mem = values(self.mem)
            .into_iter()
            .map(|(_, n)| n)
            .reduce(|a, b| a + b)
            .map(|v| (v / 1048576.).round() as u32);
        (load, mem)
    }
}
unsafe fn values(counter: isize) -> Vec<(String, f64)> {
    let mut bytes = 0;
    let mut n = 0;
    let mut out = Vec::new();
    if counter == 0 {
        return out;
    }
    PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, null_mut());
    if !(1..=16777216).contains(&bytes) {
        return out;
    }
    let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
    let p = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut n, p) != 0 {
        return out;
    }
    for entry in std::slice::from_raw_parts(p, n as usize) {
        if entry.FmtValue.CStatus > 1 || entry.szName.is_null() {
            continue;
        }
        let mut len = 0;
        while *entry.szName.add(len) != 0 {
            len += 1;
        }
        out.push((
            utf16(std::slice::from_raw_parts(entry.szName, len)),
            entry.FmtValue.Anonymous.doubleValue,
        ));
    }
    out
}

// Only contact the opt-in local sensor server. Avoid proxies and redirects.
fn local_sensors(fahrenheit: bool) -> Option<String> {
    use std::{
        io::{Read, Write},
        net::{SocketAddr, TcpStream},
    };
    let timeout = Duration::from_millis(500);
    let mut stream =
        TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], 8085)), timeout).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;
    stream
        .write_all(b"GET /data.json HTTP/1.0\r\nHost: 127.0.0.1:8085\r\nConnection: close\r\n\r\n")
        .ok()?;
    let mut buf = String::new();
    stream.take(2_000_000).read_to_string(&mut buf).ok()?;
    let (header, body) = buf.split_once("\r\n\r\n")?;
    if !header.lines().next()?.contains(" 200 ") {
        return None;
    }
    crate::health::read(body, fahrenheit)
}
// A separate query lives only while a monitor view is visible.
type Process = (String, f64, u64, Option<f64>);
pub(super) struct Performance {
    pub detailed: bool,
    pub rx: mpsc::Receiver<([Option<u32>; 2], Vec<Process>)>,
}
impl Performance {
    pub fn start(detailed: bool) -> Self {
        let (tx, rx) = mpsc::sync_channel(1);
        thread::spawn(move || unsafe {
            let Some(g) = Gpu::open() else { return };
            let (mut cpu, mut mem, mut pid) = (0, 0, 0);
            if detailed {
                for (k, out) in [
                    (r"\Process(*)\% Processor Time", &mut cpu),
                    (r"\Process(*)\Working Set - Private", &mut mem),
                    (r"\Process(*)\ID Process", &mut pid),
                ] {
                    PdhAddEnglishCounterW(g.query, w(k).as_ptr(), 0, out);
                }
                PdhCollectQueryData(g.query);
            }
            let cores = thread::available_parallelism()
                .map(|x| x.get())
                .unwrap_or(1) as f64;
            loop {
                thread::sleep(Duration::from_millis(1100));
                let (load, memory) = g.read();
                let mut rows = vec![];
                if detailed {
                    let pids = BTreeMap::from_iter(values(pid));
                    let cpus = BTreeMap::from_iter(values(cpu));
                    let mut gpu = BTreeMap::<u32, f64>::new();
                    for (name, n) in values(g.engines) {
                        if let Some(id) = name.split('_').nth(1).and_then(|v| v.parse::<u32>().ok())
                        {
                            *gpu.entry(id).or_default() += n;
                        }
                    }
                    for (name, bytes) in values(mem) {
                        let Some(&id) = pids.get(&name) else { continue };
                        if id <= 0. || name == "_Total" {
                            continue;
                        }
                        let Some(&c) = cpus.get(&name) else { continue };
                        rows.push((
                            name,
                            (c / cores).clamp(0., 100.),
                            bytes as u64,
                            gpu.get(&(id as u32)).map(|v| v.clamp(0., 100.)),
                        ));
                    }
                    rows.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));
                }
                if tx.send(([load, memory], rows)).is_err() {
                    break;
                }
            }
        });
        Self { detailed, rx }
    }
}
pub(super) unsafe fn disk() -> ([f64; 2], String) {
    let mut q = 0;
    let mut out = [0.; 2];
    let mut details = String::new();
    if PdhOpenQueryW(null(), 0, &mut q) == 0 {
        let mut counters = [0isize; 3];
        for (i, path) in [
            r"\PhysicalDisk(_Total)\Disk Read Bytes/sec",
            r"\PhysicalDisk(_Total)\Disk Write Bytes/sec",
            r"\Processor Information(_Total)\Processor Frequency",
        ]
        .iter()
        .enumerate()
        {
            PdhAddEnglishCounterW(q, w(path).as_ptr(), 0, &mut counters[i]);
        }
        PdhCollectQueryData(q);
        thread::sleep(Duration::from_millis(450));
        PdhCollectQueryData(q);
        for (i, k) in counters.into_iter().enumerate() {
            let mut v: PDH_FMT_COUNTERVALUE = zeroed();
            if k != 0
                && PdhGetFormattedCounterValue(k, PDH_FMT_DOUBLE, null_mut(), &mut v) == 0
                && v.CStatus <= 1
            {
                let n = v.Anonymous.doubleValue;
                if i < 2 {
                    out[i] = n
                } else {
                    details = format!("CPU  {n:.0} MHz");
                }
            }
        }
        PdhCloseQuery(q);
    }
    (out, details)
}

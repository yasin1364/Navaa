// Monitor only the local machine's kernel network metadata. No packet payload is requested.
use super::*;
use crate::traffic::{decode, Batch};
use std::{
    collections::BTreeMap,
    net::IpAddr,
    sync::{Arc, Mutex},
    thread,
};
use windows_sys::{
    core::GUID, Win32::NetworkManagement::IpHelper::*, Win32::System::Diagnostics::Etw::*,
};
const PROVIDER: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
type Pool = Arc<Mutex<(Batch, usize)>>;
#[repr(C)]
struct Props {
    p: EVENT_TRACE_PROPERTIES,
    name: [u16; 128],
}
impl Props {
    unsafe fn new() -> Self {
        let mut p: Self = zeroed();
        p.p.Wnode.BufferSize = size_of::<Self>() as u32;
        p.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        p.p.Wnode.ClientContext = 1;
        p.p.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
        p.p.FlushTimer = 1;
        p.p.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        p
    }
}
struct Session {
    control: CONTROLTRACE_HANDLE,
    pool: Pool,
    worker: thread::JoinHandle<()>,
}
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let mut p = Props::new();
            if ControlTraceW(self.control, null(), &mut p.p, EVENT_TRACE_CONTROL_STOP) != 0 {
                hub::record("ETW session stop failed")
            }
        }
    }
}
thread_local! {static SESSION:RefCell<Option<Session>>=const{RefCell::new(None)};}
unsafe extern "system" fn receive(rec: *mut EVENT_RECORD) {
    let r = &*rec;
    if r.UserContext.is_null()
        || r.UserData.is_null()
        || r.EventHeader.ProviderId.data1 != PROVIDER.data1
    {
        return;
    }
    let bytes = std::slice::from_raw_parts(r.UserData.cast::<u8>(), r.UserDataLength as usize);
    if let Some((key, size)) = decode(r.EventHeader.EventDescriptor.Id, bytes) {
        let pool = &*r.UserContext.cast::<Mutex<(Batch, usize)>>();
        if let Ok(mut g) = pool.lock() {
            if g.0.len() < 65536 {
                let n = g.0.entry(key).or_default();
                *n = n.saturating_add(size)
            } else {
                g.1 = g.1.saturating_add(1)
            }
        }
    }
}
pub(super) fn stop() {
    SESSION.with(|s| {
        s.borrow_mut().take();
    });
}
pub(super) unsafe fn start() -> u32 {
    stop();
    let mut p = Props::new();
    let mut name = w(&format!("Navaa.Network.{}", std::process::id()));
    let mut ctl = CONTROLTRACE_HANDLE { Value: 0 };
    let rc = StartTraceW(&mut ctl, name.as_ptr(), &mut p.p);
    if rc != 0 {
        return rc;
    }
    let rc = EnableTraceEx2(
        ctl,
        &PROVIDER,
        EVENT_CONTROL_CODE_ENABLE_PROVIDER,
        4,
        0x30,
        0,
        2000,
        null(),
    );
    if rc != 0 {
        ControlTraceW(ctl, null(), &mut p.p, EVENT_TRACE_CONTROL_STOP);
        return rc;
    }
    let pool: Pool = Default::default();
    let mut file: EVENT_TRACE_LOGFILEW = zeroed();
    file.LoggerName = name.as_mut_ptr();
    file.Anonymous1.ProcessTraceMode =
        PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
    file.Anonymous2.EventRecordCallback = Some(receive);
    file.Context = Arc::as_ptr(&pool).cast_mut().cast();
    let handle = OpenTraceW(&mut file);
    if handle.Value == u64::MAX {
        let err = GetLastError();
        ControlTraceW(ctl, null(), &mut p.p, EVENT_TRACE_CONTROL_STOP);
        return err.max(1);
    }
    let keep = pool.clone();
    let worker = thread::spawn(move || {
        let _ = ProcessTrace(&handle, 1, null(), null());
        CloseTrace(handle);
        drop(keep);
        drop(name);
    });
    SESSION.with(|s| {
        *s.borrow_mut() = Some(Session {
            pool,
            worker,
            control: ctl,
        })
    });
    0
}
pub(super) fn take() -> Option<(Batch, usize)> {
    SESSION.with(|s| {
        let state = s.borrow();
        let a = state.as_ref()?;
        if a.worker.is_finished() {
            return None;
        }
        let mut g = a.pool.lock().ok()?;
        Some(std::mem::take(&mut *g))
    })
}
pub(super) unsafe fn process(pid: u32) -> String {
    let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
    if !proc.is_null() {
        let mut buf = [0; 1024];
        let mut len = 1024;
        let ok = QueryFullProcessImageNameW(proc, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(proc);
        if ok != 0 {
            return utf16(&buf).rsplit('\\').next().unwrap_or("").into();
        }
    }
    format!("PID {pid}")
}
pub(super) unsafe fn addresses(active: &[u128]) -> BTreeMap<IpAddr, (bool, bool)> {
    let mut out = BTreeMap::new();
    let mut n = 16384;
    for _ in 0..3 {
        let mut data = vec![0u64; (n as usize).div_ceil(8)];
        let mut row = data.as_mut_ptr().cast::<IP_ADAPTER_ADDRESSES_LH>();
        let rc = GetAdaptersAddresses(0, 14, null(), row, &mut n);
        if rc == 111 && n <= 4_000_000 {
            continue;
        }
        if rc != 0 {
            break;
        }
        while !row.is_null() {
            let item = &*row;
            let mut desc = String::new();
            for p in [item.Description, item.FriendlyName] {
                if !p.is_null() {
                    let mut n = 0;
                    while *p.add(n) != 0 && n < 256 {
                        n += 1;
                    }
                    desc += &String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
                        .to_ascii_lowercase();
                }
            }
            let vpn = matches!(item.IfType, 23 | 131)
                || [
                    "wireguard",
                    "wintun",
                    "vpn",
                    "tap-windows",
                    "tailscale",
                    "zerotier",
                    "tun2socks",
                ]
                .iter()
                .any(|k| desc.contains(k));
            let mut guid: GUID = zeroed();
            let selected = ConvertInterfaceLuidToGuid(&item.Luid, &mut guid) == 0
                && active.contains(&u128::from_le_bytes(std::mem::transmute::<GUID, [u8; 16]>(
                    guid,
                )));
            let vpn = (vpn, selected);
            let mut ua = item.FirstUnicastAddress;
            while !ua.is_null() {
                let a = &(*ua).Address;
                if !a.lpSockaddr.is_null() && a.iSockaddrLength >= 16 {
                    let b = std::slice::from_raw_parts(
                        a.lpSockaddr.cast::<u8>(),
                        a.iSockaddrLength as usize,
                    );
                    match (*a.lpSockaddr).sa_family {
                        2 => {
                            out.insert(IpAddr::from(<[u8; 4]>::try_from(&b[4..8]).unwrap()), vpn);
                        }
                        23 if b.len() >= 24 => {
                            out.insert(IpAddr::from(<[u8; 16]>::try_from(&b[8..24]).unwrap()), vpn);
                        }
                        _ => (),
                    }
                }
                ua = (*ua).Next;
            }
            row = item.Next;
        }
        break;
    }
    out
}

use super::tools::local;
use super::*;
use crate::release::{latest, Asset, CURRENT};
use std::{
    ffi::c_void,
    io::Write,
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};
use windows_sys::Win32::{
    Networking::WinHttp::*,
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
};
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> Result<Self, ()> {
        if h.is_null() {
            Err(())
        } else {
            Ok(Self(h))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
pub(super) unsafe fn fetch(host: &str, path: &str, max: usize) -> Result<Vec<u8>, ()> {
    transfer(host, path, max, &[])
}
pub(super) unsafe fn transfer(
    host: &str,
    path: &str,
    max: usize,
    body: &[u8],
) -> Result<Vec<u8>, ()> {
    let session = Handle::new(WinHttpOpen(
        w(&format!("Navaa/{CURRENT}")).as_ptr(),
        WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
        null(),
        null(),
        0,
    ))?;
    if WinHttpSetTimeouts(session.0, 7000, 10000, 10000, 15000) == 0 {
        return Err(());
    }
    let conn = Handle::new(WinHttpConnect(session.0, w(host).as_ptr(), 443, 0))?;
    let req = Handle::new(WinHttpOpenRequest(
        conn.0,
        w(if body.is_empty() { "GET" } else { "POST" }).as_ptr(),
        w(path).as_ptr(),
        null(),
        null(),
        null(),
        WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
    ))?;
    if WinHttpSendRequest(
        req.0,
        null(),
        0,
        if body.is_empty() {
            null()
        } else {
            body.as_ptr().cast()
        },
        body.len() as u32,
        body.len() as u32,
        0,
    ) == 0
        || WinHttpReceiveResponse(req.0, null_mut()) == 0
    {
        return Err(());
    }
    let mut status = 0u32;
    let mut len = 4;
    if WinHttpQueryHeaders(
        req.0,
        WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
        null(),
        (&mut status as *mut u32).cast(),
        &mut len,
        null_mut(),
    ) == 0
        || (status != 200 && (body.is_empty() || !(200..300).contains(&status)))
    {
        return Err(());
    }
    let mut result = Vec::new();
    let mut buf = [0u8; 32768];
    loop {
        let mut n = 0;
        if WinHttpReadData(req.0, buf.as_mut_ptr().cast(), buf.len() as u32, &mut n) == 0 {
            return Err(());
        }
        if n == 0 {
            break;
        }
        if result.len() + n as usize > max {
            return Err(());
        }
        result.extend_from_slice(&buf[..n as usize]);
    }
    Ok(result)
}
fn verify(buf: &[u8], asset: &Asset) -> Result<(), ()> {
    let mut hash = [0u8; 32];
    if buf.len() != asset.size
        || !buf.starts_with(b"MZ")
        || unsafe {
            BCryptHash(
                BCRYPT_SHA256_ALG_HANDLE,
                null(),
                0,
                buf.as_ptr(),
                buf.len() as u32,
                hash.as_mut_ptr(),
                32,
            )
        } != 0
    {
        return Err(());
    }
    if hash.iter().map(|b| format!("{b:02x}")).collect::<String>() != asset.digest {
        return Err(());
    }
    Ok(())
}
type Reply = Result<Option<(Asset, Vec<u8>)>, ()>;
fn check() -> Reply {
    let meta = unsafe {
        fetch(
            "api.github.com",
            "/repos/yasin1364/Navaa/releases/latest",
            2_000_000,
        )
    }?;
    let Some(asset) = latest(&meta)? else {
        return Ok(None);
    };
    let bytes = unsafe { fetch("github.com", &asset.path, asset.size) }?;
    verify(&bytes, &asset)?;
    Ok(Some((asset, bytes)))
}
fn launch(a: &Asset, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let root = std::path::PathBuf::from(
        std::env::var_os("LOCALAPPDATA").ok_or(std::io::ErrorKind::NotFound)?,
    )
    .join("Navaa")
    .join("Updates");
    std::fs::create_dir_all(&root)?;
    let file = root.join(format!(
        "Navaa-{}-{}-{}.exe",
        a.version,
        std::process::id(),
        now()
    ));
    let mut out = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .share_mode(0)
        .open(&file)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    let _guard = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&file)?;
    verify(&std::fs::read(&file)?, a).map_err(|_| std::io::ErrorKind::InvalidData)?;
    std::process::Command::new(&file)
        .current_dir(root)
        .spawn()?;
    Ok(())
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
thread_local! {static JOB:RefCell<Option<(bool,mpsc::Receiver<Reply>)>>=const{RefCell::new(None)};}
unsafe fn info(s: &str) {
    MessageBoxW(
        null_mut(),
        w(s).as_ptr(),
        w("Navaa").as_ptr(),
        MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND,
    );
}
pub(super) unsafe fn start(manual: bool) {
    if !manual {
        if state(|a| a.opt.extra.auto_update) != Some(true) {
            return;
        }
        let t = string(KEY, "LastCheck")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or_default();
        if now() >= t && now() - t < 86400 {
            return;
        }
    }
    if JOB.with(|s| s.borrow().is_some()) {
        if manual {
            info(local("Checking GitHub…", "بررسی گیت‌هاب در حال انجام است…"))
        }
        return;
    }
    let (tx, rx) = mpsc::channel();
    JOB.with(|s| *s.borrow_mut() = Some((manual, rx)));
    std::thread::spawn(move || {
        let _ = tx.send(check());
    });
}
pub(super) unsafe fn poll() {
    let result = JOB.with(|s| {
        let mut job = s.borrow_mut();
        let (manual, rx) = job.as_ref()?;
        let reply = match rx.try_recv() {
            Ok(r) => r,
            Err(mpsc::TryRecvError::Empty) => return None,
            Err(_) => Err(()),
        };
        let manual = *manual;
        *job = None;
        Some((manual, reply))
    });
    let Some((manual, result)) = result else {
        return;
    };
    if !manual && state(|a| a.opt.extra.auto_update) != Some(true) {
        return;
    }
    if result.is_ok() {
        put(KEY, "LastCheck", &now().to_string());
    }
    match result{
 Ok(Some((asset,data)))=>{
 let body=format!("Navaa    {CURRENT} → {}\n\n{}",asset.version,local("Setup downloaded and checked against the GitHub SHA-256 digest. Open the installer now?","فایل نصب دانلود شد و مقدار SHA-256 با گیت‌هاب مطابقت دارد. نصب‌کننده باز شود؟"));
 if MessageBoxW(null_mut(),w(&body).as_ptr(),w("Navaa").as_ptr(),MB_YESNO|MB_DEFBUTTON2|MB_ICONQUESTION|MB_SETFOREGROUND)==IDYES && launch(&asset,&data).is_err(){warning(msg("saveerr"))}
 }
 Ok(None) if manual=>info(&format!("Navaa {CURRENT}\n{}",local("No newer stable release is available.","نسخهٔ پایدار جدیدتری منتشر نشده است."))),
 Err(_) if manual=>warning(local("Cannot check GitHub or verify the installer. Try again or open View releases.","بررسی گیت‌هاب یا تأیید فایل نصب ممکن نشد. دوباره تلاش کنید یا «مشاهدهٔ نسخه‌ها» را باز کنید.")),
 _=>()
 }
}
pub(super) unsafe fn toggle() {
    let ok = state(|a| {
        let mut opt = a.opt;
        opt.extra.auto_update = !opt.extra.auto_update;
        if !opt.save() {
            return false;
        }
        a.opt = opt;
        true
    });
    if ok != Some(true) {
        warning(msg("saveerr"));
        return;
    }
    if state(|a| a.opt.extra.auto_update) == Some(true) {
        info(local(
            "Daily automatic check and download enabled. Setup will wait for your confirmation.",
            "بررسی و دانلود خودکار روزانه فعال شد. اجرای نصب‌کننده با تأیید شما انجام می‌شود.",
        ));
        start(false)
    }
}

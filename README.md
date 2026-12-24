# Navaa — Internet Speed Meter for Windows

**Free, open-source network speed monitor for Windows 10 and Windows 11.** Navaa (نوا) is a lightweight native Rust desktop utility that shows real-time download and upload speeds directly on the taskbar, monitors bandwidth usage and helps you understand network traffic without opening Task Manager.

[Download Windows installer](https://github.com/yasin1364/Navaa/releases/latest) · [Portable version and source code](https://github.com/yasin1364/Navaa/releases) · [Android internet speed meter](https://github.com/yasin1364/Navaa-Android) · [راهنمای فارسی](Guide-fa.txt)

## Key features

- **Taskbar network speed meter:** live download and upload rates, configurable units, font, colors and layout.
- **Bandwidth monitor and internet usage tracker:** live graphs, daily and monthly totals, custom date ranges, alerts and CSV export.
- **Per-application network traffic:** optional TCP/UDP metadata monitoring where Windows permissions allow it, with TCP sampling fallback.
- **Network diagnostics:** adapter selection, recognized VPN traffic separation and local connection information.
- **Windows desktop integration:** tray controls, automatic startup, CPU/RAM readout, native dashboard and optional Mica/Acrylic effects.
- **Persian support:** RTL layout, Gregorian and Solar Hijri calendar reports, configurable domestic traffic pricing estimates.

## Download and install Navaa for Windows

Visit the [Releases page](https://github.com/yasin1364/Navaa/releases/latest) for the x64 EXE installer or portable ZIP. Choose Setup to select an installation folder and optional desktop shortcut, or extract Portable and run Navaa without installation. Windows 10 (1703+) and Windows 11 x64 are the supported targets. Current release: **1.8.0**. The executable is unsigned; interactive Windows testing is pending.

## نمایش سرعت اینترنت در ویندوز ۱۰ و ۱۱

نوا یک برنامه رایگان و متن‌باز برای نمایش سرعت لحظه‌ای دانلود و آپلود اینترنت در تسک‌بار ویندوز است. با آن می‌توانید میزان مصرف اینترنت، ترافیک شبکه، مصرف روزانه و ماهانه و سرعت اتصال را بررسی کنید. گزارش‌های شمسی و میلادی، انتخاب ترتیب نمایش دانلود و آپلود، تنظیم رنگ و فونت، اجرای خودکار و نسخه پرتابل نیز در دسترس هستند. برای دانلود برنامه نمایش سرعت اینترنت ویندوز به [بخش انتشار نسخه‌ها](https://github.com/yasin1364/Navaa/releases/latest) مراجعه کنید. [نسخه اندروید نوا](https://github.com/yasin1364/Navaa-Android) نیز در مخزن جداگانه منتشر می‌شود.

## Technical documentation and release notes

[Downloads](https://github.com/yasin1364/Navaa/releases) · [Changelog](CHANGELOG.md) · [91-task checklist](TASKS-fa.md) · [Android companion](https://github.com/yasin1364/Navaa-Android)

65 automated host tests passed. Real Windows and phone testing is pending.

Optional ETW network metadata (no payload capture) tracks TCP and UDP per process with a sampled TCP fallback. Automatic physical adapter accounting separates recognized tunnels. The default IR prefix snapshot in src/ir.txt was derived from RIPE NCC delegated statistics (https://ftp.ripe.net/pub/stats/ripencc/delegated-ripencc-latest). Replace with carrier prefixes as explained in Guide-en.txt. Pricing is an estimate, with manual invoice reconciliation. This release adds RTL layout, selectable DWM effects and read-only USB pairing with Navaa Link via Phone-Link.cmd.

راهنمای استفاده در Guide-fa.txt قرار دارد.

A small native Rust utility for Windows taskbars. The default taskbar view shows download and upload in one row. The optional stacked layout supports CPU and RAM. The app runs without a console, browser engine, privileged helper, packet capture or external telemetry. The binary is unsigned.

## 1.7 data center

Open Ctrl+4. Read Guide-en.txt for privacy and opt-in services, sensor requirements, extension format and reporting limits. TASKS-fa.md tracks implemented scope and open work. TCP session sampling is optional and depends on Windows permissions. No remote dashboard listener is opened on the LAN.

## Building on Windows

Target Windows 10 version 1703 or newer, including Windows 11, x64. The build uses a current stable Rust toolchain and the locked windows-sys bindings. With Rust installed, open the x64 Developer Command Prompt with MSVC and the Windows SDK on PATH. Install NSIS 3.11 with amd64-unicode support to build the optional setup program. From the project directory run

```bat
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
makensis /INPUTCHARSET UTF8 /DBIN=target\x86_64-pc-windows-msvc\release\navaa.exe setup.nsi
```

The checked-in ICO is the build input. Running `cargo run --release --locked` on Linux regenerates it from the same vector mark as the dashboard. This command also writes PNG previews with synthetic counters for dashboard screens in English and Persian. The sample data and PNG encoder are excluded from the Windows binary. The resource compiler is rc.exe for MSVC or windres for MinGW.

## Cross-building from Linux

The distributed EXE was compiled for x86_64-pc-windows-gnu with MinGW-w64 and a current stable Rust toolchain. Install MinGW-w64 GCC and binutils plus NSIS 3.11. Use a UTF-8 locale.

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo build --release --locked --target x86_64-pc-windows-gnu
makensis -INPUTCHARSET UTF8 setup.nsi
```

## Version 1.7.0

A single dashboard contains monitoring, reports, date filtering, TCP peers, diagnostics and settings. The shared renderer lives in src/ui/studio.rs. Hardware pages use Windows PDH samples from a background worker. The 24-hour series combines minute peaks and the last minute readings with missing intervals explicitly marked. See Guide-en.txt and Guide-fa.txt for controls and limitations. Setup adds a localized, optional desktop shortcut.

Desktop QA should include a custom path, shortcut selected and unselected, upgrade and uninstall, numeric edits with both numeral sets, calendar conversion, tab navigation, cancellation, resuming after sleep and a machine without GPU counters.

## Version 1.5.0

Reports → Date range converts civil Solar Hijri and Gregorian dates, supports custom week boundaries and includes both dates in CSV. Storage keys stay Gregorian. The Persian new year uses the March break-year method of Kazimierz M. Borkowski. Tests cover daily round trips for 1900–2100 and specific Nowruz dates.

Tools → Updates uses WinHTTP and the latest stable GitHub release of yasin1364/Navaa. Automatic checks are opt-in. Publish a stable vX.Y.Z release with Navaa-X.Y.Z-Setup-x64.exe and GitHub's SHA-256 asset digest. Only that exact repository path and filename are accepted. Metadata and asset are from the same trust source. This does not authenticate a publisher independently. The current build is unsigned. No installer is launched without user confirmation.

On Windows, exercise manual and scheduled checks, offline handling, install confirmation, custom dates with Persian numerals, week start persistence after restart, and a range spanning Nowruz.

## Version 1.4.0

Right-click the tray icon or open Tools in the dashboard. Advanced configures device counters, Wi-Fi, mini graphs, thresholds, placement and gestures. New native dialogs have Persian and English labels with English fallback. See Guide-en.txt for collection and storage. The companion feature inventory is in NetSpeedTray-fa.md. Windows builds now require a C compiler for SQLite.

Regression checks on Windows should include short shell flyouts, task switching, a borderless game held for more than 900 ms, Explorer restarts, display removal and mirrored taskbars. Repeat with hide-in-full-screen disabled. Test pause during a transfer and compare successive JSON exports. Use a test account for deletion checks.

## Prior changes

The optional Upload first switch on the Appearance page controls visual positions only. Data is stored and exported as download followed by upload. Both the Inter and system-font paths use the same order.

The setup directory callback keeps the pending path separate from the confirmed path. It accepts missing paths, uses a dedicated child for a populated parent or drive root, recognizes the registered location and checks write access before stopping the running app. Test new nested paths, non-Latin characters, trailing separators, occupied parents, read-only locations, declined confirmation and in-place upgrades.

See Guide-en.txt and Guide-fa.txt for operating instructions. The translations.txt table is validated and compiled into the binary by build.rs. Installer string resources are in installer-languages.nsh. All eight UI languages use Unicode. Setup requires explicit path confirmation. Do not use /S.

* The dashboard and settings use tiny-skia and Rustybuzz with bundled subsets of Inter, Vazirmatn and Noto Sans CJK. The CJK subset covers UI strings. Some names supplied by the operating system may contain unsupported characters. The custom controls support keyboard navigation and do not implement Windows UI Automation.
* The Inter taskbar display uses the same vector renderer. System fonts use a 3x GDI mask with downsampling. Dimensions follow the font and primary display DPI. The appearance theme and font selectors control the taskbar. The dashboard always uses its own dark palette. The two data colors also apply to the graph.
* Reports use the current calendar hour, day, configurable week and configurable monthly cycle. The application saves up to 366 daily readings and the active day's hourly buckets. The stopwatch is independent of the totals.
* Overview, Network and Connections refresh the local TCP table while visible. It counts established connections by PID, without recording peers or attributing transferred byte counts to processes.
* No service, remote tracking, automatic disconnection or PC shutdown is included.

## Implementation and limits

* src/core.rs owns per-interface counter deltas, formatting, settings, position clamping and pixel blending. Its tests run on any host.
* src/win/system.rs uses GetIfTable2, GetSystemTimes and GlobalMemoryStatusEx. Automatic mode adds up active hardware adapters. When none are active the fallback uses a local routing-table lookup and then a single active adapter. Manual selection uses the interface GUID.
* Values represent all traffic on these adapters, including local transfers. Day and session totals span adapter changes. The compact live graph uses up to 60 samples. Idle time over 10 seconds clears the history and suppresses the instantaneous rate on the first new sample.
* src/win/draw.rs uses Win32 GDI and UpdateLayeredWindow. A non-activating overlay follows the main horizontal taskbar. It cannot reserve space among app icons. The tray geometry depends on Explorer window classes. The fallback uses a fixed inset, and a vertical taskbar uses the lower screen edge. Drag horizontally or use the position menu to make adjustments.
* src/win/menu.rs and mod.rs implement the localized context menu, notification icon, single-instance handling and dashboard. A second launch opens the dashboard.
* Setup asks for a writable directory. Settings and up to 366 recorded days of byte counts use HKCU\Software\NavaaSpeed. Startup uses the NavaaSpeed value under HKCU\Software\Microsoft\Windows\CurrentVersion\Run. The standalone EXE shares these preferences but registers startup only on request. Remove the installed version from Windows Settings. For standalone use, turn off startup before deleting the program.

## Windows desktop verification checklist

1. Check the installer language picker and mandatory directory confirmation. Install under a standard user account. Confirm the Start shortcut, notification icon and single-line readout. After two samples start a download, then an upload. Check the chosen interface and compare rates with Windows using equivalent units.
2. Open the dashboard, test F10, right-click and Escape. Toggle CPU/RAM, drag, restart, check placement, change theme and DPI. Check right-click directly between glyphs and after locking movement. Verify live preview, Cancel, Save and temporary hiding via the tray.
3. Test each language, both color pickers and layouts, timer reset, CSV, pinning and process pagination. Check fullscreen, auto-hide, switching adapters, waking from sleep, Explorer restart and starting a second instance.
4. Sign out and back in. Confirm one instance starts when enabled. Disable startup and repeat. Uninstall and check shortcut, startup value and settings cleanup.

Compilation and portable unit tests do not exercise the interactive desktop checks.

## 1.7 calendar data

The bundled date markers are for Solar Hijri 1405 only. They use the civil dates in the University of Tehran calendar distributed at https://www.avazehgostar.com/file/pdf/calendar_1405 . Additional years and local corrections can be provided in holidays.json. The marker denotes an observance and does not predict business closures.

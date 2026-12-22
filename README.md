<div align="center">


# Navaa

A lightweight, native network speed monitor for Windows, written in Rust.

![Dashboard](docs/images/dashboard.png)

</div>

## Download

Open the [Releases section](https://github.com/yasin1364/Navaa/releases/latest) and choose the latest Windows x64 installer or portable ZIP. The installers are unsigned. Windows desktop interaction and installation still need manual verification.

## Features

- Live download and upload rates in the Windows taskbar
- Adjustable font, size, colors, one- or two-row layout, and traffic direction order
- Live network activity graph, hourly/daily/weekly/monthly usage, and CSV export
- Stopwatch for measuring transfers and a local TCP connections overview
- Optional CPU and RAM readouts, usage alerts, startup at sign-in
- Eight languages including English and Persian
- Native Win32 windows, bundled fonts and a vector-rendered interface

![Taskbar readout](docs/images/taskbar.png)

[English guide](Guide-en.txt) · [راهنمای فارسی](Guide-fa.txt) · [Changelog](CHANGELOG.md)

<details>
<summary>Persian settings preview</summary>

![Persian appearance settings](docs/images/settings-fa.png)

</details>

These screenshots are rendered by Navaa with sample traffic data.

## Building on Windows

Target Windows 10 version 1703 or newer, including Windows 11, x64. The build uses Rust 1.89.0 and the locked windows-sys bindings. With Rust installed, open the x64 Developer Command Prompt with MSVC and the Windows SDK on PATH. Install NSIS 3.11 with amd64-unicode support to build the optional setup program. From the project directory run

```bat
cargo test --locked
cargo build --release --locked --target x86_64-pc-windows-msvc
makensis /INPUTCHARSET UTF8 /DBIN=target\x86_64-pc-windows-msvc\release\navaa.exe setup.nsi
```

The checked-in ICO is the build input. Running `cargo run --release --locked` on Linux regenerates it from the same vector mark as the dashboard. This command also writes PNG previews with synthetic counters for all seven screens in English and Persian. The sample data and PNG encoder are excluded from the Windows binary. The resource compiler is rc.exe for MSVC or windres for MinGW.

## Cross-building from Linux

The distributed EXE was compiled for x86_64-pc-windows-gnu with MinGW-w64 and Rust 1.89.0. Install MinGW-w64 GCC and binutils plus NSIS 3.11. Use a UTF-8 locale.

```sh
rustup target add x86_64-pc-windows-gnu
cargo test --locked
cargo clippy --locked --target x86_64-pc-windows-gnu --all-targets -- -D warnings
cargo build --release --locked --target x86_64-pc-windows-gnu
makensis -INPUTCHARSET UTF8 setup.nsi
```

## Version 1.3.1

The optional Upload first switch on the Appearance page controls visual positions only. Data is stored and exported as download followed by upload. Both the Inter and system-font paths use the same order.

The setup directory callback keeps the pending path separate from the confirmed path. It accepts missing paths, uses a dedicated child for a populated parent or drive root, recognizes the registered location and checks write access before stopping the running app. Test new nested paths, non-Latin characters, trailing separators, occupied parents, read-only locations, declined confirmation and in-place upgrades.

See Guide-en.txt and Guide-fa.txt for operating instructions. The translations.txt table is validated and compiled into the binary by build.rs. Installer string resources are in installer-languages.nsh. All eight UI languages use Unicode. Setup requires explicit path confirmation. Do not use /S.

* The dashboard and settings use tiny-skia and Rustybuzz with bundled subsets of Inter, Vazirmatn and Noto Sans CJK. The CJK subset covers UI strings. Some names supplied by the operating system may contain unsupported characters. The custom controls support keyboard navigation and do not implement Windows UI Automation.
* The Inter taskbar display uses the same vector renderer. System fonts use a 3x GDI mask with downsampling. Dimensions follow the font and primary display DPI. The appearance theme and font selectors control the taskbar. The dashboard always uses its own dark palette. The two data colors also apply to the graph.
* Reports use the current calendar hour, day, Monday-based week and month. The application saves up to 366 daily readings and the active day's hourly buckets. The stopwatch is independent of the totals.
* The Connections page requests a local TCP table snapshot only while visible. It counts established connections by PID, without recording peers or attributing transferred byte counts to processes.
* No service, remote tracking, automatic disconnection or PC shutdown is included.

## Implementation and limits

* src/core.rs owns per-interface counter deltas, formatting, settings, position clamping and pixel blending. Its tests run on any host.
* src/win/system.rs uses GetIfTable2, GetSystemTimes and GlobalMemoryStatusEx. Automatic mode adds up active hardware adapters. When none are active the fallback uses a local routing-table lookup and then a single active adapter. Manual selection uses the interface GUID.
* Values represent all traffic on these adapters, including local transfers. Day and session totals span adapter changes. The graph uses up to 60 samples. Idle time over 10 seconds clears the history and suppresses the instantaneous rate on the first new sample.
* src/win/draw.rs uses Win32 GDI and UpdateLayeredWindow. A non-activating overlay follows the main horizontal taskbar. It cannot reserve space among app icons. The tray geometry depends on Explorer window classes. The fallback uses a fixed inset, and a vertical taskbar uses the lower screen edge. Drag horizontally or use the position menu to make adjustments.
* src/win/menu.rs and mod.rs implement the localized context menu, notification icon, single-instance handling and dashboard. A second launch opens the dashboard.
* Setup asks for a writable directory. Settings and up to 366 recorded days of byte counts use HKCU\Software\NavaaSpeed. Startup uses the NavaaSpeed value under HKCU\Software\Microsoft\Windows\CurrentVersion\Run. The standalone EXE shares these preferences but registers startup only on request. Remove the installed version from Windows Settings. For standalone use, turn off startup before deleting the program.

## Windows desktop verification checklist

1. Check the installer language picker and mandatory directory confirmation. Install under a standard user account. Confirm the Start shortcut, notification icon and single-line readout. After two samples start a download, then an upload. Check the chosen interface and compare rates with Windows using equivalent units.
2. Open the dashboard, test F10, right-click and Escape. Toggle CPU/RAM, drag, restart, check placement, change theme and DPI. Check right-click directly between glyphs and after locking movement. Verify live preview, Cancel, Save and temporary hiding via the tray.
3. Test each language, both color pickers and layouts, timer reset, CSV, pinning and process pagination. Check fullscreen, auto-hide, switching adapters, waking from sleep, Explorer restart and starting a second instance.
4. Sign out and back in. Confirm one instance starts when enabled. Disable startup and repeat. Uninstall and check shortcut, startup value and settings cleanup.

Compilation and portable unit tests do not exercise the interactive desktop checks.


## License

Released under the [MIT License](LICENSE). Bundled fonts and dependencies retain their original licenses. See [third-party notices](Notices.txt).

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]
mod calendar;
mod center;
mod core;
mod diagnostics;
mod formats;
mod health;
mod i18n;
mod log;
#[cfg(not(windows))]
mod preview;
mod release;
mod traffic;
mod ui;
#[cfg(windows)]
mod win;
#[cfg(windows)]
fn main() {
    unsafe { win::run() }
}
#[cfg(not(windows))]
fn main() {
    preview::run();
}

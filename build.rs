use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=translations.txt");
    let mut table = String::from("pub fn tr(lang: u32,key:&str)->&'static str{let row=match key{");
    for line in std::fs::read_to_string("translations.txt").unwrap().lines() {
        let (key, vals) = line.split_once('|').unwrap();
        let cols = vals.split('|').collect::<Vec<_>>();
        assert_eq!(cols.len(), 8, "{key}");
        table += &format!("{key:?}=>&{cols:?},");
    }
    table += "_=>return \"?\"};row[lang.min(7) as usize]}";
    std::fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("messages.rs"),
        table,
    )
    .unwrap();

    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=navaa.ico");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let out =
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(if msvc { "app.res" } else { "app.o" });
    let status = if msvc {
        println!("cargo:rustc-link-arg-bin=navaa=/MANIFEST:NO");
        Command::new("rc.exe")
            .arg("/nologo")
            .arg("/fo")
            .arg(&out)
            .arg("app.rc")
            .status()
    } else {
        let tool = env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        });
        Command::new(tool)
            .args(["-i", "app.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
    };
    assert!(status
        .expect("Windows SDK rc.exe or MinGW windres is required")
        .success());
    println!("cargo:rustc-link-arg-bin=navaa={}", out.display());
}

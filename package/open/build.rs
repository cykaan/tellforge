// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Puts Tellforge's logo into `Tellforge.exe` as its icon (Windows only). It needs `windres`
//! (MinGW: `x86_64-w64-mingw32-windres`, or the one named by `WINDRES`); without it the program is
//! built with no icon, and a warning says so.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=tellforge.ico");
    println!("cargo:rerun-if-changed=tellforge.rc");
    println!("cargo:rerun-if-env-changed=WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("tellforge-icon.o");
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| {
        if cfg!(windows) {
            "windres".into()
        } else {
            "x86_64-w64-mingw32-windres".into()
        }
    });
    let made = Command::new(&windres)
        .args(["tellforge.rc", "-O", "coff", "-o"])
        .arg(&out)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .status();
    match made {
        Ok(s) if s.success() => println!("cargo:rustc-link-arg-bins={}", out.display()),
        _ => {
            println!("cargo:warning=Tellforge.exe is built without its icon ({windres} not found)")
        }
    }
}

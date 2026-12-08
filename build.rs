use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=win7_shim.c");

    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());

    // 1. Compile and link Windows 7 SP1 compatibility shim for MinGW (x86_64-pc-windows-gnu)
    if target_env == "gnu" {
        let shim_c = manifest_dir.join("win7_shim.c");
        let shim_o = out_dir.join("win7_shim.o");
        if shim_c.exists() {
            let gcc_candidates = ["x86_64-w64-mingw32-gcc", "gcc"];
            for gcc in gcc_candidates {
                if let Ok(st) = Command::new(gcc)
                    .args([
                        "-O2",
                        "-c",
                        shim_c.to_str().unwrap(),
                        "-o",
                        shim_o.to_str().unwrap(),
                    ])
                    .status()
                {
                    if st.success() {
                        // Link object directly and allow overriding MinGW import stubs
                        let shim_a = out_dir.join("libwin7_shim.a");
                        let ar_ok = ["x86_64-w64-mingw32-ar", "ar"].iter().any(|ar| {
                            Command::new(ar)
                                .args(["rcs", shim_a.to_str().unwrap(), shim_o.to_str().unwrap()])
                                .status()
                                .map(|s| s.success())
                                .unwrap_or(false)
                        });
                        if ar_ok {
                            println!("cargo:rustc-link-search=native={}", out_dir.display());
                            println!("cargo:rustc-link-lib=static:+whole-archive=win7_shim");
                            println!("cargo:rustc-link-arg=-Wl,--allow-multiple-definition");
                        }
                        break;
                    }
                }
            }
        }
    }

    // 2. Embed assets/app.ico into the Windows executable
    let rc_path = out_dir.join("app.rc");
    let res_path = out_dir.join("app.res");
    let ico_path = manifest_dir.join("assets").join("app.ico");
    if ico_path.exists() {
        let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
        let rc_content = format!("1 ICON \"{}\"\n", ico_escaped);
        if std::fs::write(&rc_path, rc_content).is_ok() {
            for tool in ["x86_64-w64-mingw32-windres", "windres"] {
                if let Ok(st) = Command::new(tool)
                    .args([
                        rc_path.to_str().unwrap(),
                        "-O",
                        "coff",
                        "-o",
                        res_path.to_str().unwrap(),
                    ])
                    .status()
                {
                    if st.success() {
                        println!("cargo:rustc-link-arg={}", res_path.display());
                        break;
                    }
                }
            }
        }
    }
}

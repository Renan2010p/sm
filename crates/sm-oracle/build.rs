//! Builds the C port (reference/sm-c) as a test library, without SDL.
use std::path::Path;

fn main() {
    println!("cargo::rustc-check-cfg=cfg(oracle)");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../reference/sm-c/src");
    println!("cargo::rerun-if-changed={}", src.display());
    println!("cargo::rerun-if-changed=csrc");
    println!("cargo::rerun-if-env-changed=SM_ORACLE_TRACE");
    // SM_ORACLE_TRACE=1: records every C function executed (coverage map).
    let trace = std::env::var_os("SM_ORACLE_TRACE").is_some();
    if !src.join("snes/ppu.c").exists() {
        println!("cargo::warning=reference/sm-c missing: oracle tests will be skipped");
        return;
    }
    let mut b = cc::Build::new();
    let skip = ["main.c", "opengl.c", "glsl_shader.c", "config.c"];
    for dir in [src.clone(), src.join("snes")] {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            if p.extension().is_some_and(|x| x == "c") && !skip.contains(&name.as_str()) {
                b.file(p);
            }
        }
    }
    // No `-I` for the port's directory: its features.h would shadow glibc's.
    if trace {
        b.flag("-finstrument-functions");
    }
    cc::Build::new()
        .file("csrc/harness.c")
        .define("SM_TRACE", if trace { "1" } else { "0" })
        .opt_level(2)
        .warnings(false)
        .compile("sm_c_harness");
    b.opt_level(2).warnings(false).define("NDEBUG", None).compile("sm_c");
    println!("cargo::rustc-cfg=oracle");
}

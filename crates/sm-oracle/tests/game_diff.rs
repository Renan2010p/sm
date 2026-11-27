//! Differential game test, the player's main path:
//! full opening → Start → file A → new game → START GAME → intro
//! (A every 400 frames to turn the pages) → gameplay on Ceres (frame 10356).
//! Override with `INPUT="..."` and `GAME_DIFF_FRAMES=n`.
#![cfg(oracle)]

const ROM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sm.smc");
const SCRIPT: &str = "1700:start,1800:start,2000:start,3600:a,4000:a,4400:a,4800:a,5200:a,5600:a,6000:a,6400:a,6800:a,7200:a,7600:a,8000:a,8400:a,8800:a,9200:a,9600:a,10000:a";

#[test]
fn rust_matches_c_main_path() {
    if !std::path::Path::new(ROM).exists() {
        eprintln!("sm.smc missing — test skipped");
        return;
    }
    let script = sm_oracle::InputScript::parse(&std::env::var("INPUT").unwrap_or_else(|_| SCRIPT.into()));
    let max = std::env::var("GAME_DIFF_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(12000);
    match sm_oracle::diff_from_boot(ROM, &script, max) {
        Ok(n) => {
            eprintln!("{n} identical frames (WRAM, SRAM, VRAM, CGRAM, OAM and pixels)");
            assert!(n > 0);
        }
        Err(e) => panic!("{e}"),
    }
}

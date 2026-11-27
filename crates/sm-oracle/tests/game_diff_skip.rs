//! Differential test: a player who presses Start during the opening to skip
//! straight to the title screen (path reported while testing at frame 263), and
//! then continues up to START GAME.
#![cfg(oracle)]

const ROM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sm.smc");
const SCRIPT: &str = "263:start,500:start,700:start,900:start";

#[test]
fn rust_matches_c_skip_opening() {
    if !std::path::Path::new(ROM).exists() {
        eprintln!("sm.smc missing — test skipped");
        return;
    }
    let script = sm_oracle::InputScript::parse(SCRIPT);
    match sm_oracle::diff_from_boot(ROM, &script, 2000) {
        Ok(n) => {
            eprintln!("{n} identical frames");
            assert!(n >= 916, "stopped before START GAME: {n}");
        }
        Err(e) => panic!("{e}"),
    }
}

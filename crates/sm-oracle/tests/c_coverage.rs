//! Coverage map: which C functions run and on which frame they first appear.
//! `SM_ORACLE_TRACE=1 COVER_FRAMES=2618 cargo test -p sm-oracle --release --test c_coverage -- --ignored --nocapture`
//! Prints "rel first_frame" per function; names come from the binary's `nm`.
#![cfg(oracle)]

#[test]
#[ignore]
fn coverage() {
    let rom = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sm.smc");
    let Some(mut g) = sm_oracle::game::CGame::new(rom) else { return };
    let n: i32 = std::env::var("COVER_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(400);
    let script = sm_oracle::InputScript::from_env("INPUT");
    for f in 0..n {
        g.trace_set_frame(f);
        g.run_frame(script.pad(f as u64));
    }
    let mut t = g.trace();
    t.sort_by_key(|x| x.1);
    let exe = std::env::current_exe().unwrap();
    println!("BIN {}", exe.display());
    for (rel, first) in t {
        println!("FN {rel} {first}");
    }
}

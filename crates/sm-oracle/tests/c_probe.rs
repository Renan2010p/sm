//! Probe: shows the timeline of the C game's first frames.
//! `cargo test -p sm-oracle --release --test c_probe -- --ignored --nocapture`
#![cfg(oracle)]

#[test]
#[ignore]
fn probe_boot_timeline() {
    let rom = concat!(env!("CARGO_MANIFEST_DIR"), "/../../sm.smc");
    let Some(mut g) = sm_oracle::game::CGame::new(rom) else {
        eprintln!("no ROM");
        return;
    };
    let n: u32 = std::env::var("PROBE_FRAMES").ok().and_then(|s| s.parse().ok()).unwrap_or(400);
    let script = sm_oracle::InputScript::from_env("INPUT");
    let mut last = (u16::MAX, u16::MAX, u16::MAX);
    for f in 0..n {
        g.run_frame(script.pad(f as u64));
        // game_state, cinematic_function ($7E:1F51), menu_index ($7E:0727)
        let st = (g.ram_u16(0x998), g.ram_u16(0x1F51), g.ram_u16(0x727));
        let lit = g.pixels().iter().filter(|&&p| p != 0).count();
        if let Ok(dir) = std::env::var("PROBE_SHOTS")
            && std::env::var("SHOT_FRAMES").unwrap_or_default().split(',').any(|x| x == f.to_string())
        {
            sm_oracle::write_png(&format!("{dir}/c{f:04}.png"), 256, 224, g.pixels()).unwrap();
        }
        if st != last {
            eprintln!(
                "frame {f:4}: game_state={:2} cinematic_function=${:04X} menu_index={:3} INIDISP={:02X} lit pixels={lit}",
                st.0,
                st.1,
                st.2,
                g.wram()[0x51]
            );
            last = st;
        }
    }
}

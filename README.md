<div align="center">

# sm-rs

**A native, memory-safe Super Metroid engine written in Rust.**

[![CI](https://github.com/Renan2010p/sm/actions/workflows/ci.yml/badge.svg)](https://github.com/Renan2010p/sm/actions/workflows/ci.yml)
[![License: GPL v3](https://img.shields.io/badge/license-GPL--3.0-blue.svg)](LICENSE)
![Rust 2024](https://img.shields.io/badge/rust-2024%20edition-orange.svg)
![no_std core](https://img.shields.io/badge/core-no__std-success.svg)
![unsafe: forbidden](https://img.shields.io/badge/unsafe-forbidden-success.svg)

</div>

---

sm-rs runs Super Metroid as **native code**. It does not emulate a CPU. The game
logic is a faithful Rust port of the [snesrev/sm](https://github.com/snesrev/sm)
reverse-engineering project. Your own ROM is used **only as an asset source**:
graphics, palettes, rooms and music are read from it at runtime.

> [!IMPORTANT]
> This repository contains **no copyrighted game data**. You must supply your own
> legally obtained Super Metroid ROM (NTSC, SHA-1
> `da957f0d63d14cb441d215462904c4fa8519c613`).

## Highlights

- **Native, not emulated.** There is no 65816 or SPC700 interpreter, neither in the game nor in its tests.
- **Safe by construction.** `unsafe_code = "forbid"` applies to every crate that ships. Game memory is reached only through typed descriptors that wrap like the hardware does, so there is no UB and no out-of-bounds access.
- **Freestanding core.** The game logic, renderer and ROM loader are `#![no_std]`. They build for bare-metal targets such as `thumbv7em-none-eabihf`, which keeps console ports within reach.
- **Safe parallelism.** Simulation and video run on separate threads. The PPU renders scanlines in parallel with rayon, over immutable per-line state.
- **Verified frame by frame.** A differential oracle runs the original C port next to the Rust code. It compares WRAM, SRAM, VRAM, CGRAM, OAM and every pixel on every frame.
- **Widescreen-ready renderer.** The PPU has a configurable number of extra columns on each side, and the HUD stays centered.
- **Hack-aware.** IPS/BPS patches are applied at load time. Data-only hacks work as-is, and code-modifying hacks are detected and reported.

## Status

The port follows the player's path, one verified frame at a time.

| Milestone | State |
|---|---|
| Boot, Nintendo logo, opening cinematic, title screen | ✅ identical to C |
| File select, new game, options menu, START GAME | ✅ identical to C |
| Story intro with playable flashbacks (Samus engine, collision, projectiles) | ✅ identical to C (frames 0–10259) |
| Ceres Station: room loading and gameplay | 🚧 in progress |
| Zebes | ⏳ planned |
| Native audio (music/SFX driver + DSP) | ⏳ planned |

When the game reaches code that is not ported yet, it pauses cleanly and logs the
original function name and its ROM address. It never crashes.

## Getting started

**Requirements:** a recent stable Rust toolchain (edition 2024) and your own ROM.

```sh
git clone git@github.com:Renan2010p/sm.git
cd sm
cp /path/to/your/rom.sfc sm.smc        # never committed (.gitignore)
cargo run --release -- sm.smc
```

Apply a hack patch at startup:

```sh
cargo run --release -- sm.smc --patch my-hack.bps
```

Capture frames headless, which is handy for debugging and regression checks:

```sh
cargo run --release --bin sm-shot -- --input "1700:start,1800:start" sm.smc 2000 out.png
```

### Controls

| SNES | Keyboard |
|---|---|
| D-pad | Arrow keys |
| B / A / Y / X | Z / X / A / S |
| L / R | C / V |
| Start / Select | Enter / Right Shift |
| Quit | Esc |

## Architecture

```
crates/
  sm-types     no_std   typed WRAM/SRAM, LoROM addressing, SNES arithmetic
  sm-rom       no_std   ROM loading and validation, IPS/BPS patching
  snes-ppu     no_std   scanline renderer (modes 1 and 7), optional parallelism
  snes-hw      no_std   bus, $42xx registers, DMA/HDMA, with no CPU
  sm-game      no_std   game logic, one module per original ROM bank
  sm-frontend  std      winit + wgpu desktop frontend, `sm-shot` capture tool
  sm-oracle    dev      the C port built as a test library (the only FFI crate)
```

For the full design, see **[ARCHITECTURE.md](ARCHITECTURE.md)**. It covers the
execution model, memory layout, coroutines, threading, hack support and the
roadmap.

## Development

```sh
cargo test --workspace                 # unit tests (ROM tests skip without sm.smc)
cargo clippy --workspace --all-targets
cargo build -p sm-game --target thumbv7em-none-eabihf   # freestanding check
```

### Differential testing against the C port

```sh
git clone https://github.com/snesrev/sm reference/sm-c
cargo test -p sm-oracle --release --test game_diff -- --nocapture
```

This test runs both implementations from power-on with the same scripted input.
It reports the first byte or pixel that differs, together with the name of the
RAM variable involved. Porting is guided by coverage: the C build records which
functions run on which frame (`SM_ORACLE_TRACE=1`), so the next functions to
port are always known.

## Legal

Super Metroid is a trademark of Nintendo. This project is not affiliated with
or endorsed by Nintendo. No ROM, asset or copyrighted game data is included in
or distributed with this repository.

## Credits

- [snesrev/sm](https://github.com/snesrev/sm): the reverse-engineered C
  implementation this port is based on (MIT; see
  [`LICENSES/MIT-snesrev-sm.txt`](LICENSES/MIT-snesrev-sm.txt)).

## License

Licensed under the **GNU General Public License v3.0**. See [LICENSE](LICENSE).

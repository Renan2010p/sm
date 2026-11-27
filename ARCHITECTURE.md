# Architecture — native Super Metroid in Rust

A **native** port of Super Metroid built on the reverse engineering work of
[snesrev/sm](https://github.com/snesrev/sm) (~120k lines of C). There is no CPU
emulation: all game logic is Rust code. The original ROM, supplied by the user
(`sm.smc`, SHA-1 `da957f0d63d14cb441d215462904c4fa8519c613`), is used only as an
**asset source**: graphics, palettes, rooms, tables, music and samples are read
from it at runtime. Nothing from the ROM is distributed.

## How the game runs without emulation

```
             user's ROM (data only)
                    │ reads
                    ▼
 ┌──────────────── sm-game (native Rust) ─────────────────┐
 │ main loop, Samus, enemies, PLMs, rooms, menus…          │
 │ state in Memory (same layout as the SNES RAM)           │
 └──────┬───────────────────────────────┬──────────────────┘
        │ VRAM/CGRAM/OAM + registers    │ music/SFX commands
        ▼                               ▼
   snes-ppu (renderer)            sm-audio (native sound driver,
   composes the 256×224 image      port of spc_player.c) → DSP (synthesis)
        │                               │
        ▼                               ▼
   wgpu (screen)                  cpal (speakers)
```

- **PPU** = the SNES "painter". It takes tiles and palettes and composes layers,
  sprites, transparency and Mode 7. This is rendering, not code emulation.
- **DSP** = the sound chip's synthesizer. The music *sequencer*, which ran as
  SPC700 code on the SNES, is native too (`spc_player.c` already did that in C).

## Goals and how each one is met

| Goal | Decision |
|---|---|
| **Native** | 100% Rust logic, no 65816 or SPC700 interpreter, neither in the game nor in the tests. |
| **Safe** | `unsafe_code = "forbid"` across the workspace. Game memory is only accessed through typed descriptors (`Var<T>`, `ArrVar<T>`) with hardware *wrap* semantics: no out-of-bounds reads and no UB. |
| **Portable** | `#![no_std]` core, endian-neutral (bytes are always read as explicit little-endian; the C code uses `*(uint16*)` and only runs on little-endian CPUs). Builds for bare metal (`thumbv7em-none-eabihf`). Video and audio live behind a swappable frontend (consoles later). |
| **Safe parallelism** | Simulation, video and audio threads communicating through channels and atomics. The PPU renders scanlines in parallel (rayon) over immutable state. |
| **Hacks** | See the dedicated section below. |
| **Fast** | No SDL, wgpu, multi-threaded PPU, LTO, no per-frame allocations. |
| **Modular** | One crate per subsystem, no global state. |

## Crate map

```
crates/
  sm-types     no_std   Memory (WRAM+SRAM), Var/ArrVar, generated vars.rs, Addr24/LoROM, SNES arithmetic
  sm-rom       no_std   Rom (loading, header, SHA-1, Vanilla/Hack), IPS/BPS patches
  snes-ppu     no_std   renderer (port of snes/ppu.c), parallel scanlines with the "parallel" feature
  snes-hw      no_std   peripherals used by native code: bus, $42xx, DMA/HDMA (no CPU)
  sm-game      no_std   game logic: one module per ROM bank (bank80, bank82, bank90…)
  sm-frontend  std      `sm` binary (winit + wgpu, simulation thread, input) and
                        `sm-shot` (runs headless and saves frames as PNG)
  sm-oracle    std, dev the C port compiled through `cc`, for tests only (see Verification);
                        the only crate with `unsafe` (FFI), never linked into the game
planned:
  sm-audio     no_std   native sound driver (spc_player.c) + DSP (snes/dsp.c)
tools/
  gen_vars.py           variables*.h → crates/sm-types/src/vars.rs
  gen_consts.py         funcs.h + ida_types.h → crates/sm-game/src/consts.rs (fnXxx/addr_kXxx)
  extract_c.py, c_table.py, c_array_to_rust.py, coverage_names.py   porting helpers
```

## Key decisions

### 1. No global state
All mutable state lives in `Game`. `Game: Clone`, so a save state is a
`clone()`.

### 2. Memory keeps the SNES layout
`tools/gen_vars.py` turns the ~1,100 `#define`s in `variables.h` into typed
constants and accessors:

```rust
pub const SAMUS_X_POS: Var<u16> = Var::new(Region::Wram, 0x00AF6);
self.m.set_samus_x_pos(self.m.samus_x_pos().wrapping_add(1));
```

Keeping the original layout is what enables cartridge-compatible saves (SRAM),
byte-for-byte comparison against the C port, and hacks that rely on well-known
addresses.

### 3. Assets are read from the ROM at runtime
Just like the C port: the code reads tables and pointers straight from the ROM
(`Rom::u16`, `Rom::slice_from`). Nothing is pre-extracted or embedded in the
binary.

### 4. Coroutines
The C code uses macros (`COROUTINE_BEGIN/AWAIT`) for functions that wait for the
next frame halfway through (room loading, pausing…). In Rust they become
explicit state machines, with the state kept in the same `coroutine_state_N`
RAM variables.

### 5. Verification without an emulator (`sm-oracle`)
The C port is already native. A development-only crate builds it as a library
(through `cc`). The tests run C and Rust side by side with the same ROM and the
same recorded inputs, and compare WRAM, SRAM, VRAM, CGRAM, OAM and every pixel
on every frame. Any divergence points at the mis-ported function. None of this
ends up in the final binary.

### Functions not ported yet
The game never panics on missing code: `Game::unported()` records the first
unported function and the game pauses there (the frontend logs its name and
ROM address). The differential test stops at that frame, so every newly ported
function automatically extends the verified frame range.

### Coverage-guided porting
To know exactly what to port next, the C code is built with
`-finstrument-functions` and records every function executed together with the
first frame it ran on:

```sh
SM_ORACLE_TRACE=1 COVER_FRAMES=2618 cargo test -p sm-oracle --release \
  --test c_coverage -- --ignored --nocapture
```

Addresses are resolved with `nm` on the test binary. Button scripts
(`INPUT="1700:start,1800:a"`, each entry holds the buttons for 4 frames) make C
and Rust follow the same path; `game_diff` defaults to the player's main path in
`tools/input_new_game.txt`, and `sm-shot --input` captures any point along it.
The workflow is: run coverage up to the next milestone, port the new functions,
and let `game_diff` confirm them frame by frame.

### 6. Threads

```
 main (winit/wgpu)  ──Joypad (AtomicU16)──▶  sm-sim (60.0988 Hz)
        ▲                                     │  Game::run_frame
        └──── Box<Frame> (channel, recycled) ──┘  PPU: scanlines → rayon pool
                                              │
                                   sound commands (SPSC ring buffer)
                                              ▼
                                      audio (cpal callback: driver + DSP)
```

## Hack support

Without emulation, a hack only works if the native code knows what it does:

| Kind of hack | Works? |
|---|---|
| **Data only** (rooms, graphics, palettes, enemies and items made in SMILE, text) | Yes: the native game reads everything from the ROM. |
| **ASM patches** (new or changed 65816 code, as in most large hacks) | Not on their own. On load, the port compares the bytes of known functions against the vanilla ROM and reports which ones were changed. |
| **Rust mods** | Planned: native extension points (hooks on game events and replaceable tables), a better way than ASM to build new hacks. |

## Roadmap

| Phase | Deliverable | C source |
|---|---|---|
| 0 ✅ | workspace, typed memory, ROM + IPS/BPS, wgpu window, simulation thread | `types.h`, `variables.h`, `main.c` |
| 1 ✅ | `snes-ppu`: complete, parallel renderer with configurable width (widescreen groundwork), validated against C by `sm-oracle` | `snes/ppu.c` |
| 2 ✅ | `sm-oracle`: the whole C game as a headless library; compares WRAM, SRAM, VRAM, CGRAM, OAM and pixels every frame | `sm_rtl.c`, `main.c` |
| 3 ✅ | core: reset, NMI, DMA/HDMA, VRAM queues, `GameState` loop, "Nintendo" screen identical to C on frames 0–150 | `sm_80.c`, `sm_82.c`, `sm_8b.c` |
| 4 🚧 | coverage-guided porting along the player's path: opening and title screen ✅ → file select → new game → OPTION MODE → START GAME ✅ → intro with playable flashbacks, Samus engine (banks 90/91/94) ✅ (frames 0–10259 identical to C) → loading and gameplay on Ceres → Zebes | `sm_*.c` |
| 5 | `sm-audio`: native music/SFX driver + DSP, cpal output | `spc_player.c`, `snes/dsp.c` |
| 6 | extras: config, saves, widescreen, mod API, more frontends | — |

## Running

```sh
cargo run --release -- sm.smc [--patch hack.bps]
```

Keyboard: arrows, Z=B, X=A, A=Y, S=X, C=L, V=R, Enter=Start, Right Shift=Select, Esc quits.

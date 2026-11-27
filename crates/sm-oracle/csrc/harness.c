// Headless harness for the C port: replaces main.c (SDL) for the oracle.
// Runs the game in native mode (RM_MINE), without checking against the emulator.
#include <stdbool.h>
#include <stdint.h>
#include <string.h>
#include "../../../reference/sm-c/src/types.h"
#include "../../../reference/sm-c/src/sm_rtl.h"
#include "../../../reference/sm-c/src/snes/snes.h"
#include "../../../reference/sm-c/src/snes/ppu.h"
#include "../../../reference/sm-c/src/spc_player.h"

#include <stdio.h>
#include <stdlib.h>

// Globals and functions that main.c (SDL) used to define.
bool g_new_ppu = true;
bool g_debug_flag;
bool g_other_image;
struct SpcPlayer *g_spc_player;
int g_got_mismatch_count;
void Die(const char *error) { fprintf(stderr, "Die: %s\n", error); abort(); }
void Warning(const char *error) { fprintf(stderr, "Warning: %s\n", error); }
void RtlApuLock(void) {}
void RtlApuUnlock(void) {}

extern Snes *g_snes;
extern uint8 g_runmode;
Snes *SnesInit(const char *filename);

static uint32_t g_pixels[256 * 240];

int sm_c_init(const char *rom_path) {
  Snes *s = SnesInit(rom_path);
  if (!s) return 0;
  g_runmode = 1;  // RM_MINE: native code only
  // snes_init does not initialize this field (malloc); main.c sets it every
  // frame. Without this the C code draws or not depending on heap garbage.
  s->disableRender = false;
  g_spc_player = SpcPlayer_Create();
  SpcPlayer_Initialize(g_spc_player);
  PpuBeginDrawing(s->snes_ppu, (uint8_t *)g_pixels, 256 * 4, 0);
  PpuBeginDrawing(s->my_ppu, (uint8_t *)g_pixels, 256 * 4, 0);
  return 1;
}

// `input` in the C port's format (bit 0 = B ... bit 11 = R).
void sm_c_run_frame(uint16_t input) {
  g_snes->disableRender = false;
  RtlRunFrame(input);
}

uint8_t *sm_c_ram(void) { return g_ram; }
uint8_t *sm_c_sram(void) { return g_sram; }
uint16_t *sm_c_vram(void) { return g_snes->ppu->vram; }
uint16_t *sm_c_cgram(void) { return g_snes->ppu->cgram; }
uint16_t *sm_c_oam(void) { return g_snes->ppu->oam; }
uint8_t *sm_c_high_oam(void) { return g_snes->ppu->highOam; }
uint32_t *sm_c_pixels(void) { return g_pixels; }
uint8_t sm_c_apu_port(int i) { return 0; }

// ---------------------------------------------------------------- coverage
#define NO_INSTR __attribute__((no_instrument_function))
static uintptr_t g_trace_fn[32768];
static int g_trace_first[32768];
static int g_trace_n, g_trace_frame;

#if SM_TRACE
void NO_INSTR __cyg_profile_func_enter(void *fn, void *site) {
  uintptr_t f = (uintptr_t)fn;
  unsigned h = (unsigned)(f >> 2) & 32767;
  while (g_trace_fn[h]) {
    if (g_trace_fn[h] == f) return;
    h = (h + 1) & 32767;
  }
  g_trace_fn[h] = f;
  g_trace_first[h] = g_trace_frame;
  g_trace_n++;
}
void NO_INSTR __cyg_profile_func_exit(void *fn, void *site) {}
#endif

void NO_INSTR sm_c_trace_set_frame(int f) { g_trace_frame = f; }
// Walks the table: returns the address relative to sm_c_init and the 1st frame.
int NO_INSTR sm_c_trace_get(int slot, intptr_t *rel, int *first) {
  if (slot < 0 || slot >= 32768 || !g_trace_fn[slot]) return 0;
  *rel = (intptr_t)g_trace_fn[slot] - (intptr_t)(uintptr_t)&sm_c_init;
  *first = g_trace_first[slot];
  return 1;
}

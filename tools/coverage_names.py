#!/usr/bin/env python3
"""Converts the output of tests/c_coverage.rs into "frame file.c Function".

Usage:
  SM_ORACLE_TRACE=1 INPUT="..." COVER_FRAMES=N cargo test -p sm-oracle --release \
      --test c_coverage -- --ignored --nocapture 2>/dev/null > cover.txt
  python3 -I tools/coverage_names.py cover.txt > cover_named.txt
"""
import glob, re, subprocess, sys

lines = open(sys.argv[1]).read().splitlines()
binary = next(l.split(' ', 1)[1] for l in lines if l.startswith('BIN '))
syms, base = {}, None
for l in subprocess.run(['nm', binary], capture_output=True, text=True).stdout.splitlines():
    parts = l.split()
    if len(parts) == 3 and parts[1] in 'tT':
        syms[int(parts[0], 16)] = parts[2]
        if parts[2] == 'sm_c_init':
            base = int(parts[0], 16)
src = {}
for f in glob.glob('reference/sm-c/src/*.c') + glob.glob('reference/sm-c/src/snes/*.c'):
    for m in re.finditer(r'^[A-Za-z][\w\s\*]*?\b(\w+)\s*\([^;{]*\)\s*\{', open(f, errors='ignore').read(), re.M):
        src.setdefault(m.group(1), f.split('/')[-1])
out = []
for l in lines:
    if l.startswith('FN '):
        _, rel, first = l.split()
        name = syms.get(base + int(rel), '?')
        out.append((int(first), src.get(name, '?'), name))
for first, f, n in sorted(out):
    print(f'{first:6} {f:14} {n}')

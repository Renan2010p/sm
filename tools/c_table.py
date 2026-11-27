#!/usr/bin/env python3
"""Prints the definitions of C-port tables/macros by name.
Usage: python3 -I tools/c_table.py kPoseParams off_91F4A2 ..."""
import glob, re, sys
files = glob.glob('reference/sm-c/src/*.c') + glob.glob('reference/sm-c/src/*.h')
texts = {f: open(f, errors='ignore').read() for f in files}
for name in sys.argv[1:]:
    found = False
    for f, t in texts.items():
        m = re.search(r'^#define\s+' + re.escape(name) + r'\b[^\n]*', t, re.M)
        if m:
            print(f'{f.split("/")[-1]}: {m.group(0)}'); found = True; break
        m = re.search(r'^[^\n;()]*\b' + re.escape(name) + r'\s*\[[^\]]*\]\s*=\s*\{', t, re.M)
        if m:
            i = t.index('{', m.start()); d = 1; j = i + 1
            while d: d += (t[j] == '{') - (t[j] == '}'); j += 1
            body = t[m.start():j]
            print(f'{f.split("/")[-1]}: ' + (body if len(body) < 1500 else body[:1500] + ' …')); found = True; break
    if not found:
        print(f'??? {name}')

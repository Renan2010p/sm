#!/usr/bin/env python3
# Extracts function bodies from the C port: python3 -I tools/extract_c.py reference/sm-c/src/sm_90.c Func1 Func2 ...
import sys, re
src = open(sys.argv[1], errors='ignore').read()

def body_end(i):
    """Index just past the '}' closing the brace opened at i-1 (skips comments/strings)."""
    depth, n = 1, len(src)
    while i < n and depth:
        c = src[i]
        if src.startswith('//', i):
            i = src.find('\n', i); i = n if i < 0 else i; continue
        if src.startswith('/*', i):
            i = src.find('*/', i + 2); i = n if i < 0 else i + 2; continue
        if c in '"\'':
            j = i + 1
            while j < n and src[j] != c:
                j += 2 if src[j] == '\\' else 1
            i = j + 1; continue
        depth += (c == '{') - (c == '}')
        i += 1
    return i

for name in sys.argv[2:]:
    m = re.search(r'^[A-Za-z][^\n;]*?\b' + re.escape(name) + r'\s*\([^;{]*\)\s*\{', src, re.M)
    if not m:
        print(f'// ??? {name}'); continue
    print(src[m.start():body_end(m.end())]); print()

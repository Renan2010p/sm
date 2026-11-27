#!/usr/bin/env python3
"""Converts constant arrays of the C port into Rust `const`s.
Usage: python3 -I tools/c_array_to_rust.py file.c CName:RUST_NAME:type [...]
Ex.:  ... sm_8b.c kSetSomeStuffForSpriteObject_6_Tab:SPR6_TAB:i16"""
import re, sys
src = open(sys.argv[1], errors='ignore').read()
for spec in sys.argv[2:]:
    cname, rname, ty = spec.split(':')
    m = re.search(r'\b' + re.escape(cname) + r'\s*\[\s*\d*\s*\]\s*=\s*\{(.*?)\};', src, re.S)
    body = re.sub(r'//[^\n]*', '', m.group(1))
    vals = [int(v, 0) for v in re.findall(r'-?(?:0x[0-9a-fA-F]+|\d+)', body)]
    bits = int(ty[1:]); signed = ty[0] == 'i'
    def conv(v):
        v &= (1 << bits) - 1
        if signed and v >= 1 << (bits - 1): v -= 1 << bits
        return str(v)
    print(f'/// `{cname}`')
    print(f'pub(crate) const {rname}: [{ty}; {len(vals)}] = [')
    for i in range(0, len(vals), 12):
        print('    ' + ', '.join(conv(v) for v in vals[i:i+12]) + ',')
    print('];')

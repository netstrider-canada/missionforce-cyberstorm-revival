#!/usr/bin/env python3
"""Carry an executable or DLL patch table from one build of the game to another (design leg 7,
section 2.1). Every address and original byte in the output is read from the target file, never
typed: each patch site (and each picture-scale site) is found in the target by searching for the
source file's bytes around it with every absolute address operand and every call/jump
displacement treated as "any value", widening the surrounding context until exactly one match
remains. A site with no single match stops the run.

The new bytes of each patch are the source's new bytes with their address operands moved:
- an operand that also appears in the source's original bytes takes the value the target file
  has at that position (the game moved it, the target says where to);
- any other absolute operand in the engine's variable range moves by --var-delta, which the run
  first confirms is the shift of every variable operand found in the original bytes;
- a call displacement is recomputed from the source's target address through --fn-map.
The structure is checked: the positions where new differs from original must be the same in
the source and the result. With --engine, the [engine] map is re-derived from the target's
site bytes (each address read from the instruction that uses it) and its variables are checked
against --var-delta.

Usage:
  tools/port-table.py --src-file <1.00 file> --dst-file <1.10 file> --table <1.00 toml>
      [--var-delta 0x76d4] [--fn-map 0x0047aff0=0x00480bf0 ...] [--engine] > <new toml>
Prints a report on stderr. Standard library only; reads the files, writes only stdout.
"""

import argparse
import re
import struct
import sys
import tomllib


def sections(b):
    """(image base, [(name, va, vsize, raw, rawsize)]) of a PE file."""
    pe = struct.unpack_from('<I', b, 0x3c)[0]
    nsec = struct.unpack_from('<H', b, pe + 6)[0]
    opt = struct.unpack_from('<H', b, pe + 20)[0]
    base = struct.unpack_from('<I', b, pe + 24 + 28)[0]
    out, off = [], pe + 24 + opt
    for _ in range(nsec):
        name = b[off:off + 8].rstrip(b'\0').decode('latin1')
        vsize, va, rawsize, raw = struct.unpack_from('<IIII', b, off + 8)
        out.append((name, va, vsize, raw, rawsize))
        off += 40
    return base, out


def va2off(pe, v):
    base, secs = pe
    for _, va, _, raw, rawsize in secs:
        if base + va <= v < base + va + rawsize:
            return raw + (v - base - va)
    return None


def off2va(pe, o):
    base, secs = pe
    for _, va, _, raw, rawsize in secs:
        if raw <= o < raw + rawsize:
            return base + va + (o - raw)
    return None


def is_abs(v, lo, hi):
    return lo <= v < hi


def masked(chunk, lo, hi):
    """A regex for `chunk` with rel32 after E8/E9 and absolute dwords in [lo, hi) as wildcards."""
    out, i = b'', 0
    while i < len(chunk):
        if chunk[i] in (0xe8, 0xe9) and i + 5 <= len(chunk):
            out += re.escape(bytes([chunk[i]])) + b'....'
            i += 5
            continue
        if i + 4 <= len(chunk) and is_abs(struct.unpack_from('<I', chunk, i)[0], lo, hi):
            out += b'....'
            i += 4
            continue
        out += re.escape(bytes([chunk[i]]))
        i += 1
    return re.compile(out, re.S)


def find(src, spe, dst, dpe, va, n, lo, hi, what):
    """The target VA of the n-byte site at source `va`: exactly one masked match, or stop."""
    o = va2off(spe, va)
    if o is None:
        sys.exit(f'{what}: {va:#x} is not in the source file')
    for c in (0, 8, 16, 32, 64, 128, 256):
        rx = masked(src[o - c:o + n + c], lo, hi)
        hits = [m.start() + c for m in rx.finditer(dst)]
        if len(hits) == 1:
            nva = off2va(dpe, hits[0])
            print(f'{what:8} {va:08x} -> {nva:08x} (context {c})', file=sys.stderr)
            return nva
        # No break on zero hits: a narrow context can cut an operand in half, which a wider one
        # then masks whole.
    sys.exit(f'{what}: no single match in the target (last try: {len(hits)} hits)')


def operand_pairs(old, new, lo, hi):
    """{source operand: target operand} for every absolute dword at the same position."""
    pairs = {}
    i = 0
    while i + 4 <= len(old):
        v = struct.unpack_from('<I', old, i)[0]
        if is_abs(v, lo, hi):
            pairs[v] = struct.unpack_from('<I', new, i)[0]
            i += 4
        else:
            i += 1
    return pairs


def hexs(b):
    return ' '.join(f'{x:02x}' for x in b)


def main():
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument('--src-file', required=True)
    ap.add_argument('--dst-file', required=True)
    ap.add_argument('--table', required=True)
    ap.add_argument('--var-delta', type=lambda s: int(s, 0), default=None,
                    help='shift of the engine variables (0x00500000..0x00530000)')
    ap.add_argument('--fn-map', nargs='*', default=[], help='source=target function addresses')
    ap.add_argument('--abs-range', default='0x00400000-0x00530000')
    ap.add_argument('--engine', action='store_true', help='also re-derive [engine] and [[site]]')
    a = ap.parse_args()
    lo, hi = (int(x, 0) for x in a.abs_range.split('-'))
    var_lo, var_hi = 0x00500000, 0x00530000
    fn_map = {int(k, 0): int(v, 0) for k, v in (x.split('=') for x in a.fn_map)}
    src, dst = open(a.src_file, 'rb').read(), open(a.dst_file, 'rb').read()
    spe, dpe = sections(src), sections(dst)
    table = tomllib.load(open(a.table, 'rb'))
    seen_var_deltas = set()
    out = []

    for p in table['patch']:
        orig = bytes.fromhex(p['original'])
        newb = bytearray.fromhex(p['new'])
        nva = find(src, spe, dst, dpe, p['va'], len(orig), lo, hi, p['id'])
        o = va2off(dpe, nva)
        dorig = dst[o:o + len(orig)]
        pairs = operand_pairs(orig, dorig, lo, hi)
        for s_, d_ in pairs.items():
            if is_abs(s_, var_lo, var_hi):
                seen_var_deltas.add(d_ - s_)
        # Move the operands in the new bytes, remembering which byte positions are operands.
        operand_at = set()
        i = 0
        while i < len(newb):
            if newb[i] == 0xe8 and i + 5 <= len(newb) and (i >= len(orig) or orig[i] != 0xe8 or newb[i:i + 5] != orig[i:i + 5]):
                rel = struct.unpack_from('<i', newb, i + 1)[0]
                tgt = (p['va'] + i + 5 + rel) & 0xffffffff
                if tgt not in fn_map:
                    sys.exit(f"{p['id']}: call to {tgt:#x} in the new bytes has no --fn-map entry")
                nrel = (fn_map[tgt] - (nva + i + 5)) & 0xffffffff
                struct.pack_into('<I', newb, i + 1, nrel)
                operand_at.update(range(i + 1, i + 5))
                i += 5
                continue
            if i + 4 <= len(newb):
                v = struct.unpack_from('<I', newb, i)[0]
                if is_abs(v, lo, hi):
                    if v in pairs:
                        struct.pack_into('<I', newb, i, pairs[v])
                    elif is_abs(v, var_lo, var_hi) and a.var_delta is not None:
                        struct.pack_into('<I', newb, i, v + a.var_delta)
                    else:
                        sys.exit(f"{p['id']}: operand {v:#x} in the new bytes cannot be moved")
                    operand_at.update(range(i, i + 4))
                    i += 4
                    continue
            i += 1
        # Structure check: outside the moved operands, the same positions change in source and
        # result (inside an operand, which bytes differ depends on the addresses).
        sdiff = [k for k in range(len(orig)) if k not in operand_at and orig[k] != bytes.fromhex(p['new'])[k]]
        ddiff = [k for k in range(len(orig)) if k not in operand_at and dorig[k] != newb[k]]
        if sdiff != ddiff:
            sys.exit(f"{p['id']}: changed positions differ ({sdiff} vs {ddiff})")
        out.append((p, nva, dorig, bytes(newb)))

    if a.var_delta is not None:
        bad = {d for d in seen_var_deltas if d != a.var_delta}
        if bad:
            sys.exit(f'variable operands moved by {sorted(hex(d) for d in bad)}, not {a.var_delta:#x}')

    print(f'# Ported by tools/port-table.py from {a.table} (source {a.src_file.split("/")[-1]}).')
    print('# Every address and original byte below was read from the target file by the tool.')
    for p, nva, dorig, newb in out:
        print('\n[[patch]]')
        print(f'id = "{p["id"]}"')
        print(f'va = 0x{nva:08x}')
        print(f'original = "{hexs(dorig)}"')
        print(f'new = "{hexs(newb)}"')
        print(f'effect = "{p["effect"]}"')
        if p.get('optional'):
            print('optional = true')
        if p.get('credit'):
            print(f'credit = "{p["credit"]}"')

    if a.engine:
        sites = {}
        for s in table['site']:
            orig = bytes.fromhex(s['original'])
            nva = find(src, spe, dst, dpe, s['va'], len(orig), lo, hi, 'site ' + s['id'])
            o = va2off(dpe, nva)
            sites[s['id']] = (nva, dst[o:o + len(orig)])
        u = lambda b, at: struct.unpack_from('<I', b, at)[0]
        A = sites['A']
        e = {
            'client_w': u(A[1], 2), 'client_h': u(A[1], 8), 'full_client': u(A[1], 14),
            'hint_under_map': u(A[1], 24), 'hint_h': u(A[1], 37),
            'site_a_resume': A[0] + 31 + A[1][30],
            'hint_height_fn': (A[0] + 36 + struct.unpack_from('<i', A[1], 32)[0]) & 0xffffffff,
            'place_tail_word': u(sites['B'][1], 4), 'blit_ptr': u(sites['C'][1], 2),
            'win_y': u(sites['E1'][1], 6), 'win_x': u(sites['E2'][1], 6), 'buf_w': u(sites['H1'][1], 1),
        }
        old_e = table['engine']
        # Variables no site names: moved by the confirmed delta.
        for k in ('buf_h', 'draw_x', 'draw_y', 'draw_w', 'draw_h', 'scaled'):
            if a.var_delta is None:
                sys.exit('--engine needs --var-delta')
            e[k] = old_e[k] + a.var_delta
        stretch = old_e['stretch_fn']
        e['stretch_fn'] = find(src, spe, dst, dpe, stretch, 16, lo, hi, 'stretch')
        for k, v in e.items():
            if is_abs(old_e[k], var_lo, var_hi) and a.var_delta is not None and v - old_e[k] != a.var_delta:
                sys.exit(f'engine {k}: moved by {v - old_e[k]:#x}, not {a.var_delta:#x}')
        print('\n# Picture scale (P4): engine map and sites, re-derived from the target file by the tool.')
        print('[engine]')
        for k in old_e:
            print(f'{k} = 0x{e[k]:08x}')
        for s in table['site']:
            nva, b = sites[s['id']]
            print(f'\n[[site]]\nid = "{s["id"]}"\nva = 0x{nva:08x}\noriginal = "{hexs(b)}"')


if __name__ == '__main__':
    main()

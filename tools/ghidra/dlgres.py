"""dlgres.py <pe> - list DIALOG resources (id, caption, control id + class + text) from a PE file."""
import struct, sys
d = open(sys.argv[1], 'rb').read()
pe = struct.unpack_from('<I', d, 0x3c)[0]
n = struct.unpack_from('<H', d, pe + 6)[0]; opt = struct.unpack_from('<H', d, pe + 20)[0]
secs = []
for i in range(n):
    o = pe + 24 + opt + 40 * i
    secs.append(struct.unpack_from('<IIII', d, o + 8))
def r(rva):
    for vs, va, rs, ra in secs:
        if va <= rva < va + max(vs, rs): return ra + rva - va
rsrc = struct.unpack_from('<I', d, pe + 24 + (96 if opt == 224 else 112) + 8 * 2)[0]
base = r(rsrc)
def entries(off):
    nn, ni = struct.unpack_from('<HH', d, base + off + 12)
    for k in range(nn + ni):
        name, ptr = struct.unpack_from('<II', d, base + off + 16 + 8 * k)
        yield name, ptr
def wstr(o):
    e = o
    while d[e:e+2] != b'\0\0': e += 2
    return d[o:e].decode('utf-16le'), e + 2
def sz_or_ord(o):
    w = struct.unpack_from('<H', d, o)[0]
    if w == 0xffff: return '#%d' % struct.unpack_from('<H', d, o + 2)[0], o + 4
    if w == 0: return '', o + 2
    return wstr(o)
for name, ptr in entries(0):
    if name != 5: continue
    for dn, dp in entries(ptr & 0x7fffffff):
        for ln, lp in entries(dp & 0x7fffffff):
            drva, dsz = struct.unpack_from('<II', d, base + lp)
            o = r(drva)
            style, ex, cnt, x, y, cx, cy = struct.unpack_from('<IIHhhhh', d, o)
            if style == 0xffff0001: print('DIALOGEX skipped', dn); continue
            p = o + 18
            menu, p = sz_or_ord(p); cls, p = sz_or_ord(p); cap, p = wstr(p)
            if style & 0x40: p += 2; face, p = wstr(p)
            print('DIALOG %s size %dx%d "%s"' % (dn, cx, cy, cap))
            for c in range(cnt):
                p = (p + 3) & ~3
                cs, cex, x, y, w, h, cid = struct.unpack_from('<IIhhhhH', d, p); p += 18
                ccls, p = sz_or_ord(p); txt, p = sz_or_ord(p)
                extra = struct.unpack_from('<H', d, p)[0]; p += 2 + extra
                print('   id %5d cls %-10s "%s"' % (cid, ccls, txt))

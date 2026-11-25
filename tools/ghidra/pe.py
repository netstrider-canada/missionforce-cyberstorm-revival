"""pe.py <file> <hexva> <len> [dwords|bytes|str] - read bytes at a virtual address in a PE file."""
import struct, sys
def sections(d):
    pe = struct.unpack_from('<I', d, 0x3c)[0]
    n = struct.unpack_from('<H', d, pe + 6)[0]; opt = struct.unpack_from('<H', d, pe + 20)[0]
    base = struct.unpack_from('<I', d, pe + 52)[0]
    out = []
    for i in range(n):
        o = pe + 24 + opt + 40 * i
        name = d[o:o+8].rstrip(b'\0').decode(); vs, va, rs, ra = struct.unpack_from('<IIII', d, o + 8)
        out.append((name, va, vs, ra, rs))
    return base, out
def read(d, va, ln):
    base, secs = sections(d)
    rva = va - base
    for name, sva, vs, ra, rs in secs:
        if sva <= rva < sva + max(vs, rs):
            off = rva - sva
            if off >= rs: return None
            return d[ra + off: ra + min(off + ln, rs)]
    return None
if __name__ == '__main__':
    d = open(sys.argv[1], 'rb').read()
    if sys.argv[2] == 'sec':
        b, s = sections(d); print(hex(b)); [print(x[0], hex(x[1]), hex(x[2]), hex(x[3]), hex(x[4])) for x in s]; sys.exit()
    va = int(sys.argv[2], 16); ln = int(sys.argv[3]); mode = sys.argv[4] if len(sys.argv) > 4 else 'bytes'
    b = read(d, va, ln)
    if b is None: print('not in file (bss)'); sys.exit()
    if mode == 'dwords': print(' '.join('%08x' % x for x in struct.unpack('<%dI' % (len(b)//4), b[:len(b)//4*4])))
    elif mode == 'str': print(b.split(b'\0')[0])
    else: print(b.hex(' '))

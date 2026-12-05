"""cybrid-save.py - copy a CyberStorm saved game (.CBS) with the chassis of named Hercs changed.

Usage:
  python3 -I tools/cybrid-save.py show SAVE
      print every Herc found in SAVE: its name, file offset and chassis number
  python3 -I tools/cybrid-save.py set SRC DST NAME=CHASSIS [NAME=CHASSIS ...]
      write DST, a copy of SRC with each named Herc's chassis set (1 to 8 the human Hercs, 9 to 17
      the Cybrids: 9 Verminius, 10 Specter, 11 Parasite, 12 Cerebrus, 13 Arachnus, 14 Genocite,
      15 Malignus, 16 Hades, 17 Nihilus)
  python3 -I tools/cybrid-save.py avail SRC DST TOKEN [TOKEN ...]
      write DST, a copy of SRC with availability bits and credits changed: +N sets item N, -N
      clears it (0 to 1023), credits=N sets the credits
  python3 -I tools/cybrid-save.py bits SAVE
      print the credits and every item set in SAVE's availability set
  python3 -I tools/cybrid-save.py graft SRC DST NAME=DONOR_SAVE:DONOR_NAME [...]
      write DST, a copy of SRC where the named Herc takes everything but its name from the Herc
      DONOR_NAME in DONOR_SAVE (its 23 part records and the rest of its 0x10b-byte record: shield
      settings and structure figures), e.g. a strong Herc from the game's own QSTART\\QS013.CBS
  python3 -I tools/cybrid-save.py health SRC DST NAME=N [...]
      write DST, a copy of SRC with the health byte of each of the named Herc's 23 part records set
      to N (1 to 100), e.g. a Cybrid that dies at the first hit
  python3 -I tools/cybrid-save.py parts EXE ENEMY_TABLE SLOT_TABLE ID
      print the items (slot's first item + part byte, every non-zero part) of the enemy design
      whose first dword is ID, read from EXE (addresses in hex: the enemy table from the edition's
      [cybrid] map in patches/, the slot table 0048d6f0 on 1.00, 00493d94 on 1.10 and GOG)

A test helper for tools/cybrid-test.sh (design leg 19). The layout is from leg 19, "The lane and
the saved-game edit" (docs/investigation/leg19-cybrid-crashes.md): a Herc in a saved game is its
name, NUL-padded to 17 bytes, then 23 part records of 8 bytes each (slot, value, health, a pad
byte, a 32-bit number); the record for slot 0 is the chassis and its value byte is the chassis
number. The game keeps no checksum, so the edited file loads. The availability set is 0x80 bytes at
file 0x7003 (item N is bit N & 7 of byte 0x7003 + N >> 3) and the credits a 32-bit number at file
0x7103 (leg 19d a.1); the edit leaves the before-update copy at 0x7083 alone, as leg 19d's did.

The helper refuses (exit 1) rather than guesses: a name must occur exactly once as a Herc, that
is followed at +17 by a slot 0 record whose chassis is 1 to 33 and then by a slot 1 record. It
never writes over SRC. Nothing it reads or writes is committed: the saves are made during a test
run from a new career.
"""

import struct
import sys

NAME_FIELD = 17   # the name and its NUL padding, before the first part record
RECORD = 8        # one part record
RECORDS = 23      # part records per Herc
AVAIL = 0x7003    # the availability set in the file
AVAIL_LEN = 0x80
CREDITS = 0x7103  # the credits in the file
DESIGN = 0x2F     # one design record in the exe
HERC = 0x10B      # one Herc's whole record in the save, name included (the names lie 0x10b apart)


def is_herc_at(d, rec):
    """True when `rec` starts a slot 0 record (chassis 1 to 33) followed by a slot 1 record."""
    return (
        rec + 2 * RECORD <= len(d)
        and d[rec] == 0
        and 1 <= d[rec + 1] <= 33
        and d[rec + 3] == 0
        and d[rec + RECORD] == 1
    )


def hercs(d):
    """Every (name, name offset, chassis record offset) in the save, in file order."""
    found = []
    for rec in range(NAME_FIELD, len(d) - 2 * RECORD):
        if not is_herc_at(d, rec):
            continue
        start = rec - NAME_FIELD
        name = bytes(d[start:rec]).split(b"\0", 1)[0]
        # A real name: printable, at least two characters, and NUL padding after it.
        if len(name) >= 2 and all(32 <= c < 127 for c in name) and all(c == 0 for c in d[start + len(name):rec]):
            found.append((name.decode("ascii"), start, rec))
    return found


def find(d, name):
    """The chassis record offset of the Herc called `name`; exits when it is not exactly one."""
    hits = [rec for (n, _, rec) in hercs(d) if n == name]
    if len(hits) != 1:
        sys.exit(f"cybrid-save: {len(hits)} Hercs named {name!r} in the save; expected exactly one")
    return hits[0]


def items_on(d):
    """Every item set in the save's availability set."""
    return [i for i in range(AVAIL_LEN * 8) if d[AVAIL + (i >> 3)] >> (i & 7) & 1]


def va_reader(exe):
    """A function giving the file bytes of exe from a virtual address onwards."""
    d = open(exe, "rb").read()
    pe = struct.unpack_from("<I", d, 0x3C)[0]
    n, opt = struct.unpack_from("<H", d, pe + 6)[0], struct.unpack_from("<H", d, pe + 20)[0]
    base = struct.unpack_from("<I", d, pe + 24 + 28)[0]
    secs = [struct.unpack_from("<8sIIII", d, pe + 24 + opt + 40 * i) for i in range(n)]

    def at(va):
        for _, vs, rva, rs, raw in secs:
            if base + rva <= va < base + rva + max(vs, rs):
                return d[raw + va - base - rva:]
        sys.exit(f"cybrid-save: {va:#x} is not in {exe}")
    return at


def design_items(exe, enemy, slots, ident):
    """The items of the enemy design whose first dword is ident."""
    at = va_reader(exe)
    t = at(enemy)
    for k in range(200):
        r = t[k * DESIGN:(k + 1) * DESIGN]
        rid = struct.unpack_from("<I", r)[0]
        if rid == 0:
            break
        if rid == ident:
            st = at(slots)
            firsts = [struct.unpack_from("<i", st, 20 * s + 8)[0] for s in range(23)]
            return [firsts[s] + r[0x18 + s] for s in range(23) if r[0x18 + s]]
    sys.exit(f"cybrid-save: no enemy design {ident:#x}")


def main(argv):
    if len(argv) >= 2 and argv[0] == "show":
        d = open(argv[1], "rb").read()
        for name, start, rec in hercs(d):
            print(f"{name}\tname {start:#x}\tchassis record {rec:#x}\tchassis {d[rec + 1]}")
        return 0
    if len(argv) >= 4 and argv[0] == "set":
        src, dst = argv[1], argv[2]
        if src == dst:
            sys.exit("cybrid-save: DST must not be SRC")
        d = bytearray(open(src, "rb").read())
        for pair in argv[3:]:
            name, _, value = pair.rpartition("=")
            chassis = int(value)
            if not name or not 1 <= chassis <= 33:
                sys.exit(f"cybrid-save: bad NAME=CHASSIS {pair!r}")
            rec = find(d, name)
            print(f"{name}: chassis {d[rec + 1]} -> {chassis} (file offset {rec + 1:#x})")
            d[rec + 1] = chassis
        open(dst, "wb").write(d)
        return 0
    if len(argv) >= 4 and argv[0] == "avail":
        src, dst = argv[1], argv[2]
        if src == dst:
            sys.exit("cybrid-save: DST must not be SRC")
        d = bytearray(open(src, "rb").read())
        if len(d) < CREDITS + 4:
            sys.exit("cybrid-save: not a career save (too short)")
        for tok in argv[3:]:
            if tok.startswith("credits="):
                d[CREDITS:CREDITS + 4] = int(tok[8:]).to_bytes(4, "little")
                continue
            if tok[:1] not in "+-" or not tok[1:].isdigit() or not 0 <= int(tok[1:]) < AVAIL_LEN * 8:
                sys.exit(f"cybrid-save: bad token {tok!r} (+N, -N or credits=N)")
            n = int(tok[1:])
            if tok[0] == "+":
                d[AVAIL + (n >> 3)] |= 1 << (n & 7)
            else:
                d[AVAIL + (n >> 3)] &= ~(1 << (n & 7)) & 0xFF
        open(dst, "wb").write(d)
        return 0
    if len(argv) >= 4 and argv[0] in ("graft", "health"):
        src, dst = argv[1], argv[2]
        if src == dst:
            sys.exit("cybrid-save: DST must not be SRC")
        d = bytearray(open(src, "rb").read())
        for pair in argv[3:]:
            name, _, value = pair.rpartition("=")
            if not name:
                sys.exit(f"cybrid-save: bad {pair!r}")
            rec = find(d, name)
            if argv[0] == "graft":
                dsave, _, dname = value.partition(":")
                donor = open(dsave, "rb").read()
                drec = find(donor, dname)
                d[rec:rec - NAME_FIELD + HERC] = donor[drec:drec - NAME_FIELD + HERC]
                print(f"{name}: took {dname}'s Herc record (chassis {donor[drec + 1]}, parts and the rest)")
            else:
                n = int(value)
                if not 1 <= n <= 100:
                    sys.exit(f"cybrid-save: health {n} is not 1 to 100")
                for k in range(RECORDS):
                    d[rec + RECORD * k + 2] = n
                print(f"{name}: every part's health {n}")
        open(dst, "wb").write(d)
        return 0
    if len(argv) == 2 and argv[0] == "bits":
        d = open(argv[1], "rb").read()
        print("credits", int.from_bytes(d[CREDITS:CREDITS + 4], "little"))
        print("items", " ".join(str(i) for i in items_on(d)))
        return 0
    if len(argv) == 5 and argv[0] == "parts":
        print(" ".join(str(i) for i in design_items(argv[1], int(argv[2], 16), int(argv[3], 16), int(argv[4], 16))))
        return 0
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

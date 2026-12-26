"""cybrid-save-test.py - the self-test of tools/cybrid-save.py, with no game file.

Usage:
  python3 -I tools/cybrid-save-test.py

Builds made-up saved games in memory, laid out as tools/cybrid-save.py's header describes (a Herc
is its name NUL-padded to 17 bytes, then 23 part records of 8 bytes: slot, value, health, pad, a
32-bit number; the availability set is 0x80 bytes at 0x7003, the credits a 32-bit number at
0x7103), writes them to a scratch folder that is removed afterwards, and runs the tool's own
commands on them:
  show    finds the one Herc, at the right offsets, with its chassis
  set     changes that one chassis byte and nothing else; show reads the new chassis back
  avail   sets and clears items and sets the credits, touching only those bytes; bits reads them back
  health  sets the health byte of all 23 part records and nothing else
  graft   copies a donor Herc's record but keeps the name
  refusals: DST equal to SRC, a name found twice or not at all, a bad token, a health out of range,
  a save too short for the availability set; each exits with a message and writes nothing
Never writes over its own inputs, which is checked too.

Prints one "ok" or "FAIL" line per check. Exit: 0 when every check passed, 1 otherwise.
Needs: python3 only (no game, no Wine).
"""

import contextlib
import importlib.util
import io
import os
import struct
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("cybrid_save", os.path.join(HERE, "cybrid-save.py"))
cs = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cs)

failed = 0


def check(what, cond, detail=""):
    """Print ok or FAIL for one check, and remember a failure."""
    global failed
    if cond:
        print(f"   ok   {what}")
    else:
        failed = 1
        print(f"   FAIL {what}{': ' + detail if detail else ''}")


def herc(name, chassis, health=100, seed=0):
    """One made-up Herc: the name field, then 23 part records (slot k, value, health, pad, number)."""
    b = bytearray(name.encode("ascii").ljust(cs.NAME_FIELD, b"\0"))
    for k in range(cs.RECORDS):
        value = chassis if k == 0 else (k + seed) % 200
        b += bytes([k, value, health, 0]) + struct.pack("<I", 0 if k == 0 else 1000 * k + seed)
    # The rest of the game's 0x10b-byte record (shield settings, structure figures): made up.
    b += bytes((seed + i) % 251 for i in range(cs.HERC - len(b)))
    assert len(b) == cs.HERC
    return b


def save(*hercs_at, items=(), credits=0):
    """A made-up career save: each (offset, herc bytes) placed, items and credits set."""
    d = bytearray(cs.CREDITS + 0x100)
    for off, h in hercs_at:
        d[off:off + len(h)] = h
    for n in items:
        d[cs.AVAIL + (n >> 3)] |= 1 << (n & 7)
    d[cs.CREDITS:cs.CREDITS + 4] = credits.to_bytes(4, "little")
    return d


def run(*argv):
    """Run the tool's main with argv; return (exit code, what it printed, the exit message)."""
    out = io.StringIO()
    code, msg = 0, ""
    with contextlib.redirect_stdout(out):
        try:
            code = cs.main(list(argv)) or 0
        except SystemExit as e:
            code, msg = (e.code, "") if isinstance(e.code, int) else (1, str(e.code))
    return code, out.getvalue(), msg


def diff(a, b):
    """The offsets where two byte strings differ (same length)."""
    return [i for i in range(len(a)) if a[i] != b[i]]


def main():
    with tempfile.TemporaryDirectory(prefix="cybrid-save-test.") as tmp:
        p = lambda n: os.path.join(tmp, n)  # noqa: E731
        H = 0x100                       # the Herc's name offset
        R = H + cs.NAME_FIELD           # its chassis record
        base = save((H, herc("Apollo", 3)), items=(7, 500), credits=2500)
        open(p("base.cbs"), "wb").write(base)

        print("== show")
        code, out, _ = run("show", p("base.cbs"))
        check("show finds exactly the one Herc, at its offsets, chassis 3",
              code == 0 and out == f"Apollo\tname {H:#x}\tchassis record {R:#x}\tchassis 3\n", repr(out))

        print("== set")
        code, out, _ = run("set", p("base.cbs"), p("set.cbs"), "Apollo=12")
        new = open(p("set.cbs"), "rb").read()
        check("set reports the change", code == 0 and out == f"Apollo: chassis 3 -> 12 (file offset {R + 1:#x})\n", repr(out))
        check("set changes only the chassis byte", diff(base, new) == [R + 1] and new[R + 1] == 12, str(diff(base, new)))
        code, out, _ = run("show", p("set.cbs"))
        check("show reads the new chassis back", code == 0 and out.endswith("\tchassis 12\n"), repr(out))
        check("set leaves SRC as it was", open(p("base.cbs"), "rb").read() == base)

        print("== avail and bits")
        code, out, _ = run("bits", p("base.cbs"))
        check("bits reads the made-up credits and items", out == "credits 2500\nitems 7 500\n", repr(out))
        code, _, _ = run("avail", p("base.cbs"), p("avail.cbs"), "+0", "+1023", "-7", "credits=123456")
        new = open(p("avail.cbs"), "rb").read()
        code2, out, _ = run("bits", p("avail.cbs"))
        check("avail then bits round-trips items and credits",
              code == 0 and code2 == 0 and out == "credits 123456\nitems 0 500 1023\n", repr(out))
        changed = diff(base, new)
        allowed = set(range(cs.AVAIL, cs.AVAIL + cs.AVAIL_LEN)) | set(range(cs.CREDITS, cs.CREDITS + 4))
        check("avail touches only the availability set and the credits",
              changed and set(changed) <= allowed and cs.AVAIL + 0x80 not in changed, str(changed))
        code, _, msg = run("avail", p("base.cbs"), p("bad.cbs"), "+1024")
        check("avail refuses item 1024 and writes nothing", code != 0 and "bad token" in msg and not os.path.exists(p("bad.cbs")), msg)
        code, _, msg = run("avail", p("base.cbs"), p("bad.cbs"), "7")
        check("avail refuses a token with no sign", code != 0 and "bad token" in msg and not os.path.exists(p("bad.cbs")), msg)
        open(p("short.cbs"), "wb").write(base[:cs.CREDITS])
        code, _, msg = run("avail", p("short.cbs"), p("bad.cbs"), "+1")
        check("avail refuses a save too short to hold the credits", code != 0 and "too short" in msg, msg)

        print("== health")
        code, out, _ = run("health", p("base.cbs"), p("health.cbs"), "Apollo=1")
        new = open(p("health.cbs"), "rb").read()
        want = [R + cs.RECORD * k + 2 for k in range(cs.RECORDS)]
        check("health sets all 23 health bytes and nothing else",
              code == 0 and diff(base, new) == want and all(new[i] == 1 for i in want), str(diff(base, new)[:5]))
        code, _, _ = run("show", p("health.cbs"))
        check("show still finds the Herc after health", code == 0)
        code, _, msg = run("health", p("base.cbs"), p("bad.cbs"), "Apollo=0")
        check("health refuses 0", code != 0 and "not 1 to 100" in msg and not os.path.exists(p("bad.cbs")), msg)

        print("== graft")
        donor = save((0x400, herc("Zeus", 9, health=60, seed=7)))
        open(p("donor.cbs"), "wb").write(donor)
        code, out, _ = run("graft", p("base.cbs"), p("graft.cbs"), f"Apollo={p('donor.cbs')}:Zeus")
        new = open(p("graft.cbs"), "rb").read()
        dr = 0x400 + cs.NAME_FIELD
        check("graft copies the donor's record and keeps the name",
              code == 0 and new[R:H + cs.HERC] == donor[dr:0x400 + cs.HERC] and new[H:R] == base[H:R]
              and diff(base, new) and max(diff(base, new)) < H + cs.HERC, repr(out))

        print("== refusals")
        code, _, msg = run("set", p("base.cbs"), p("base.cbs"), "Apollo=12")
        check("set refuses DST equal to SRC", code != 0 and "must not be SRC" in msg, msg)
        code, _, msg = run("set", p("base.cbs"), p("bad.cbs"), "Hermes=12")
        check("set refuses a name not in the save", code != 0 and "0 Hercs named 'Hermes'" in msg, msg)
        twice = save((H, herc("Apollo", 3)), (0x400, herc("Apollo", 4)))
        open(p("twice.cbs"), "wb").write(twice)
        code, _, msg = run("set", p("twice.cbs"), p("bad.cbs"), "Apollo=12")
        check("set refuses a name found twice", code != 0 and "2 Hercs named 'Apollo'" in msg, msg)
        code, _, msg = run("set", p("base.cbs"), p("bad.cbs"), "Apollo=34")
        check("set refuses chassis 34", code != 0 and "bad NAME=CHASSIS" in msg, msg)
        check("no refusal wrote a file", not os.path.exists(p("bad.cbs")))
        check("every input is as it was", open(p("base.cbs"), "rb").read() == base
              and open(p("donor.cbs"), "rb").read() == donor)

    print("cybrid-save-test: pass" if not failed else "cybrid-save-test: FAILED")
    return failed


if __name__ == "__main__":
    sys.exit(main())

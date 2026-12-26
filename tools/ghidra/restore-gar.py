#!/usr/bin/env python3
"""restore-gar.py - restore a Ghidra project archive (.gar) into a project folder, without the GUI.

A .gar is a zip of a project's .gpr marker and its .rep data, sometimes written on Windows with
backslash paths. Ghidra restores one only from its GUI (File > Restore Project); this does the same
for headless use: it writes <out>/<Name>.gpr and <out>/<Name>.rep/..., turning backslashes into
folders, skipping Ghidra's temporary save files (tmp*) and refusing any path that climbs out.

Usage: python3 -I restore-gar.py <archive.gar> <out folder>
Then:  analyzeHeadless <out folder> <Name> -process -noanalysis -readOnly -scriptPath . -postScript CountFns.java
Proven 2026-12-16: a Ghidra 12.1.4 archive written on Windows, opened by Ghidra 12.2.

Returns exit 0 on success; exits with a message on a malformed archive or an unsafe path.
"""
import os
import sys
import zipfile


def restore(gar: str, out: str) -> str:
    """Restore archive *gar* into folder *out*. Returns the project name."""
    z = zipfile.ZipFile(gar)
    names = [i.filename.replace('\\', '/') for i in z.infolist()]
    gprs = [n for n in names if n.endswith('.gpr') and '/' not in n]
    if len(gprs) != 1:
        sys.exit('expected exactly one top-level .gpr in the archive')
    project = gprs[0][:-4]
    rep = os.path.join(out, project + '.rep')
    for info in z.infolist():
        name = info.filename.replace('\\', '/')
        if info.is_dir() or name == 'JAR_FORMAT' or os.path.basename(name).startswith('tmp'):
            continue
        if name.startswith('/') or '..' in name.split('/'):
            sys.exit('unsafe path in archive: ' + name)
        dst = os.path.join(out, name) if name == gprs[0] else os.path.join(rep, name)
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        with z.open(info) as src, open(dst, 'wb') as dest:
            dest.write(src.read())
    return project


if __name__ == '__main__':
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    print('restored project', restore(sys.argv[1], sys.argv[2]))

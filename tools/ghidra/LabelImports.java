// LabelImports.java - Ghidra headless post-script: give the import address table slots their
// real names (Ghidra's PE loader could not read this Watcom binary's import directory), then
// dump, for a list of Windows calls of interest, every function that calls through those slots,
// with its decompiled C. Also decompiles a fixed list of functions found by the string pass.
//
// Script args: <iat list file: "hexaddr name dll" per line> <out file> [extra function addresses...]
//@category CyberStorm

import java.io.*;
import java.util.*;
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;

public class LabelImports extends GhidraScript {

    static final String[] IMPORT_KEYS = {
        "GetSystemMetrics", "CreateDIBSection", "StretchBlt", "BitBlt", "CreatePalette", "RealizePalette",
        "AnimatePalette", "SetDIBColorTable", "GetDeviceCaps", "LoadLibraryA", "GetProcAddress",
        "CreateWindowExA", "MoveWindow", "SetWindowPos", "AdjustWindowRectEx", "GetClientRect",
        "GetWindowRect", "GetPrivateProfileStringA", "WritePrivateProfileStringA", "GetVersion",
        "GetSystemPaletteEntries", "SelectPalette", "SystemParametersInfoA", "GetDesktopWindow",
        "RegOpenKeyExA", "RegSetValueExA", "ShowWindow", "SetMenu"
    };

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        String iatFile = args[0], out = args[1];
        Map<String, Address> slots = new LinkedHashMap<>();
        try (BufferedReader br = new BufferedReader(new FileReader(iatFile))) {
            String line;
            while ((line = br.readLine()) != null) {
                String[] p = line.trim().split("\\s+");
                if (p.length < 2) continue;
                Address a = toAddr(Long.parseLong(p[0], 16));
                String name = p[1];
                if (getSymbolAt(a) == null || getSymbolAt(a).getSource() == SourceType.DEFAULT || !getSymbolAt(a).getName().equals("imp_" + name))
                    createLabel(a, "imp_" + name, true, SourceType.USER_DEFINED);
                slots.put(name, a);
            }
        }
        println("labelled " + slots.size() + " import slots");

        PrintWriter w = new PrintWriter(new FileWriter(out));
        w.println("# " + currentProgram.getName() + " import callers");
        DecompInterface dec = new DecompInterface();
        dec.setOptions(new DecompileOptions());
        dec.openProgram(currentProgram);

        Map<Function, Set<String>> why = new LinkedHashMap<>();
        for (String k : IMPORT_KEYS) {
            Address a = slots.get(k);
            if (a == null) { w.println(k + ": not imported"); continue; }
            Set<Function> callers = new LinkedHashSet<>();
            for (Reference r : getReferencesTo(a)) {
                Function f = getFunctionContaining(r.getFromAddress());
                if (f == null) continue;
                if (f.isThunk() || f.getBody().getNumAddresses() < 12) {   // Watcom jump stubs: go one level up
                    for (Function c : f.getCallingFunctions(monitor)) callers.add(c);
                    for (Reference r2 : getReferencesTo(f.getEntryPoint())) { Function c = getFunctionContaining(r2.getFromAddress()); if (c != null) callers.add(c); }
                }
                callers.add(f);
            }
            StringBuilder sb = new StringBuilder();
            for (Function c : callers) { sb.append(c.getName()).append('@').append(c.getEntryPoint()).append(' '); why.computeIfAbsent(c, x -> new LinkedHashSet<>()).add(k); }
            w.println(k + " @" + a + "  <- " + sb);
        }
        for (int i = 2; i < args.length; i++) {
            Function f = getFunctionAt(toAddr(Long.parseLong(args[i], 16)));
            if (f != null) why.computeIfAbsent(f, x -> new LinkedHashSet<>()).add("requested");
        }
        w.println("\n## decompiled functions (" + why.size() + ")");
        for (Map.Entry<Function, Set<String>> e : why.entrySet()) {
            Function f = e.getKey();
            w.println("\n=== " + f.getName() + " @ " + f.getEntryPoint() + "  size " + f.getBody().getNumAddresses() + "  because " + e.getValue());
            DecompileResults res = dec.decompileFunction(f, 90, monitor);
            if (res != null && res.decompileCompleted()) w.println(res.getDecompiledFunction().getC());
            else w.println("// decompile failed: " + (res == null ? "null" : res.getErrorMessage()));
        }
        dec.dispose();
        w.close();
        println("wrote " + out);
    }
}

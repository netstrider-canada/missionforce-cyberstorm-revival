// DumpInterest.java - Ghidra headless post-script for the CyberStorm engine investigation.
//
// For each string of interest in the program (WinG names, surface/mode errors, settings file
// names) and each import of interest (GetSystemMetrics, CreateDIBSection, StretchBlt, WinG
// loader calls), find the functions that reference it and print their decompiled C, once per
// function, so a reader can follow how the game sizes its surfaces and chooses its mode.
// Output goes to the file named by the first script argument.
//
// Run: analyzeHeadless <project dir> <project> -process CSTORM.exe -noanalysis
//        -scriptPath <this folder> -postScript DumpInterest.java <out file>
//@category CyberStorm

import java.io.FileWriter;
import java.io.PrintWriter;
import java.util.*;
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.data.*;

public class DumpInterest extends GhidraScript {

    /** Substrings that mark a defined string as interesting. */
    static final String[] STRING_KEYS = {
        "WING32", "WinG", "GFXCDSSurface", "Unknown mode", "CSTORM.SET", "CStorm.ini", "SIERRA.INI",
        "prefs.c", "g_cds.c", "blitWIN.c", "vs.c", "tdisplay.c", "palette", "Palette", "fills", "estate",
        "640", "800", "1024", "mov window", "avivideo", "winmain.c"
    };
    /** Imported or thunked function names whose callers we want. */
    static final String[] IMPORT_KEYS = {
        "GetSystemMetrics", "CreateDIBSection", "StretchBlt", "BitBlt", "CreatePalette", "RealizePalette",
        "AnimatePalette", "SetDIBColorTable", "GetDeviceCaps", "LoadLibraryA", "GetProcAddress",
        "CreateWindowExA", "MoveWindow", "SetWindowPos", "AdjustWindowRectEx", "GetClientRect",
        "GetPrivateProfileStringA", "ChangeDisplaySettingsA", "EnumDisplaySettingsA", "GetVersion",
        "GetSystemPaletteEntries", "SelectPalette"
    };

    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        String out = args.length > 0 ? args[0] : "/tmp/dump-interest.txt";
        PrintWriter w = new PrintWriter(new FileWriter(out));
        w.println("# " + currentProgram.getName() + "  functions: " + currentProgram.getFunctionManager().getFunctionCount());

        DecompInterface dec = new DecompInterface();
        dec.setOptions(new DecompileOptions());
        dec.openProgram(currentProgram);

        // 1. Strings of interest -> referencing functions.
        Map<Function, Set<String>> why = new LinkedHashMap<>();
        Listing listing = currentProgram.getListing();
        DataIterator di = listing.getDefinedData(true);
        w.println("\n## strings of interest and who references them");
        while (di.hasNext()) {
            Data d = di.next();
            if (!(d.getDataType() instanceof StringDataType) && !(d.getDataType() instanceof TerminatedStringDataType)) continue;
            Object v = d.getValue();
            if (v == null) continue;
            String s = v.toString();
            boolean hit = false;
            for (String k : STRING_KEYS) if (s.contains(k)) { hit = true; break; }
            if (!hit) continue;
            StringBuilder refs = new StringBuilder();
            for (Reference r : getReferencesTo(d.getAddress())) {
                Function f = getFunctionContaining(r.getFromAddress());
                if (f == null) continue;
                refs.append(f.getName()).append('@').append(f.getEntryPoint()).append(' ');
                why.computeIfAbsent(f, x -> new LinkedHashSet<>()).add("str:" + s);
            }
            w.println(d.getAddress() + "  \"" + s.replace("\n", "\\n") + "\"  <- " + refs);
        }

        // 2. Imports of interest -> callers (through thunks too).
        w.println("\n## imports of interest and their callers");
        SymbolTable st = currentProgram.getSymbolTable();
        for (String k : IMPORT_KEYS) {
            for (Symbol sym : st.getSymbols(k)) {
                Set<Function> callers = new LinkedHashSet<>();
                collectCallers(sym.getAddress(), callers, 0);
                Function thunkOwner = getFunctionAt(sym.getAddress());
                if (thunkOwner != null) for (Function c : thunkOwner.getCallingFunctions(monitor)) callers.add(c);
                StringBuilder sb = new StringBuilder();
                for (Function c : callers) { sb.append(c.getName()).append('@').append(c.getEntryPoint()).append(' '); why.computeIfAbsent(c, x -> new LinkedHashSet<>()).add("imp:" + k); }
                w.println(k + " (" + sym.getAddress() + ", " + sym.getSymbolType() + ")  <- " + sb);
            }
        }

        // 3. Decompile each interesting function once.
        w.println("\n## decompiled functions (" + why.size() + ")");
        for (Map.Entry<Function, Set<String>> e : why.entrySet()) {
            Function f = e.getKey();
            w.println("\n=== " + f.getName() + " @ " + f.getEntryPoint() + "  because " + e.getValue());
            DecompileResults res = dec.decompileFunction(f, 60, monitor);
            if (res != null && res.decompileCompleted()) w.println(res.getDecompiledFunction().getC());
            else w.println("// decompile failed: " + (res == null ? "null" : res.getErrorMessage()));
        }
        dec.dispose();
        w.close();
        println("wrote " + out);
    }

    /** Add every function that references addr (data or call refs), following thunks one level. */
    private void collectCallers(Address addr, Set<Function> into, int depth) {
        for (Reference r : getReferencesTo(addr)) {
            Function f = getFunctionContaining(r.getFromAddress());
            if (f == null) continue;
            if (f.isThunk() && depth < 2) { collectCallers(f.getEntryPoint(), into, depth + 1); continue; }
            into.add(f);
        }
    }
}

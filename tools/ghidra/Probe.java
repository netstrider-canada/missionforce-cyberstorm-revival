// Probe.java - Ghidra headless post-script for the CyberStorm engine investigation (docs/investigation/leg2-engine.md).
// Modes (first arg), output file is the second arg:
//   dec <out> <depth> <hexaddr>...   decompile each function and its callees to <depth> levels
//   xref <out> <hexaddr>...          every reference to each address: function, from, type, instruction
//   imp <out> <name>...              callers of imp_<name> slots, with the calling instruction
//   const <out> <hexvalue>...        every instruction with that scalar operand, with function
//   dis <out> <hexstart> <hexend>    every instruction from start to end inclusive (one range per run)
//@category CyberStorm
import java.io.*;
import java.util.*;
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import ghidra.program.model.scalar.Scalar;

public class Probe extends GhidraScript {
    PrintWriter w; DecompInterface dec;
    @Override public void run() throws Exception {
        String[] a = getScriptArgs();
        String mode = a[0]; w = new PrintWriter(new FileWriter(a[1]));
        dec = new DecompInterface(); dec.setOptions(new DecompileOptions()); dec.openProgram(currentProgram);
        if (mode.equals("dec")) {
            int depth = Integer.parseInt(a[2]);
            Set<Function> done = new LinkedHashSet<>();
            for (int i = 3; i < a.length; i++) {
                Address ad = toAddr(Long.parseLong(a[i], 16));
                Function f = getFunctionContaining(ad);
                if (f == null) { if (getInstructionAt(ad) == null) disassemble(ad); f = createFunction(ad, null); w.println("// created function at " + ad); }
                if (f == null) { w.println("// no function at " + a[i]); continue; }
                walk(f, depth, done, "root");
            }
        } else if (mode.equals("xref")) {
            for (int i = 2; i < a.length; i++) {
                Address t = toAddr(Long.parseLong(a[i], 16));
                w.println("## refs to " + t);
                for (Reference r : getReferencesTo(t)) line(r.getFromAddress(), r.getReferenceType().toString());
                // also refs into the next 3 bytes (dword accessed at offset)
            }
        } else if (mode.equals("imp")) {
            for (int i = 2; i < a.length; i++) {
                List<Symbol> syms = getSymbols("imp_" + a[i], null);
                w.println("## imp_" + a[i] + " " + syms.size());
                for (Symbol s : syms) for (Reference r : getReferencesTo(s.getAddress())) line(r.getFromAddress(), r.getReferenceType().toString());
            }
        } else if (mode.equals("dis")) {
            Address s0 = toAddr(Long.parseLong(a[2], 16)), e0 = toAddr(Long.parseLong(a[3], 16));
            InstructionIterator it = currentProgram.getListing().getInstructions(s0, true);
            while (it.hasNext()) { Instruction ins = it.next(); if (ins.getAddress().compareTo(e0) > 0) break; line(ins.getAddress(), ""); }
        } else if (mode.equals("const")) {
            Set<Long> vals = new HashSet<>();
            for (int i = 2; i < a.length; i++) vals.add(Long.parseLong(a[i], 16));
            InstructionIterator it = currentProgram.getListing().getInstructions(true);
            while (it.hasNext()) {
                Instruction ins = it.next();
                for (int op = 0; op < ins.getNumOperands(); op++)
                    for (Object o : ins.getOpObjects(op))
                        if (o instanceof Scalar && vals.contains(((Scalar) o).getUnsignedValue())) line(ins.getAddress(), "const");
            }
        }
        dec.dispose(); w.close();
    }
    void line(Address from, String type) {
        Function f = getFunctionContaining(from);
        Instruction ins = getInstructionAt(from);
        w.println(from + "  " + (f == null ? "-" : f.getName() + "@" + f.getEntryPoint()) + "  " + type + "  " + (ins == null ? "?" : ins.toString()));
    }
    void walk(Function f, int depth, Set<Function> done, String why) throws Exception {
        if (done.contains(f)) return; done.add(f);
        if (f.isThunk() || f.isExternal()) return;
        w.println("\n=== " + f.getName() + " @ " + f.getEntryPoint() + " size " + f.getBody().getNumAddresses() + " (from " + why + ")");
        DecompileResults res = dec.decompileFunction(f, 90, monitor);
        if (res != null && res.decompileCompleted()) w.println(res.getDecompiledFunction().getC());
        else w.println("// decompile failed");
        if (depth <= 0) return;
        for (Function c : f.getCalledFunctions(monitor)) walk(c, depth - 1, done, f.getEntryPoint().toString());
    }
}

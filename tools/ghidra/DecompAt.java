// DecompAt.java - decompile the function containing each given address and print the
// disassembly of a window of bytes around that address, for the CyberStorm investigation.
// Args: <out file> <hex address>...
//@category CyberStorm
import java.io.*;
import ghidra.app.decompiler.*;
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.Address;
import ghidra.program.model.listing.*;

public class DecompAt extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        PrintWriter w = new PrintWriter(new FileWriter(args[0]));
        DecompInterface dec = new DecompInterface();
        dec.setOptions(new DecompileOptions());
        dec.openProgram(currentProgram);
        for (int i = 1; i < args.length; i++) {
            Address a = toAddr(Long.parseLong(args[i], 16));
            Function f = getFunctionContaining(a);
            w.println("=== " + args[i] + " in " + (f == null ? "no function" : f.getName() + " @ " + f.getEntryPoint()));
            Listing l = currentProgram.getListing();
            Instruction ins = l.getInstructionContaining(a);
            // walk back 12 instructions, then print 30
            Instruction p = ins;
            for (int k = 0; k < 12 && p != null && p.getPrevious() != null; k++) p = p.getPrevious();
            for (int k = 0; k < 30 && p != null; k++) {
                StringBuilder b = new StringBuilder();
                for (byte x : p.getBytes()) b.append(String.format("%02x ", x & 0xff));
                w.println(p.getAddress() + "  " + String.format("%-30s", b) + p.toString());
                p = p.getNext();
            }
            if (f != null) {
                DecompileResults r = dec.decompileFunction(f, 90, monitor);
                w.println(r != null && r.decompileCompleted() ? r.getDecompiledFunction().getC() : "// decompile failed");
            }
        }
        dec.dispose(); w.close(); println("wrote " + args[0]);
    }
}

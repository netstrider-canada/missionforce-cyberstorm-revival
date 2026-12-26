// CountFns.java - print the open program's name, function count and how many carry a user-given name.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.Function;
import ghidra.program.model.symbol.SourceType;
public class CountFns extends GhidraScript {
    @Override
    public void run() throws Exception {
        int all = 0, named = 0;
        for (Function f : currentProgram.getFunctionManager().getFunctions(true)) {
            all++;
            if (f.getSymbol().getSource() == SourceType.USER_DEFINED) named++;
        }
        println("PROGRAM " + currentProgram.getName() + " functions=" + all + " user_named=" + named
            + " datatypes=" + currentProgram.getDataTypeManager().getDataTypeCount(true));
    }
}

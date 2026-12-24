package in.papertrader.nse;

/** The plan, written in Rust (src/). */
final class Core {
    static { System.loadLibrary("papercore"); }
    static native String scan(String index, String prices, String expiries);
    static native String quotes(String index, String chain, double open);
    private Core() {}
}

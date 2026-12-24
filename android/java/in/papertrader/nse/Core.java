package in.papertrader.nse;

/** The plan, written in Rust (src/). */
final class Core {
    static { System.loadLibrary("papercore"); }
    static native String scan(String indices, String contracts);
    static native String quotes(String chain, double open);
    private Core() {}
}

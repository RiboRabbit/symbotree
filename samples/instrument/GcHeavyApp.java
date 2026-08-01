// INSTRUMENT-603: Spring Boot-style Java fixture with high-frequency GC pressure.
// High-risk sites (allocateBuffer / executeSql / encryptBuffer) receive USDT
// NOP anchors via Local AST Surgery prior to javac. Ordinary helpers must NOT.

import java.util.ArrayList;
import java.util.List;

class GcHeavyApp {
    // Retain young-gen churn to force frequent GC pauses while probes stay attached.
    static final List<byte[]> RETAIN = new ArrayList<>();

    static byte[] allocateBuffer(int n) {
        byte[] buf = new byte[n];
        for (int i = 0; i < n; i++) {
            buf[i] = (byte) (i & 0xff);
        }
        return buf;
    }

    static int executeSql(String query) {
        return query == null ? 0 : query.length();
    }

    static int encryptBuffer(byte[] buf) {
        int acc = 0;
        for (int i = 0; i < buf.length; i++) {
            acc = (acc * 131 + (buf[i] & 0xff)) & 0xff;
            buf[i] = (byte) acc;
        }
        return acc;
    }

    static int utilHelper(int x) {
        return x + 1;
    }

    static int utilOther(int x) {
        return x * 2;
    }

    /** Simulate GC-heavy request handling (Spring Boot-style hot path). */
    static int handleRequest(int burst) {
        int acc = 0;
        for (int i = 0; i < burst; i++) {
            byte[] buf = allocateBuffer(4096);
            acc += executeSql("SELECT id FROM users WHERE id = " + i);
            acc += encryptBuffer(buf);
            if ((i & 3) == 0) {
                RETAIN.add(buf);
            }
            // Drop most allocations so the GC reclaims young-gen pages.
            if (RETAIN.size() > 64) {
                RETAIN.subList(0, 32).clear();
            }
            acc += utilHelper(i) + utilOther(i);
        }
        System.gc();
        return acc;
    }

    public static void main(String[] args) {
        int bursts = args.length > 0 ? Integer.parseInt(args[0]) : 32;
        int result = handleRequest(bursts);
        System.out.println("gc_heavy_result=" + result + " retained=" + RETAIN.size());
    }
}

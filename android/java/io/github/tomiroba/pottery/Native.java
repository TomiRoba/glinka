package io.github.tomiroba.pottery;

/** Bindings of the Rust core. Everything except {@link #sound} belongs to the GL thread. */
final class Native {
    static final int MORE = 1, LIGHT = 2, STRONG = 4;

    static {
        System.loadLibrary("glinka");
    }

    static native void create(String locale, String save, long seed);
    /** Returns an error message or null. */
    static native String attach();
    static native void resize(int w, int h, float density, float left, float top, float right, float bottom);
    static native int frame(float dt);
    /** How much of the resolution the device can afford. */
    static native float scale();
    static native void touch(int action, int id, float x, float y);
    static native boolean back();
    static native void suspend();
    static native String save();
    /** An address to open, or null. */
    static native String open();
    /** Shows the button that looks for updates. */
    static native void updatable();
    /** Whether that button was pressed. */
    static native boolean check();
    static native void update(int state, float progress);
    /** Fills interleaved stereo samples; called on the sound thread. */
    static native void sound(int rate, short[] out);

    private Native() {
    }
}

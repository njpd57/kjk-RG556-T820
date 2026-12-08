package com.kjk.android;

/** The native methods, implemented in crates/android. */
final class Native {
    static {
        System.loadLibrary("kjk_android");
    }

    private Native() {}

    /**
     * What the run before this one asked this one to be told, and the size of
     * the game's surface ({@code 0, 0, 1} for the screen's own size).
     */
    static native void start(boolean backToMenu, String notice, int width, int height,
            float scale);

    static native void deviceAdded(int device, String descriptor, String name, int vendor,
            int product, boolean triggerAxes);

    static native void deviceRemoved(int device);

    static native void key(int device, int code, boolean down);

    static native void motion(int device, float leftX, float leftY, float rightX, float rightY,
            float leftTrigger, float rightTrigger, float hatX, float hatY);

    static native void copyProgress(String game, long done, long total, String file);

    /** {@code error} is empty when the copy worked. */
    static native void copyDone(String game, String path, String error);
}

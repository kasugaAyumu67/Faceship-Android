package com.smg2.android;

import android.os.Bundle;
import android.view.Gravity;
import android.widget.FrameLayout;

import org.libsdl.app.SDLActivity;

/**
 * The game's activity. SDLActivity (SDL 3.4.4's Java glue, copied into org/libsdl/app by CI) creates
 * the window, loads libSDL3.so and then runs SDL_main from libmain.so, which is the Rust game. The
 * touch overlay is on top of it and sends its state to the game through nativeSetTouch.
 */
public class GameActivity extends SDLActivity {

    static {
        // libmain.so is loaded here too, so the JNI functions in it can be found by the VM.
        System.loadLibrary("main");
    }

    /** The touch state (see sb4_input::touch). Buttons are sb4_input::button bits; the pointer is in 0..1 of the view. */
    static native void nativeSetTouch(int buttons, boolean shake, float stickX, float stickY,
                                      boolean hasPointer, float pointerX, float pointerY);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        TouchOverlay overlay = new TouchOverlay(this);
        addContentView(overlay, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        addContentView(overlay.createPanel(), new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL));
    }
}

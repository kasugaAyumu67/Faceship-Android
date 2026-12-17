package com.smg2.android;

import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.view.Gravity;
import android.view.View;
import android.view.WindowManager;
import android.widget.FrameLayout;

import org.libsdl.app.SDLActivity;

/**
 * The game's activity. SDLActivity (SDL 3.4.4's Java glue, copied into org/libsdl/app by CI) creates
 * the window, loads libSDL3.so and then runs SDL_main from libmain.so, which is the Rust game. The
 * touch overlay is on top of it and sends its state to the game through nativeSetTouch.
 */
public class GameActivity extends SDLActivity {

    /** The touch state (see sb4_input::touch). Buttons are sb4_input::button bits; the pointer is in 0..1 of the view. */
    static native void nativeSetTouch(int buttons, boolean shake, float stickX, float stickY,
                                      boolean hasPointer, float pointerX, float pointerY);

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        RunLog.start(this);
        // libmain.so (the game) is loaded here too, so the JNI functions in it can be found by the VM. Done
        // after the log starts, so a failure to load it is in the log.
        System.out.println("loading libmain.so");
        System.loadLibrary("main");
        System.out.println("libmain.so loaded");
        // The runtime reads settings.toml from APPDATA/sb4-recomp (crates/settings): point it at this app's folder.
        try {
            Os.setenv("APPDATA", getFilesDir().getAbsolutePath(), true);
        } catch (ErrnoException e) {
            throw new RuntimeException("Could not set APPDATA", e);
        }
        super.onCreate(savedInstanceState);
        immersive();

        TouchOverlay overlay = new TouchOverlay(this);
        addContentView(overlay, new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT));
        addContentView(overlay.createPanel(), new FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL));
    }

    /**
     * Full screen, under the system bars and the notch: the picture fills the screen, and the game's own
     * aspect setting decides how wide it is (ultrawide without stretching, see the manifest).
     */
    private void immersive() {
        getWindow().getDecorView().setSystemUiVisibility(
                View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                        | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                        | View.SYSTEM_UI_FLAG_FULLSCREEN
                        | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY);
        WindowManager.LayoutParams params = getWindow().getAttributes();
        params.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES;
        getWindow().setAttributes(params);
    }

    @Override
    public void onWindowFocusChanged(boolean hasFocus) {
        super.onWindowFocusChanged(hasFocus);
        if (hasFocus) {
            immersive();
        }
    }

    @Override
    protected void onDestroy() {
        if (isFinishing()) {
            RunLog.end();
        }
        super.onDestroy();
    }

    /** Back to the data picker (the touch overlay's "Game data" button). */
    void chooseGameData() {
        startActivity(new android.content.Intent(this, SetupActivity.class)
                .putExtra(SetupActivity.EXTRA_CHANGE, true));
        finish();
    }
}

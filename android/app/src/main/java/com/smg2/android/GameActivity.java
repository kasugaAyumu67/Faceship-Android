package com.smg2.android;

import org.libsdl.app.SDLActivity;

/**
 * The game's activity. SDLActivity (SDL 3.4.4's Java glue, copied into org/libsdl/app by CI) creates
 * the window, loads libSDL3.so and then runs SDL_main from libmain.so, which is the Rust game.
 */
public class GameActivity extends SDLActivity {
}

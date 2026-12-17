package com.smg2.android;

import android.app.Activity;
import android.content.Intent;
import android.database.Cursor;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.OpenableColumns;
import android.view.Gravity;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;

/**
 * The first screen: it asks for the player's game (a .zip of the DATA folder), checks it and
 * unpacks it, then starts the game. When the game is already there, it goes straight to the game.
 */
public class SetupActivity extends Activity {

    private static final int PICK_ZIP = 1;
    /** Set by the touch overlay's "Game data" button: show the picker even when the game is there. */
    static final String EXTRA_CHANGE = "change";

    private final Handler ui = new Handler(Looper.getMainLooper());
    private TextView status;
    private Button choose;

    /** Where DataImporter unpacks the game: {@code <this>/DATA} holds sys/ and files/. */
    static File gameFolder(android.content.Context context) {
        return new File(context.getFilesDir(), "game");
    }

    /** The settings file the runtime reads (APPDATA/sb4-recomp/settings.toml, see GameActivity). */
    static File settingsFile(android.content.Context context) {
        return new File(context.getFilesDir(), "sb4-recomp/settings.toml");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        int pad = Math.round(24 * getResources().getDisplayMetrics().density);
        box.setPadding(pad, pad, pad, pad);
        box.setBackgroundColor(Color.BLACK);

        status = new TextView(this);
        status.setTextColor(Color.WHITE);
        status.setTextSize(16);
        status.setGravity(Gravity.CENTER);
        box.addView(status);

        choose = new Button(this);
        choose.setText("Choose the game (.zip)");
        choose.setOnClickListener(v -> pick());
        box.addView(choose);
        setContentView(box);

        if (getIntent().getBooleanExtra(EXTRA_CHANGE, false)) {
            showPicker("Choose the game data to use.");
            return;
        }
        status.setText("Checking the game…");
        choose.setVisibility(android.view.View.GONE);
        new Thread(() -> {
            File folder = new File(gameFolder(this), DataImporter.DATA_FOLDER);
            boolean ready = folder.isDirectory() && DataImporter.problem(folder) == null;
            if (ready) {
                try {
                    DataImporter.writeExtractedDir(settingsFile(this), folder);
                } catch (IOException e) {
                    ready = false;
                }
            }
            boolean ok = ready;
            ui.post(() -> {
                if (ok) {
                    startGame();
                } else {
                    showPicker("Choose your copy of Super Mario Galaxy 2 (a .zip of the DATA folder: sys/ and files/).");
                }
            });
        }).start();
    }

    private void showPicker(String message) {
        status.setText(message);
        choose.setVisibility(android.view.View.VISIBLE);
        choose.setEnabled(true);
    }

    private void pick() {
        Intent intent = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        intent.addCategory(Intent.CATEGORY_OPENABLE);
        intent.setType("*/*");
        intent.putExtra(Intent.EXTRA_MIME_TYPES, new String[] {"application/zip", "application/x-zip-compressed"});
        startActivityForResult(intent, PICK_ZIP);
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != PICK_ZIP || resultCode != RESULT_OK || data == null || data.getData() == null) {
            return;
        }
        importFrom(data.getData());
    }

    private void importFrom(Uri uri) {
        choose.setEnabled(false);
        status.setText("Importing…");
        new Thread(() -> {
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                if (in == null) {
                    throw new IOException("Could not open the file.");
                }
                File root = DataImporter.importZip(in, sizeOf(uri), gameFolder(this),
                        (fraction, message) -> ui.post(() -> status.setText(message)));
                DataImporter.writeExtractedDir(settingsFile(this), root);
                ui.post(this::startGame);
            } catch (IOException e) {
                ui.post(() -> showPicker(e.getMessage() == null ? "The import failed." : e.getMessage()));
            }
        }).start();
    }

    // The zip's size, for the progress bar (0 when the provider does not say).
    private long sizeOf(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[] {OpenableColumns.SIZE}, null, null, null)) {
            if (c != null && c.moveToFirst() && !c.isNull(0)) {
                return c.getLong(0);
            }
        } catch (RuntimeException e) {
            // Some providers cannot say; the progress then just shows the text.
        }
        return 0L;
    }

    private void startGame() {
        startActivity(new Intent(this, GameActivity.class));
        finish();
    }
}

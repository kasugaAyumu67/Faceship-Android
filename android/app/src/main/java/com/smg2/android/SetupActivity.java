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
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import java.io.File;
import java.io.IOException;
import java.io.InputStream;

/**
 * The first screen. When the previous run did not end on purpose, it shows that run's log and the
 * game's crash reports, to share. Otherwise it asks for the player's game (a .zip of the DATA folder)
 * when it is missing, checks and unpacks it, and starts the game.
 */
public class SetupActivity extends Activity {

    private static final int PICK_ZIP = 1;
    /** Set by the touch overlay's "Game data" button: show the picker even when the game is there. */
    static final String EXTRA_CHANGE = "change";

    private final Handler ui = new Handler(Looper.getMainLooper());
    private LinearLayout box;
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
        int pad = Math.round(24 * getResources().getDisplayMetrics().density);

        box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER_HORIZONTAL);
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

        // Always available: the last run's log, so it can be shared even when the run ended well
        // (before this, the log only showed up after a run that did not end on purpose).
        Button shareLog = new Button(this);
        shareLog.setText("Share last log");
        shareLog.setOnClickListener(v -> shareLastLog());
        box.addView(shareLog);

        ScrollView scroll = new ScrollView(this);
        scroll.addView(box);
        setContentView(scroll);

        String unfinished = RunLog.unfinishedPrevious(this);
        if (unfinished != null) {
            showReport(unfinished);
            return;
        }
        if (getIntent().getBooleanExtra(EXTRA_CHANGE, false)) {
            showPicker("Choose the game data to use.");
            return;
        }
        status.setText("Checking the game…");
        choose.setVisibility(View.GONE);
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

    // The previous run's log and crash report, with buttons to share them or to start the game anyway.
    private void showReport(String log) {
        StringBuilder text = new StringBuilder(log);
        String crash = RunLog.newestCrashReport(this);
        if (crash != null) {
            text.append("\n\n--- crash report ---\n").append(crash);
        }
        String shared = RunLog.limit(text.toString());

        status.setText("The last run did not end normally. Share this log so it can be looked at:");
        TextView body = new TextView(this);
        body.setText(shared);
        body.setTextColor(Color.LTGRAY);
        body.setTextSize(11);
        body.setTypeface(android.graphics.Typeface.MONOSPACE);
        box.addView(body);

        Button share = new Button(this);
        share.setText("Share log");
        share.setOnClickListener(v -> {
            Intent send = new Intent(Intent.ACTION_SEND);
            send.setType("text/plain");
            send.putExtra(Intent.EXTRA_SUBJECT, "Super Mario Galaxy 2 log");
            send.putExtra(Intent.EXTRA_TEXT, shared);
            startActivity(Intent.createChooser(send, "Share log"));
        });
        box.addView(share);

        Button start = new Button(this);
        start.setText("Start the game");
        start.setOnClickListener(v -> startGame());
        box.addView(start);
    }

    private void showPicker(String message) {
        status.setText(message);
        choose.setVisibility(View.VISIBLE);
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

    // The last run's log (the one before this run, since this screen comes before the game starts).
    private void shareLastLog() {
        java.io.File last = RunLog.last(this);
        String text;
        try {
            text = last.isFile()
                    ? new String(java.nio.file.Files.readAllBytes(last.toPath()), java.nio.charset.StandardCharsets.UTF_8)
                    : null;
        } catch (IOException e) {
            text = null;
        }
        if (text == null || text.trim().isEmpty()) {
            android.widget.Toast.makeText(this, "There is no log yet: play a run first.", android.widget.Toast.LENGTH_LONG).show();
            return;
        }
        Intent send = new Intent(Intent.ACTION_SEND);
        send.setType("text/plain");
        send.putExtra(Intent.EXTRA_SUBJECT, "Super Mario Galaxy 2 log");
        send.putExtra(Intent.EXTRA_TEXT, RunLog.limit(text));
        startActivity(Intent.createChooser(send, "Share log"));
    }

    private void startGame() {
        startActivity(new Intent(this, GameActivity.class));
        finish();
    }
}

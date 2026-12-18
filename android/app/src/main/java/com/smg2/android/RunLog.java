package com.smg2.android;

import android.content.Context;
import android.os.Build;
import android.system.Os;
import android.system.OsConstants;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.PrintWriter;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;

/**
 * A log of each run, kept in the app's data folder on the phone (Android/data/com.smg2.android/files/logs). Everything the game
 * prints (stdout and stderr, Rust panics included) goes to last.log, and so does any uncaught Java
 * exception. When the game ends normally, the last line says so; when the previous run's log does not
 * end that way, SetupActivity shows it, with the game's crash reports, to be shared.
 */
final class RunLog {

    static final String CLEAN_EXIT = "CLEAN EXIT";
    // What the share button sends at most (an intent carries about a megabyte).
    static final int SHARE_LIMIT = 200 * 1024;

    // Keeps the stream open for as long as the process runs, so its descriptor stays valid.
    private static FileOutputStream stream;

    private RunLog() {
    }

    /**
     * Android/data/com.smg2.android/files/logs: the app's own folder on the phone's storage, which the
     * file manager can open (the private files folder cannot be reached without a debuggable build).
     * Falls back to the private folder when there is no external storage.
     */
    static File folder(Context context) {
        File external = context.getExternalFilesDir(null);
        File base = external != null ? external : context.getFilesDir();
        return new File(base, "logs");
    }

    static File last(Context context) {
        return new File(folder(context), "last.log");
    }

    static File previous(Context context) {
        return new File(folder(context), "previous.log");
    }

    /** The game's crash reports (crates/hw crash.rs writes them to sb4-recomp/crashes). */
    static File crashes(Context context) {
        return new File(new File(context.getFilesDir(), "sb4-recomp"), "crashes");
    }

    /** Starts this run's log. The one before becomes previous.log. Call before the game starts. */
    static void start(Context context) {
        File dir = folder(context);
        if (!dir.isDirectory() && !dir.mkdirs()) {
            return;
        }
        File previous = previous(context);
        if (previous.exists()) {
            previous.delete();
        }
        File last = last(context);
        if (last.exists()) {
            last.renameTo(previous);
        }
        try {
            stream = new FileOutputStream(last);
            // Native output (Rust's println and panics) goes to the same file as Java's System.out/err.
            Os.dup2(stream.getFD(), OsConstants.STDOUT_FILENO);
            Os.dup2(stream.getFD(), OsConstants.STDERR_FILENO);
        } catch (IOException | android.system.ErrnoException e) {
            stream = null;
            return;
        }
        String when = new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US).format(new Date());
        System.out.println("run started " + when + " on " + Build.MODEL + ", Android " + Build.VERSION.RELEASE);

        Thread.UncaughtExceptionHandler before = Thread.getDefaultUncaughtExceptionHandler();
        Thread.setDefaultUncaughtExceptionHandler((thread, error) -> {
            System.err.println("uncaught exception in thread " + thread.getName() + ":");
            error.printStackTrace(System.err);
            System.err.flush();
            if (before != null) {
                before.uncaughtException(thread, error);
            }
        });
    }

    /** Marks the run as ended on purpose. */
    static void end() {
        System.out.println(CLEAN_EXIT);
        System.out.flush();
    }

    /** The previous run's log, when it did not end on purpose; otherwise null. */
    static String unfinishedPrevious(Context context) {
        File previous = previous(context);
        if (!previous.isFile()) {
            return null;
        }
        try {
            String text = new String(Files.readAllBytes(previous.toPath()), StandardCharsets.UTF_8);
            return text.trim().endsWith(CLEAN_EXIT) ? null : text;
        } catch (IOException e) {
            return null;
        }
    }

    /** The newest crash report of the game, or null when there is none. */
    static String newestCrashReport(Context context) {
        File[] reports = crashes(context).listFiles((dir, name) -> name.startsWith("crash-") && name.endsWith(".txt"));
        if (reports == null || reports.length == 0) {
            return null;
        }
        File newest = reports[0];
        for (File report : reports) {
            if (report.lastModified() > newest.lastModified()) {
                newest = report;
            }
        }
        try {
            return new String(Files.readAllBytes(newest.toPath()), StandardCharsets.UTF_8);
        } catch (IOException e) {
            return null;
        }
    }

    /** The last SHARE_LIMIT characters of {@code text}. */
    static String limit(String text) {
        return text.length() <= SHARE_LIMIT ? text : text.substring(text.length() - SHARE_LIMIT);
    }
}

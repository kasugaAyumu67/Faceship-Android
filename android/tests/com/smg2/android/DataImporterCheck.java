package com.smg2.android;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.zip.ZipEntry;
import java.util.zip.ZipOutputStream;

/**
 * Plain-Java checks for DataImporter (no JUnit, no Android): run with javac and java, see the
 * README of the tests folder. Builds synthetic zips, so no game data is needed.
 */
public final class DataImporterCheck {

    static int failures;

    public static void main(String[] args) throws Exception {
        File base = Files.createTempDirectory("smg2-import").toFile();
        byte[] dol = "fake main.dol".getBytes(StandardCharsets.US_ASCII);
        String dolSha = DataImporter.sha256(writeTemp(base, "dol.bin", dol));

        // 1. Good zip with the folder at the root, plus a hostile entry that must be ignored.
        byte[] good = zip(files("", "SB4E01", 0, dol, false), "../escape.txt", "x");
        File data = new File(base, "good");
        File finalDir = DataImporter.importZip(new ByteArrayInputStream(good), good.length, data, dolSha, null);
        check("good zip imports", finalDir.isDirectory() && new File(finalDir, "sys/main.dol").isFile());
        check("hostile entry not written outside", !new File(data, "escape.txt").exists()
                && !new File(base, "escape.txt").exists());
        check("problem() is null for a good folder", DataImporter.problem(finalDir, dolSha) == null);

        // 2. Zip wrapped in a DATA/ folder is found too.
        byte[] wrapped = zip(files("DATA/", "SB4E01", 0, dol, false));
        File finalWrapped = DataImporter.importZip(new ByteArrayInputStream(wrapped), wrapped.length,
                new File(base, "wrapped"), dolSha, null);
        check("zip inside DATA/ imports", new File(finalWrapped, "sys/main.dol").isFile());

        // 3. Wrong game id and wrong revision are refused.
        expectRefused("wrong game id refused", zip(files("", "RWLE01", 0, dol, false)), dolSha, "RWLE01");
        expectRefused("revision 1 refused", zip(files("", "SB4E01", 1, dol, false)), dolSha, "revision");

        // 4. Wrong main.dol checksum is refused.
        expectRefused("wrong dol refused", zip(files("", "SB4E01", 0, "other".getBytes(StandardCharsets.US_ASCII), false)), dolSha, "SHA-256");

        // 5. A missing required file is refused.
        expectRefused("missing bi2.bin refused", zip(files("", "SB4E01", 0, dol, true)), dolSha, "bi2.bin");

        // 6. settings.toml gets [game] extracted_dir and keeps the other lines.
        File settings = new File(base, "sb4-recomp/settings.toml");
        DataImporter.writeExtractedDir(settings, finalDir);
        String text = read(settings);
        check("new settings.toml has the version", text.startsWith("version = 4\n"));
        check("extracted_dir written under [game]", text.contains("[game]\nextracted_dir = \""));
        write(settings, "version = 4\n\n[game]\nextracted_dir = \"/old\"\n\n[display]\nfullscreen = true\n");
        DataImporter.writeExtractedDir(settings, finalDir);
        text = read(settings);
        check("existing extracted_dir replaced", text.contains("extracted_dir = \"" + finalDir.getAbsolutePath() + "\""));
        check("other sections kept", text.contains("[display]\nfullscreen = true"));
        check("old value gone", !text.contains("/old"));

        // 7. TOML quoting of a path with quotes and backslashes.
        check("tomlString escapes", DataImporter.tomlString("a\"b\\c").equals("\"a\\\"b\\\\c\""));

        System.out.println(failures == 0 ? "All DataImporter checks passed." : failures + " check(s) failed.");
        if (failures != 0) {
            System.exit(1);
        }
    }

    private static void expectRefused(String name, byte[] zip, String dolSha, String contains) throws IOException {
        File dir = new File(Files.createTempDirectory("smg2-refuse").toFile(), "data");
        try {
            DataImporter.importZip(new ByteArrayInputStream(zip), zip.length, dir, dolSha, null);
            check(name, false);
        } catch (IOException e) {
            check(name + " (message: " + e.getMessage() + ")", e.getMessage().contains(contains));
        }
    }

    // Files of a fake DATA folder; `prefix` puts them inside a folder, `missingBi2` leaves one out.
    private static java.util.List<String[]> files(String prefix, String id, int revision, byte[] dol, boolean missingBi2) {
        java.util.List<String[]> list = new java.util.ArrayList<>();
        byte[] boot = new byte[8];
        byte[] header = id.getBytes(StandardCharsets.US_ASCII);
        System.arraycopy(header, 0, boot, 0, 6);
        boot[7] = (byte) revision;
        list.add(new String[] {prefix + "files/A.arc", "1"});
        list.add(new String[] {prefix + "sys/boot.bin", new String(boot, StandardCharsets.ISO_8859_1)});
        if (!missingBi2) {
            list.add(new String[] {prefix + "sys/bi2.bin", "b"});
        }
        list.add(new String[] {prefix + "sys/apploader.img", "a"});
        list.add(new String[] {prefix + "sys/fst.bin", "f"});
        list.add(new String[] {prefix + "sys/main.dol", new String(dol, StandardCharsets.ISO_8859_1)});
        return list;
    }

    private static byte[] zip(java.util.List<String[]> entries, String... extra) throws IOException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ZipOutputStream out = new ZipOutputStream(bytes)) {
            for (String[] e : entries) {
                out.putNextEntry(new ZipEntry(e[0]));
                out.write(e[1].getBytes(StandardCharsets.ISO_8859_1));
                out.closeEntry();
            }
            for (int i = 0; i + 1 < extra.length; i += 2) {
                out.putNextEntry(new ZipEntry(extra[i]));
                out.write(extra[i + 1].getBytes(StandardCharsets.ISO_8859_1));
                out.closeEntry();
            }
        }
        return bytes.toByteArray();
    }

    private static File writeTemp(File dir, String name, byte[] content) throws IOException {
        File f = new File(dir, name);
        Files.write(f.toPath(), content);
        return f;
    }

    private static String read(File f) throws IOException {
        return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
    }

    private static void write(File f, String text) throws IOException {
        f.getParentFile().mkdirs();
        Files.write(f.toPath(), text.getBytes(StandardCharsets.UTF_8));
    }

    private static void check(String name, boolean ok) {
        System.out.println((ok ? "ok   " : "FAIL ") + name);
        if (!ok) {
            failures++;
        }
    }
}

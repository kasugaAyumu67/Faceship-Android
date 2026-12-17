//! The macOS app: `target/release/Starship.app`, one double-clickable folder with the launcher,
//! the game and the libraries they load (the Vulkan loader, MoltenVK and SDL), so that it runs
//! on a Mac without Homebrew. `sb4 build` makes it last, `sb4 app` alone.
//!
//! ```text
//! Starship.app/Contents/Info.plist
//!                       MacOS/sb4-launcher      what a double-click starts
//!                       MacOS/sb4-game          what the launcher's Play starts
//!                       Frameworks/libvulkan.1.dylib, libMoltenVK.dylib, MoltenVK_icd.json,
//!                                  libSDL3.dylib (when Homebrew has SDL 3)
//!                       Resources/AppIcon.icns
//! ```
//!
//! The game finds the loader and SDL in `../Frameworks` of its own folder, and hands MoltenVK to
//! the loader itself (`crates/render/src/gpu.rs`); the bundle needs no environment variable.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The folder's name, under `target/release`.
pub const APP_NAME: &str = "Starship.app";

/// What the system knows the app by. It follows the project's address on GitHub, the usual
/// choice of a project with no domain of its own; it must not change, because the system keeps
/// the app's permissions and its place in the Dock under it.
const IDENTIFIER: &str = "io.github.tangerineturtle1.starship";

/// The oldest macOS the programs are made for: the Rust programs ask for 11, MoltenVK for 12.
/// The app asks for more when a library it carries does.
const LOWEST_MACOS: (u32, u32) = (12, 0);

/// The Vulkan version MoltenVK's driver list names (the version it is built for).
const MOLTENVK_API: &str = "1.4.0";

/// Where the app is made in `root`.
pub fn app_path(root: &Path) -> PathBuf {
    root.join("target").join("release").join(APP_NAME)
}

/// What the app is made of, each a file that exists (but for the optional ones).
struct Parts {
    launcher: PathBuf,
    game: PathBuf,
    loader: PathBuf,
    moltenvk: PathBuf,
    sdl: Option<PathBuf>,
}

/// A library Homebrew installed, with its links followed: `file` in the `lib` folder of
/// `formula`. Asks `brew --prefix`, and without `brew` on the path looks where Homebrew is on a
/// Mac with Apple silicon.
pub fn homebrew_library(formula: &str, file: &str) -> Option<PathBuf> {
    let asked = Command::new("brew").args(["--prefix", formula]).output().ok().filter(|o| o.status.success());
    let prefix = asked.map(|o| PathBuf::from(String::from_utf8_lossy(&o.stdout).trim())).filter(|p| p.is_dir());
    let prefix = prefix.unwrap_or_else(|| PathBuf::from("/opt/homebrew/opt").join(formula));
    std::fs::canonicalize(prefix.join("lib").join(file)).ok()
}

/// The lowest macOS that the Mach-O file `path` says it runs on, when it says (a file that is not
/// one, or one with several architectures, says nothing).
fn minimum_macos(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = Vec::new();
    std::fs::File::open(path).ok()?.take(1 << 16).read_to_end(&mut head).ok()?;
    let word = |at: usize| head.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    if word(0)? != 0xfeed_facf {
        return None;
    }
    let (commands, mut at) = (word(16)?, 32);
    for _ in 0..commands {
        let (kind, size) = (word(at)?, word(at + 4)? as usize);
        // The version is packed as major, minor and patch in 16, 8 and 8 bits.
        let version = match kind {
            // LC_BUILD_VERSION: the platform (1 is macOS), then the version.
            0x32 if word(at + 8)? == 1 => word(at + 12),
            // LC_VERSION_MIN_MACOSX.
            0x24 => word(at + 8),
            _ => None,
        };
        if let Some(version) = version {
            return Some((version >> 16, (version >> 8) & 0xff));
        }
        at += size.max(8);
    }
    None
}

/// `Info.plist`: the app's name, version and what the system is to know of it.
fn info_plist(version: &str, minimum: (u32, u32)) -> String {
    let entries = [
        ("CFBundleDevelopmentRegion", "<string>en</string>".to_string()),
        ("CFBundleDisplayName", "<string>Starship</string>".to_string()),
        ("CFBundleExecutable", "<string>sb4-launcher</string>".to_string()),
        ("CFBundleIconFile", "<string>AppIcon</string>".to_string()),
        ("CFBundleIdentifier", format!("<string>{IDENTIFIER}</string>")),
        ("CFBundleInfoDictionaryVersion", "<string>6.0</string>".to_string()),
        ("CFBundleName", "<string>Starship</string>".to_string()),
        ("CFBundlePackageType", "<string>APPL</string>".to_string()),
        ("CFBundleShortVersionString", format!("<string>{version}</string>")),
        ("CFBundleVersion", format!("<string>{version}</string>")),
        // The category is what makes macOS turn Game Mode on when the game is full screen.
        ("LSApplicationCategoryType", "<string>public.app-category.games</string>".to_string()),
        ("LSMinimumSystemVersion", format!("<string>{}.{}</string>", minimum.0, minimum.1)),
        ("NSHighResolutionCapable", "<true/>".to_string()),
        ("NSPrincipalClass", "<string>NSApplication</string>".to_string()),
        // On a Mac with two graphics cards, lets the system use the weaker one for the launcher.
        ("NSSupportsAutomaticGraphicsSwitching", "<true/>".to_string()),
    ];
    let mut text = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (key, value) in entries {
        text.push_str(&format!("\t<key>{key}</key>\n\t{value}\n"));
    }
    text.push_str("</dict>\n</plist>\n");
    text
}

/// `MoltenVK_icd.json`: the driver list a Vulkan loader reads (`VK_DRIVER_FILES`), naming the
/// library beside it. The game does not need it, since it hands MoltenVK to the loader itself,
/// but Vulkan tools run from the app's folder do.
fn icd_json() -> String {
    format!(
        "{{\n    \"file_format_version\": \"1.0.0\",\n    \"ICD\": {{\n        \"library_path\": \"libMoltenVK.dylib\",\n        \"api_version\": \"{MOLTENVK_API}\",\n        \"is_portability_driver\": true\n    }}\n}}\n"
    )
}

/// Copies `from` (the file itself, not a link to it) to `to`, which anyone may run but only the
/// owner may write: Homebrew's libraries are read-only, and signing writes into them.
fn copy_file(from: &Path, to: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let at = |e: std::io::Error| format!("{}: {e}", to.display());
    std::fs::copy(from, to).map_err(at)?;
    std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755)).map_err(at)
}

/// Makes the folder tree of the app in `stage` (which is not there yet) from `parts`.
fn assemble(stage: &Path, parts: &Parts) -> Result<(), String> {
    let contents = stage.join("Contents");
    let (programs, frameworks, resources) = (contents.join("MacOS"), contents.join("Frameworks"), contents.join("Resources"));
    for dir in [&programs, &frameworks, &resources] {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    copy_file(&parts.launcher, &programs.join("sb4-launcher"))?;
    copy_file(&parts.game, &programs.join("sb4-game"))?;
    copy_file(&parts.loader, &frameworks.join("libvulkan.1.dylib"))?;
    copy_file(&parts.moltenvk, &frameworks.join("libMoltenVK.dylib"))?;
    if let Some(sdl) = &parts.sdl {
        copy_file(sdl, &frameworks.join("libSDL3.dylib"))?;
    }
    let mut minimum = LOWEST_MACOS;
    let carried = [Some(&parts.launcher), Some(&parts.game), Some(&parts.loader), Some(&parts.moltenvk), parts.sdl.as_ref()];
    for file in carried.into_iter().flatten() {
        minimum = minimum.max(minimum_macos(file).unwrap_or(LOWEST_MACOS));
    }
    let write = |path: PathBuf, text: String| std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()));
    write(contents.join("Info.plist"), info_plist(env!("CARGO_PKG_VERSION"), minimum))?;
    write(frameworks.join("MoltenVK_icd.json"), icd_json())
}

/// Runs `program` and turns its failure into a sentence with what it said.
fn run(what: &str, command: &mut Command) -> Result<(), String> {
    let output = command.output().map_err(|e| format!("{what}: could not start it: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(format!("{what} failed ({}): {}", output.status, String::from_utf8_lossy(&output.stderr).trim()))
}

/// `sb4 app`: makes `target/release/Starship.app` from the launcher and the game as built, the
/// libraries Homebrew has, and the icon from the player's game files in `game_folder`.
pub fn make(root: &Path, game_folder: &Path) -> Result<(), String> {
    let launcher = root.join("target").join("release").join("sb4-launcher");
    let game = root.join("game").join("target").join("release").join("sb4-game");
    for program in [&launcher, &game] {
        if !program.is_file() {
            return Err(format!("{} is not built: run `sb4 build` first", program.display()));
        }
    }
    let loader = homebrew_library("vulkan-loader", "libvulkan.1.dylib").ok_or("the Vulkan loader was not found: brew install vulkan-loader molten-vk")?;
    let moltenvk = homebrew_library("molten-vk", "libMoltenVK.dylib").ok_or("MoltenVK was not found: brew install molten-vk")?;
    let sdl = homebrew_library("sdl3", "libSDL3.dylib");
    if sdl.is_none() {
        println!("note: brew install sdl3 for PlayStation and Switch pad features; the app is made without SDL");
    }
    let parts = Parts { launcher: launcher.clone(), game, loader, moltenvk, sdl };

    // Made beside the app and moved into place whole, so that one that fails to be made leaves
    // the app that was there.
    let app = app_path(root);
    let stage = app.with_file_name(format!("{APP_NAME}.partial"));
    let _ = std::fs::remove_dir_all(&stage);
    assemble(&stage, &parts).inspect_err(|_| {
        let _ = std::fs::remove_dir_all(&stage);
    })?;

    // The icon is the launcher's picture of the ship from the game files. An app without it
    // keeps the icon of the app that was there.
    let icon = stage.join("Contents").join("Resources").join("AppIcon.icns");
    let written = Command::new(&launcher).arg("--write-icon").arg(game_folder).arg(&icon).current_dir(root).output();
    if !written.as_ref().is_ok_and(|o| o.status.success()) {
        let why = match written {
            Ok(o) => String::from_utf8_lossy(&o.stderr).trim().to_string(),
            Err(e) => e.to_string(),
        };
        let kept = app.join("Contents").join("Resources").join("AppIcon.icns");
        let outcome = if std::fs::copy(&kept, &icon).is_ok() { "keeps the icon it had" } else { "gets no icon" };
        println!("note: the icon could not be made ({why}); the app {outcome}");
    }

    // Ad hoc, with no certificate: Apple silicon runs no program that is not signed at all.
    let signed = run("signing the app", Command::new("codesign").args(["--force", "--deep", "--sign", "-"]).arg(&stage))
        .and_then(|()| run("checking the app's signature", Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&stage)));
    if let Err(e) = signed {
        let _ = std::fs::remove_dir_all(&stage);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&app);
    std::fs::rename(&stage, &app).map_err(|e| format!("{}: {e}", app.display()))?;
    println!("made {}", app.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sb4-bundle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The start of a 64-bit Mach-O file with one load command.
    fn macho(command: u32, body: &[u32]) -> Vec<u8> {
        let size = 8 + 4 * body.len() as u32;
        let words = [0xfeed_facf, 0x0100_000c, 0, 2, 1, size, 0, 0, command, size];
        words.iter().chain(body).flat_map(|w| w.to_le_bytes()).collect()
    }

    #[test]
    fn the_lowest_system_a_program_says_it_runs_on_is_read_from_its_header() {
        let dir = dir("macho");
        let (build, old, other) = (dir.join("build"), dir.join("old"), dir.join("other"));
        // A build version for macOS 27.0 (platform 1), and for iOS, which is not asked.
        std::fs::write(&build, macho(0x32, &[1, 27 << 16, 27 << 16, 0])).unwrap();
        std::fs::write(&old, macho(0x24, &[(11 << 16) | (3 << 8), 0])).unwrap();
        std::fs::write(&other, macho(0x32, &[2, 17 << 16, 17 << 16, 0])).unwrap();
        assert_eq!(minimum_macos(&build), Some((27, 0)));
        assert_eq!(minimum_macos(&old), Some((11, 3)));
        assert_eq!(minimum_macos(&other), None);
        std::fs::write(dir.join("text"), "not a program").unwrap();
        assert_eq!(minimum_macos(&dir.join("text")), None);
        assert_eq!(minimum_macos(&dir.join("missing")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_plist_names_the_program_the_version_the_category_and_the_system_it_needs() {
        let plist = info_plist("0.1.0", (14, 2));
        for line in [
            "<key>CFBundleExecutable</key>\n\t<string>sb4-launcher</string>",
            "<key>CFBundleIconFile</key>\n\t<string>AppIcon</string>",
            "<key>CFBundleShortVersionString</key>\n\t<string>0.1.0</string>",
            "<key>CFBundleVersion</key>\n\t<string>0.1.0</string>",
            "<key>LSApplicationCategoryType</key>\n\t<string>public.app-category.games</string>",
            "<key>LSMinimumSystemVersion</key>\n\t<string>14.2</string>",
            "<key>NSHighResolutionCapable</key>\n\t<true/>",
            "<key>NSSupportsAutomaticGraphicsSwitching</key>\n\t<true/>",
        ] {
            assert!(plist.contains(line), "missing {line:?} in {plist}");
        }
        assert!(plist.starts_with("<?xml") && plist.ends_with("</plist>\n"));
    }

    #[test]
    fn the_driver_list_names_the_library_beside_it_without_a_folder() {
        assert!(icd_json().contains("\"library_path\": \"libMoltenVK.dylib\""));
        assert!(icd_json().contains("\"is_portability_driver\": true"));
    }

    #[test]
    fn the_tree_has_each_program_and_library_where_the_game_looks_and_the_system_asked_for_is_the_highest() {
        let dir = dir("tree");
        let file = |name: &str, bytes: Vec<u8>| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        };
        let parts = Parts {
            launcher: file("launcher", macho(0x24, &[11 << 16, 0])),
            game: file("game", b"game".to_vec()),
            loader: file("loader", macho(0x32, &[1, 15 << 16, 15 << 16, 0])),
            moltenvk: file("moltenvk", macho(0x32, &[1, 12 << 16, 12 << 16, 0])),
            sdl: Some(file("sdl", b"sdl".to_vec())),
        };
        let stage = dir.join("Starship.app");
        assemble(&stage, &parts).unwrap();
        for path in ["MacOS/sb4-launcher", "MacOS/sb4-game", "Frameworks/libvulkan.1.dylib", "Frameworks/libMoltenVK.dylib", "Frameworks/libSDL3.dylib", "Frameworks/MoltenVK_icd.json", "Info.plist"] {
            assert!(stage.join("Contents").join(path).is_file(), "{path}");
        }
        let plist = std::fs::read_to_string(stage.join("Contents/Info.plist")).unwrap();
        assert!(plist.contains("<string>15.0</string>"), "the loader's 15.0 is the highest: {plist}");
        // Without SDL, no library of it.
        let without = dir.join("Without.app");
        assemble(&without, &Parts { sdl: None, ..parts }).unwrap();
        assert!(!without.join("Contents/Frameworks/libSDL3.dylib").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_program_that_is_not_built_is_asked_for_by_name() {
        let root = dir("unbuilt");
        let error = make(&root, &root).unwrap_err();
        assert!(error.contains("sb4-launcher is not built: run `sb4 build` first"), "{error}");
        let _ = std::fs::remove_dir_all(&root);
    }
}

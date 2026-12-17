//! Gives the game's program file the game's own icon, the one its save file shows (Mario and a
//! Luma): Explorer and the taskbar show it, and the game's window takes it from the program
//! (resource 1).
//!
//! The icon is made from the player's game files, so it is not in the repository:
//! `sb4-launcher --write-game-icon <game folder> game/app/icon.ico` writes it, and the next build
//! of the game puts it in. Without it the game has no icon of its own.

#[path = "../../launcher/icon_resource.rs"]
mod icon_resource;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../launcher/icon_resource.rs");
    icon_resource::embed(std::path::Path::new("icon.ico"));
    commit();
}

/// Tells the program which commit of the checkout it was built from (`SB4_COMMIT`, for crash
/// reports): its short name, with `+` when files were changed since; nothing outside a
/// checkout or without git.
fn commit() {
    let git = |args: &[&str]| {
        // No optional locks: `git status` would otherwise write the refreshed index back, which
        // is a change in a file this script watches, and builds the program again for nothing.
        let out = std::process::Command::new("git").arg("--no-optional-locks").args(args).output().ok()?;
        out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let Some(name) = git(&["rev-parse", "--short", "HEAD"]).filter(|name| !name.is_empty()) else { return };
    let changed = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=SB4_COMMIT={name}{}", if changed { "+" } else { "" });
    // Asked again when the checkout moves to another commit, when files are staged, and when
    // a file of the program's own source changes, so that the `+` is never stale. (The
    // generated `game/code` is not in the checkout, so it is left out.)
    if let Some(dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={dir}/HEAD");
        println!("cargo:rerun-if-changed={dir}/logs/HEAD");
        println!("cargo:rerun-if-changed={dir}/index");
    }
    for source in ["src", "../sb4.cfg", "../Cargo.toml", "../../crates", "../../Cargo.toml"] {
        println!("cargo:rerun-if-changed={source}");
    }
}

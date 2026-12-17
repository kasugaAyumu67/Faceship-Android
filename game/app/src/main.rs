//! The desktop executable: the game itself is in the library (`sb4_game::run`), which Android
//! loads as `libmain.so` instead.

fn main() -> std::process::ExitCode {
    sb4_game::run()
}

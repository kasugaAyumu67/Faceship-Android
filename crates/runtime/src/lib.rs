//! Runtime support for recompiled code: guest CPU state, guest memory, and the helpers the
//! generated Rust calls for anything more involved than a register move.

/// `std`'s `eprintln`, but one that loses the line where it cannot be written instead of ending
/// the program: the launcher sends these messages to a file, whose disk may be full.
#[macro_export]
macro_rules! eprintln {
    ($($arg:tt)*) => {{
        let _ = ::std::io::Write::write_fmt(&mut ::std::io::stderr(), ::std::format_args!("{}\n", ::std::format_args!($($arg)*)));
    }};
}

pub mod clock;
pub mod cpu;
pub mod mem;
pub mod ps;
pub mod table;

pub use cpu::{Cpu, Registers};
pub use mem::Mem;
pub use ps::Ps;
pub use table::{GuestFn, install_functions, lookup_function};

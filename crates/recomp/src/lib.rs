//! Static recompiler: function discovery and Rust code generation.

pub mod analysis;
pub mod codegen;
pub mod config;

pub use analysis::{Analysis, Block, Code, EntryKind, Function, JumpTable};
pub use codegen::{GenStats, Options, generate};
pub use config::Config;

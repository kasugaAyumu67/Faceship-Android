//! Guest address → recompiled function lookup, used for indirect calls and jumps.

use crate::cpu::Cpu;
use std::sync::OnceLock;

/// A recompiled guest function. All arguments and results travel in the guest registers.
pub type GuestFn = fn(&mut Cpu);

struct FnTable {
    base: u32,
    slots: Box<[Option<GuestFn>]>,
}

static FUNCTIONS: OnceLock<FnTable> = OnceLock::new();

/// Installs the function table. `list` holds `(guest address, function)` pairs in any order.
/// Call once at startup, before running guest code.
pub fn install_functions(list: &[(u32, GuestFn)]) {
    let base = list.iter().map(|&(a, _)| a).min().unwrap_or(0);
    let top = list.iter().map(|&(a, _)| a).max().unwrap_or(0);
    let mut slots = vec![None; ((top - base) / 4 + 1) as usize].into_boxed_slice();
    for &(addr, f) in list {
        slots[((addr - base) / 4) as usize] = Some(f);
    }
    if FUNCTIONS.set(FnTable { base, slots }).is_err() {
        panic!("function table installed twice");
    }
}

#[inline]
pub fn lookup_function(addr: u32) -> Option<GuestFn> {
    let table = FUNCTIONS.get()?;
    let offset = addr.wrapping_sub(table.base);
    if offset & 3 != 0 {
        return None;
    }
    table.slots.get((offset / 4) as usize).copied().flatten()
}

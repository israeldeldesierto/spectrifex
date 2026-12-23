//! What the program itself asks of each system.

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{WindowHost, search_dlls_safely};

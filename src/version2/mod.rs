//! The [Web Open Font Format][1] of version 2.0.
//!
//! [1]: https://www.w3.org/TR/WOFF2/

pub mod directory;
pub mod header;

pub use directory::Table as Directory;
pub use header::Table as Header;

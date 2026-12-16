//! Builder and parser of fonts in Web Open Font Format.
//!
//! ## Example
//!
//! The following shows how a compressed font can be read:
//!
//! ```
//! use webtype::opentype::truetype::tables::FontHeader;
//! use webtype::File;
//!
//! macro_rules! ok(($result:expr) => ($result.unwrap()));
//!
//! let path = "NotoNaskhArabic-Regular.woff2";
//! # let path = "tests/fixtures/NotoNaskhArabic-Regular.woff2";
//! let mut tape = ok!(std::fs::File::open(path));
//! let File { mut fonts, mut tape, .. } = ok!(File::read(&mut tape));
//!
//! let font_header = ok!(ok!(fonts[0].take::<_, FontHeader>(&mut tape)));
//! assert_eq!(font_header.units_per_em, 2048);
//! ```
//!
//! The following shows how a non-compressed font can be written:
//!
//! ```no_run
//! use webtype::opentype::Builder;
//! use webtype::version2::{write, Options};
//!
//! macro_rules! ok(($result:expr) => ($result.unwrap()));
//!
//! let path = "NotoNaskhArabic-Regular.ttf";
//! let mut tape = ok!(std::fs::File::open(path));
//! let builder = ok!(Builder::read(&mut tape));
//!
//! let path = "NotoNaskhArabic-Regular.woff2";
//! let mut tape = ok!(std::fs::File::create(path));
//! ok!(write(&mut tape, &builder, &Options::default()));
//! ```
//!
//! ## Limitations
//!
//! The transformations of the `glyf`, `loca`, and `hmtx` tables are not implemented yet. When
//! reading, transformed tables are given as they are stored, and the table directory tells which
//! ones are such. When writing, all tables are stored without transformations, which is valid but
//! gives larger files than those of an encoder applying the transformations, and a file that has
//! been read with transformed tables cannot be written.

pub extern crate opentype;

#[macro_use(dereference, error, graph, raise, table)]
extern crate bytewise;

pub mod version1;
pub mod version2;

mod file;
mod number;

pub use bytewise::{Error, Result, graph, tape, value, walue};
pub use opentype::{Builder, Parser};

pub use file::File;
pub use number::v32;

/// Check if a tag is recognized.
#[inline]
pub fn accept(tag: &opentype::truetype::Tag) -> bool {
    matches!(&tag.0, b"wOFF" | b"wOF2")
}

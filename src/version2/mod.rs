//! The [Web Open Font Format][1] of version 2.0.
//!
//! [1]: https://www.w3.org/TR/WOFF2/

pub mod directory;
pub mod header;

#[cfg(test)]
mod tests;

use opentype::truetype::Tag;
use opentype::{Builder, Parser};

use crate::Result;

pub use directory::Table as Directory;
pub use header::Table as Header;

/// Options of writing.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// The quality of compression from 0, which is the fastest, to 11, which gives the smallest
    /// files. The default is 8.
    pub quality: u32,
}

impl Default for Options {
    #[inline]
    fn default() -> Self {
        Self { quality: 8 }
    }
}

/// Read a file.
pub(crate) fn read<T: crate::tape::Read>(mut tape: T) -> Result<(Parser, Vec<u8>, Directory)> {
    use crate::value::Read as ValueRead;
    use crate::walue::Read as WalueRead;

    let header = Header::read(&mut tape)?;
    let directory = Directory::read(&mut tape, &header)?;
    let offsets = directory.as_offsets(&header);
    let data = directory.decompress(&mut tape, &header)?;
    Ok((Parser { offsets }, data, directory))
}

/// Write a font as a file.
///
/// The tables are stored without transformations. A table comes out of a decoder byte for byte
/// with two exceptions demanded by the format: the digital signature is left out, and bit 11 of
/// the flags of the font header is set. A decoder also recomputes the checksums, so the one of
/// the font, which is in the font header, might change.
pub fn write<T: crate::tape::Write>(
    tape: &mut T,
    builder: &Builder,
    options: &Options,
) -> Result<()> {
    use crate::walue::Write;

    const HEADER_SIZE: usize = 48;
    const FLAGS_OFFSET: usize = 16;
    const REVISION_OFFSET: usize = 4;

    let mut tables = builder
        .tables
        .iter()
        .filter(|(tag, _)| tag != b"DSIG")
        .collect::<Vec<_>>();
    // The format demands the glyph locations to come after the glyph data, which is the case
    // when the tables are in the order of their tags.
    let position = |tag: &[u8; 4]| tables.iter().position(|(other, _)| other == tag);
    if let (Some(glyphs), Some(locations)) = (position(b"glyf"), position(b"loca"))
        && locations < glyphs
    {
        let table = tables.remove(locations);
        tables.insert(glyphs, table);
    }

    let mut version = (0, 0);
    let mut uncompressed_size = 12 + 16 * tables.len();
    let mut uncompressed = Vec::new();
    let mut records = Vec::with_capacity(tables.len());
    for (tag, table_data) in tables {
        let size: u32 = convert(table_data.len())?;
        let start = uncompressed.len();
        uncompressed.extend_from_slice(table_data);
        if &tag.0 == b"head" {
            let table_data = &mut uncompressed[start..];
            if table_data.len() < FLAGS_OFFSET + 2 {
                raise!("found a malformed font header");
            }
            table_data[FLAGS_OFFSET] |= 0b0000_1000;
            version = (
                u16::from_be_bytes([table_data[REVISION_OFFSET], table_data[REVISION_OFFSET + 1]]),
                u16::from_be_bytes([
                    table_data[REVISION_OFFSET + 2],
                    table_data[REVISION_OFFSET + 3],
                ]),
            );
        }
        let transformation = match &tag.0 {
            b"glyf" | b"loca" => 3,
            _ => 0,
        };
        records.push(directory::Record::new(*tag, transformation, size, None)?);
        uncompressed_size += (size as usize).next_multiple_of(4);
    }

    let directory = Directory { records };
    let compressed = directory.compress(&uncompressed, options.quality)?;
    let mut header = Header {
        signature: Tag(*b"wOF2"),
        flavor: builder.version.into(),
        table_count: convert(directory.records.len())?,
        uncompressed_data_size: convert(uncompressed_size)?,
        compressed_data_size: convert(compressed.len())?,
        major_version: version.0,
        minor_version: version.1,
        ..Default::default()
    };
    let directory_data = directory.to_bytes(&header)?;
    // The format does not ask for padding at the end, but the reference decoder does.
    //
    // Reference:
    // https://github.com/google/woff2/blob/master/src/woff2_dec.cc
    let size = HEADER_SIZE + directory_data.len() + compressed.len();
    let padding = size.next_multiple_of(4) - size;
    header.size = convert(size + padding)?;
    tape.give(&header)?;
    tape.give_bytes(&directory_data)?;
    tape.give_bytes(&compressed)?;
    tape.give_bytes(&[0; 3][..padding])
}

fn convert<T: TryFrom<usize>>(value: usize) -> Result<T> {
    match T::try_from(value) {
        Ok(value) => Ok(value),
        _ => raise!("found a value that is too large"),
    }
}

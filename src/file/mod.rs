use std::io::Cursor;

use opentype::Font;
use opentype::truetype::Tag;

use crate::Result;
use crate::version2::{self, Directory, Options};

/// A file in Web Open Font Format.
///
/// The fonts and the tape can come from a file in Web Open Font Format or from a font that is not
/// compressed. In the latter case, there is no table directory.
pub struct File {
    /// The fonts.
    pub fonts: Vec<Font>,
    /// The font data, which is not compressed.
    pub tape: Cursor<Vec<u8>>,
    /// The table directory the fonts have been read from, if any. Transformed tables are given
    /// on the tape as they are stored, and the directory tells which ones are such.
    pub directory: Option<Directory>,
}

impl File {
    /// Read a file.
    pub fn read<T: crate::tape::Read>(tape: &mut T) -> Result<File> {
        use crate::tape::Read;

        match Read::peek::<(Tag, Tag)>(tape)? {
            (tag, _) if tag.0 == *b"wOFF" => {
                raise!("found version 1, which is not supported yet");
            }
            (_, tag) if tag.0 == *b"ttcf" => {
                raise!("found a TrueType collection, which is not supported yet");
            }
            _ => {}
        }
        let (font, data, directory) = version2::read(tape)?;
        Ok(File {
            fonts: vec![font],
            tape: Cursor::new(data),
            directory: Some(directory),
        })
    }

    /// Write a file.
    ///
    /// The file is of version 2.0 and has one font, whose tables are taken from the tape by the
    /// offsets and sizes of the font and stored without transformations. A table comes out of a
    /// decoder byte for byte with two exceptions demanded by the format: the digital signature
    /// is left out, and bit 11 of the flags of the font header is set. A decoder also recomputes
    /// the checksums, so the one of the font, which is in the font header, might change.
    ///
    /// Tables that are transformed according to the table directory are not supported yet.
    pub fn write<T: crate::tape::Write>(&self, tape: &mut T, options: &Options) -> Result<()> {
        let font = match self.fonts.as_slice() {
            [font] => font,
            _ => raise!("found a number of fonts other than one, which is not supported yet"),
        };
        if let Some(directory) = &self.directory
            && directory.iter().any(|record| record.is_transformed())
        {
            raise!("found a transformed table, which is not supported yet");
        }
        version2::write(tape, font, self.tape.get_ref(), options)
    }
}

dereference! { File::fonts => [Font] }

#[cfg(test)]
mod tests;

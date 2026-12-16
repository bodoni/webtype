use std::io::Cursor;

use opentype::Parser;
use opentype::truetype::Tag;

use crate::Result;
use crate::version2::{self, Directory};

/// A file in Web Open Font Format.
pub struct File {
    /// The fonts.
    pub fonts: Vec<Parser>,
    /// The font data, which is not compressed.
    pub tape: Cursor<Vec<u8>>,
    /// The table directory. Transformed tables are given on the tape as they are stored, and
    /// the directory tells which ones are such.
    pub directory: Directory,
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
            directory,
        })
    }
}

dereference! { File::fonts => [Parser] }

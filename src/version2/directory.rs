//! The [table directory][1].
//!
//! [1]: https://www.w3.org/TR/WOFF2/#table_dir_format

use opentype::truetype::Tag;
use opentype::truetype::tables::Offsets;

use crate::Result;
use crate::number::v32;
use crate::version2::Header;

const TAG_MASK: u8 = 0b0011_1111;

/// A table directory.
#[derive(Clone, Debug)]
pub struct Table {
    pub records: Vec<Record>,
}

table! {
    @read
    /// A table-directory record.
    #[derive(Copy)]
    pub struct Record {
        flags: u8, // flags

        tag: Option<Tag> |this, tape| { // tag
            if this.is_arbitrary() {
                Ok(Some(tape.take()?))
            } else {
                Ok(None)
            }
        },

        uncompressed_untransformed_size: v32, // origLength

        uncompressed_transformed_size: Option<v32> |this, tape| { // transformLength
            if this.is_transformed() {
                Ok(Some(tape.take()?))
            } else {
                Ok(None)
            }
        },
    }
}

impl crate::value::Write for Record {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        tape.give(&self.flags)?;
        if let Some(tag) = &self.tag {
            tape.give(tag)?;
        }
        tape.give(&self.uncompressed_untransformed_size)?;
        if let Some(size) = &self.uncompressed_transformed_size {
            tape.give(size)?;
        }
        Ok(())
    }
}

graph! { @write Record }

impl Table {
    /// Convert to an offset table.
    pub fn as_offsets(&self, header: &Header) -> Offsets {
        use opentype::truetype::tables::offsets::Record;

        Offsets {
            version: header.flavor,
            record_count: header.table_count,
            records: self
                .iter()
                .scan(0, |offset, record| {
                    let record = Record {
                        tag: record.tag(),
                        offset: *offset,
                        size: record.uncompressed_size() as u32,
                        ..Default::default()
                    };
                    *offset += record.size;
                    Some(record)
                })
                .collect(),
            ..Default::default()
        }
    }

    /// Compress all tables.
    ///
    /// The data should be the tables one after another in the order of the records, as stored,
    /// that is, transformed if the records say so, and without padding. The quality goes from 0,
    /// which is the fastest, to 11, which gives the smallest output.
    pub fn compress(&self, data: &[u8], quality: u32) -> Result<Vec<u8>> {
        use brotli::enc::BrotliEncoderParams;
        use brotli::enc::backward_references::BrotliEncoderMode;

        let size: usize = self.iter().map(|record| record.uncompressed_size()).sum();
        if data.len() != size {
            raise!("found data whose size is at odds with the table directory");
        }
        let parameters = BrotliEncoderParams {
            mode: BrotliEncoderMode::BROTLI_MODE_FONT,
            quality: quality as i32,
            size_hint: size,
            ..Default::default()
        };
        let mut tape = data;
        let mut data = Vec::new();
        brotli::BrotliCompress(&mut tape, &mut data, &parameters)?;
        Ok(data)
    }

    /// Decompress all tables.
    pub fn decompress<T: crate::tape::Read>(&self, mut tape: T, _: &Header) -> Result<Vec<u8>> {
        let size = self.iter().map(|record| record.uncompressed_size()).sum();
        let mut data = Vec::with_capacity(size);
        brotli_decompressor::BrotliDecompress(&mut tape, &mut data)?;
        Ok(data)
    }
}

dereference! { Table::records => [Record] }

impl crate::walue::Read<&Header> for Table {
    fn read<T: crate::tape::Read>(tape: &mut T, header: &Header) -> Result<Self> {
        let records = tape.take_given(header.table_count as usize)?;
        Ok(Table { records })
    }
}

impl crate::walue::Write<&Header> for Table {
    fn write<T: crate::tape::Write>(&self, tape: &mut T, header: &Header) -> Result<()> {
        if self.records.len() != header.table_count as usize {
            raise!("found a table directory that is at odds with the file header");
        }
        tape.give(self.records.as_slice())
    }
}

impl Record {
    /// Create an instance.
    ///
    /// The transformed size should be given if and only if the transformation version stands for
    /// a transformation, which is any version but 3 for `glyf` and `loca` and any version but 0
    /// for the other tables.
    pub fn new(
        tag: Tag,
        transformation: u8,
        uncompressed_untransformed_size: u32,
        uncompressed_transformed_size: Option<u32>,
    ) -> Result<Self> {
        if transformation > 3 {
            raise!("found an unknown transformation version");
        }
        let (index, tag) = match TAGS.iter().position(|value| **value == tag.0) {
            Some(index) => (index as u8, None),
            _ => (TAG_MASK, Some(tag)),
        };
        let record = Self {
            flags: transformation << 6 | index,
            tag,
            uncompressed_untransformed_size: v32(uncompressed_untransformed_size),
            uncompressed_transformed_size: uncompressed_transformed_size.map(v32),
        };
        if record.is_transformed() != record.uncompressed_transformed_size.is_some() {
            raise!("found a transformed size that is at odds with the transformation version");
        }
        Ok(record)
    }

    /// Check if the table is transformed.
    #[inline]
    pub fn is_transformed(&self) -> bool {
        match &self.tag().0 {
            b"glyf" | b"loca" => self.transformation() != 3,
            _ => self.transformation() != 0,
        }
    }

    /// Return the tag of the table.
    pub fn tag(&self) -> Tag {
        self.tag
            .unwrap_or_else(|| Tag(*TAGS[(self.flags & TAG_MASK) as usize]))
    }

    /// Return the transformation version.
    #[inline]
    pub fn transformation(&self) -> u8 {
        self.flags.wrapping_shr(6)
    }

    /// Return the size of the uncompressed data.
    pub fn uncompressed_size(&self) -> usize {
        self.uncompressed_transformed_size
            .unwrap_or(self.uncompressed_untransformed_size)
            .0 as usize
    }

    #[inline]
    fn is_arbitrary(&self) -> bool {
        self.flags & TAG_MASK == TAG_MASK
    }
}

const TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use opentype::truetype::Tag;

    use super::Record;
    use crate::value::{Read, Write};

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn is_transformed() {
        macro_rules! test(
            ($input:expr, $tag:expr, $transformed:expr, $size:expr, $position:expr) => (
                let mut tape = Cursor::new($input);
                let record = ok!(Record::read(&mut tape));
                assert_eq!(&record.tag().0, $tag);
                assert_eq!(record.is_transformed(), $transformed);
                assert_eq!(record.uncompressed_size(), $size);
                assert_eq!(tape.position(), $position);
            );
        );

        test!(&[0b0000_1010, 1, 2], b"glyf", true, 2, 3);
        test!(&[0b1100_1010, 1, 2], b"glyf", false, 1, 2);
        test!(&[0b0000_1011, 1, 2], b"loca", true, 2, 3);
        test!(&[0b1100_1011, 1, 2], b"loca", false, 1, 2);
        test!(&[0b0000_0011, 1, 2], b"hmtx", false, 1, 2);
        test!(&[0b0100_0011, 1, 2], b"hmtx", true, 2, 3);
        test!(&[0b0000_0001, 1, 2], b"head", false, 1, 2);
    }

    #[test]
    fn new() {
        assert!(Record::new(Tag(*b"head"), 4, 1, None).is_err());
        assert!(Record::new(Tag(*b"head"), 0, 1, Some(2)).is_err());
        assert!(Record::new(Tag(*b"hmtx"), 1, 1, None).is_err());
        assert!(Record::new(Tag(*b"glyf"), 0, 1, None).is_err());
        assert!(Record::new(Tag(*b"glyf"), 3, 1, Some(2)).is_err());
    }

    #[test]
    fn write() {
        macro_rules! test(
            ($tag:expr, $transformation:expr, $one:expr, $other:expr, $output:expr) => (
                let record = ok!(Record::new(Tag(*$tag), $transformation, $one, $other));
                let data = ok!(record.to_bytes());
                assert_eq!(data, $output);
                let mut tape = Cursor::new(&data);
                let other = ok!(Record::read(&mut tape));
                assert_eq!(tape.position(), data.len() as u64);
                assert_eq!(other.tag(), record.tag());
                assert_eq!(other.transformation(), record.transformation());
                assert_eq!(other.is_transformed(), record.is_transformed());
                assert_eq!(other.uncompressed_size(), record.uncompressed_size());
            );
        );

        test!(b"cmap", 0, 1, None, &[0b0000_0000, 1]);
        test!(b"Sill", 0, 128, None, &[0b0011_1110, 0x81, 0]);
        test!(b"glyf", 3, 1, None, &[0b1100_1010, 1]);
        test!(b"glyf", 0, 1, Some(2), &[0b0000_1010, 1, 2]);
        test!(b"loca", 3, 1, None, &[0b1100_1011, 1]);
        test!(b"hmtx", 1, 1, Some(2), &[0b0100_0011, 1, 2]);
        test!(
            b"abcd",
            0,
            1,
            None,
            &[0b0011_1111, b'a', b'b', b'c', b'd', 1]
        );
        test!(
            b"abcd",
            2,
            1,
            Some(2),
            &[0b1011_1111, b'a', b'b', b'c', b'd', 1, 2]
        );
    }
}

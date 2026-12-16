#[macro_use]
mod support;

use std::io::Cursor;

use webtype::File;
use webtype::opentype::Builder;
use webtype::opentype::truetype::Tag;
use webtype::value::Read;
use webtype::version2::{Header, Options, write};

mod noto_naskh_arabic {
    use super::*;

    #[test]
    fn read() {
        let file = ok!(File::read(&mut setup!(NotoNaskhArabic)));
        let tags = file
            .directory
            .iter()
            .filter(|record| record.is_transformed())
            .map(|record| record.tag())
            .collect::<Vec<_>>();
        assert_eq!(tags, &[Tag(*b"glyf"), Tag(*b"loca")]);
    }
}

mod noto_naskh_arabic_uncompressed {
    use super::*;

    #[test]
    fn write() {
        let builder = ok!(Builder::read(&mut setup!(NotoNaskhArabicUncompressed)));
        let mut data = vec![];
        ok!(super::write(&mut data, &builder, &Options::default()));

        let header = ok!(Header::read(&mut Cursor::new(&data)));
        assert_eq!(header.size as usize, data.len());
        assert_eq!(data.len() % 4, 0);
        assert_eq!(header.flavor, 0x00010000);
        assert_eq!(header.table_count, 17);
        assert_eq!(header.uncompressed_data_size, 253_268);

        let file = ok!(File::read(&mut Cursor::new(&data)));
        assert!(file.directory.iter().all(|record| !record.is_transformed()));
        // The tables are in the order of the font.
        assert_eq!(
            file.directory
                .iter()
                .map(|record| record.tag())
                .collect::<Vec<_>>(),
            builder
                .tables
                .iter()
                .map(|(tag, _)| *tag)
                .collect::<Vec<_>>(),
        );
        let mut tape = file.tape.clone();
        compare(&builder, &ok!(file[0].builder(&mut tape)), false);

        let data = ok!(woff::version2::decompress(&data));
        compare(&builder, &ok!(Builder::read(&mut Cursor::new(data))), true);
    }

    fn compare(one: &Builder, other: &Builder, independent: bool) {
        assert_eq!(one.version, other.version);
        assert_eq!(one.tables.len(), other.tables.len());
        for (tag, one) in one.tables.iter() {
            let mut one = one.clone();
            let mut other = ok!(other.get(&tag.0)).to_vec();
            if tag == b"head" {
                one[16] |= 0b0000_1000;
                if independent {
                    // The checksum of the font is recomputed.
                    one[8..12].fill(0);
                    other[8..12].fill(0);
                }
            }
            assert!(one == other, "{tag:?}");
        }
    }
}

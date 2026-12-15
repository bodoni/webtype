#[macro_use]
mod support;

use std::io::Cursor;

use webtype::File;
use webtype::opentype::Font;
use webtype::opentype::truetype::Tag;
use webtype::value::Read;
use webtype::version2::{Header, Options};

mod noto_naskh_arabic {
    use super::*;

    #[test]
    fn read() {
        let file = ok!(File::read(&mut setup!(NotoNaskhArabic)));
        let directory = ok!(file.directory.as_ref());
        let tags = directory
            .iter()
            .filter(|record| record.is_transformed())
            .map(|record| record.tag())
            .collect::<Vec<_>>();
        assert_eq!(tags, &[Tag(*b"glyf"), Tag(*b"loca")]);
    }

    #[test]
    fn write() {
        let file = ok!(File::read(&mut setup!(NotoNaskhArabic)));
        assert!(file.write(&mut vec![], &Options::default()).is_err());
    }
}

mod noto_naskh_arabic_uncompressed {
    use std::io::Read as _;

    use super::*;

    #[test]
    fn write() {
        let mut data = vec![];
        ok!(setup!(NotoNaskhArabicUncompressed).read_to_end(&mut data));
        let mut tape = Cursor::new(data);
        let font = ok!(Font::read(&mut tape));
        let file = File {
            fonts: vec![font],
            tape,
            directory: None,
        };
        let mut data = vec![];
        ok!(file.write(&mut data, &Options::default()));

        let header = ok!(Header::read(&mut Cursor::new(&data)));
        assert_eq!(header.size as usize, data.len());
        assert_eq!(data.len() % 4, 0);
        assert_eq!(header.flavor, 0x00010000);
        assert_eq!(header.table_count, 17);
        assert_eq!(header.uncompressed_data_size, 253_268);

        let other = ok!(File::read(&mut Cursor::new(&data)));
        let directory = ok!(other.directory.as_ref());
        assert!(directory.iter().all(|record| !record.is_transformed()));
        // The tables are in the order of the font.
        assert_eq!(
            directory
                .iter()
                .map(|record| record.tag())
                .collect::<Vec<_>>(),
            file[0]
                .offsets
                .records
                .iter()
                .map(|record| record.tag)
                .collect::<Vec<_>>(),
        );
        compare(&file, &other, false);

        let mut tape = Cursor::new(ok!(woff::version2::decompress(&data)));
        let font = ok!(Font::read(&mut tape));
        let other = File {
            fonts: vec![font],
            tape,
            directory: None,
        };
        compare(&file, &other, true);
    }

    fn compare(one: &File, other: &File, independent: bool) {
        assert_eq!(one[0].offsets.version, other[0].offsets.version);
        assert_eq!(one[0].offsets.records.len(), other[0].offsets.records.len(),);
        for record in one[0].offsets.records.iter() {
            let mut one = table(one, record.tag).to_vec();
            let mut other = table(other, record.tag).to_vec();
            if &record.tag.0 == b"head" {
                one[16] |= 0b0000_1000;
                if independent {
                    // The checksum of the font is recomputed.
                    one[8..12].fill(0);
                    other[8..12].fill(0);
                }
            }
            assert_eq!(one, other, "{:?}", record.tag);
        }
    }
}

fn table(file: &File, tag: Tag) -> &[u8] {
    let record = ok!(file[0]
        .offsets
        .records
        .iter()
        .find(|record| record.tag == tag));
    let start = record.offset as usize;
    &file.tape.get_ref()[start..start + record.size as usize]
}

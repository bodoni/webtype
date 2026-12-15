#[macro_use]
mod support;

use std::io::Cursor;

use webtype::File;
use webtype::opentype::Font;
use webtype::opentype::truetype::Tag;
use webtype::opentype::truetype::tables::Offsets;
use webtype::opentype::truetype::tables::offsets::Record;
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

#[test]
fn write() {
    let tables: &[(&[u8; 4], &[u8])] = &[
        (b"DSIG", &[1; 5]),
        (b"abcd", &[2; 3]),
        (b"loca", &[3; 6]),
        (
            b"head",
            &[
                0, 0, 0, 0, 0, 2, 0x80, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 4,
            ],
        ),
        (b"glyf", &[5; 7]),
        (b"name", &[]),
        (b"post", &[6; 200]),
    ];
    let mut data = vec![];
    let mut records = vec![];
    for (tag, table) in tables {
        // The tables are neither aligned nor adjacent.
        data.push(0xff);
        records.push(Record {
            tag: Tag(**tag),
            offset: data.len() as u32,
            size: table.len() as u32,
            ..Default::default()
        });
        data.extend_from_slice(table);
    }
    let file = File {
        fonts: vec![Font {
            offsets: Offsets {
                version: 0x4F54544F,
                record_count: records.len() as u16,
                records,
                ..Default::default()
            },
        }],
        tape: Cursor::new(data),
        directory: None,
    };

    for quality in [0, 11] {
        let mut data = vec![];
        ok!(file.write(&mut data, &Options { quality }));

        let header = ok!(Header::read(&mut Cursor::new(&data)));
        assert_eq!(header.size as usize, data.len());
        assert_eq!(data.len() % 4, 0);
        assert_eq!(header.flavor, 0x4F54544F);
        assert_eq!(header.table_count, 6);
        assert_eq!(
            header.uncompressed_data_size,
            12 + 16 * 6 + 4 + 20 + 8 + 8 + 200
        );
        assert_eq!(header.major_version, 2);
        assert_eq!(header.minor_version, 0x8000);
        assert_eq!(header.metadata_offset, 0);
        assert_eq!(header.private_data_offset, 0);

        let other = ok!(File::read(&mut Cursor::new(&data)));
        let directory = ok!(other.directory.as_ref());
        let tags = directory
            .iter()
            .map(|record| (record.tag().0, record.transformation()))
            .collect::<Vec<_>>();
        assert_eq!(
            tags,
            &[
                (*b"abcd", 0),
                (*b"head", 0),
                (*b"glyf", 3),
                (*b"loca", 3),
                (*b"name", 0),
                (*b"post", 0),
            ],
        );
        for record in other[0].offsets.records.iter() {
            let mut one = table(&file, record.tag).to_vec();
            if &record.tag.0 == b"head" {
                assert_eq!(one[16], 0x01);
                one[16] = 0x09;
            }
            assert_eq!(one, table(&other, record.tag), "{:?}", record.tag);
        }
    }
}

#[test]
fn write_failure() {
    let font = |size| Font {
        offsets: Offsets {
            version: 0x00010000,
            record_count: 1,
            records: vec![Record {
                tag: Tag(*b"head"),
                offset: 0,
                size,
                ..Default::default()
            }],
            ..Default::default()
        },
    };
    let file = |fonts, count| File {
        fonts,
        tape: Cursor::new(vec![0; count]),
        directory: None,
    };
    let write = |file: File| file.write(&mut vec![], &Options::default());

    assert!(write(file(vec![font(18)], 18)).is_ok());
    assert!(write(file(vec![font(18)], 17)).is_err());
    assert!(write(file(vec![font(17)], 17)).is_err());
    assert!(write(file(vec![], 18)).is_err());
    assert!(write(file(vec![font(18), font(18)], 18)).is_err());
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

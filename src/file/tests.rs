use std::io::Cursor;

use opentype::Font;
use opentype::truetype::Tag;
use opentype::truetype::tables::Offsets;
use opentype::truetype::tables::offsets::Record;

use super::File;
use crate::value::Read;
use crate::version2::{Header, Options};

macro_rules! ok(($result:expr) => ($result.unwrap()));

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

use std::io::Cursor;

use opentype::Builder;
use opentype::truetype::Tag;

use super::{Header, Options, write};
use crate::File;
use crate::value::Read;

macro_rules! ok(($result:expr) => ($result.unwrap()));

#[test]
fn write_tables() {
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
    let mut builder = Builder::new(Tag(*b"OTTO"));
    for (tag, table) in tables {
        builder.insert(tag, table.to_vec());
    }

    for quality in [0, 11] {
        let mut data = vec![];
        ok!(write(&mut data, &builder, &Options { quality }));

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

        let file = ok!(File::read(&mut Cursor::new(&data)));
        let tags = file
            .directory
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
        for record in file[0].offsets.records.iter() {
            let mut one = ok!(builder.get(&record.tag.0)).to_vec();
            if &record.tag.0 == b"head" {
                assert_eq!(one[16], 0x01);
                one[16] = 0x09;
            }
            let start = record.offset as usize;
            let other = &file.tape.get_ref()[start..start + record.size as usize];
            assert_eq!(one, other, "{:?}", record.tag);
        }
    }
}

#[test]
fn write_failure() {
    let write = |size| {
        let mut builder = Builder::new(Tag([0, 1, 0, 0]));
        builder.insert(b"head", vec![0; size]);
        write(&mut vec![], &builder, &Options::default())
    };
    assert!(write(18).is_ok());
    assert!(write(17).is_err());
}

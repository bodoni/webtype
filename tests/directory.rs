#[macro_use]
mod support;

mod noto_naskh_arabic {
    use std::io::Cursor;

    use webtype::opentype::Parser;
    use webtype::opentype::truetype::tables::FontHeader;
    use webtype::value::Read as ValueRead;
    use webtype::version2::{Directory, Header};
    use webtype::walue::Read as WalueRead;
    use webtype::walue::Write as WalueWrite;

    #[test]
    fn read() {
        let mut tape = setup!(NotoNaskhArabic);
        let header = ok!(Header::read(&mut tape));
        let table = ok!(Directory::read(&mut tape, &header));
        let tags = table
            .records
            .iter()
            .map(|record| record.tag())
            .collect::<Vec<_>>();
        let tags = tags.iter().map(|tag| ok!(tag.as_str())).collect::<Vec<_>>();
        assert_eq!(
            tags,
            &[
                "GDEF", "GPOS", "GSUB", "OS/2", "cmap", "cvt ", "fpgm", "gasp", "glyf", "loca",
                "head", "hhea", "hmtx", "maxp", "name", "post", "prep",
            ],
        );
        assert!(
            table
                .records
                .iter()
                .all(|record| record.transformation() == 0),
        );
    }

    #[test]
    fn decompress() {
        let mut tape = setup!(NotoNaskhArabic);
        let header = ok!(Header::read(&mut tape));
        let table = ok!(Directory::read(&mut tape, &header));
        let data = ok!(table.decompress(&mut tape, &header));
        let mut tape = Cursor::new(&data);
        let font = Parser {
            offsets: table.as_offsets(&header),
        };
        let table = ok!(ok!(font.take::<_, FontHeader>(&mut tape)));
        assert_eq!(table.major_version, 1);
        assert_eq!(table.minor_version, 0);
    }

    #[test]
    fn compress() {
        let mut tape = setup!(NotoNaskhArabic);
        let header = ok!(Header::read(&mut tape));
        let table = ok!(Directory::read(&mut tape, &header));
        let data = ok!(table.decompress(&mut tape, &header));
        for quality in [0, 5, 11] {
            let compressed = ok!(table.compress(&data, quality));
            assert!(compressed.len() < data.len());
            assert_eq!(
                ok!(table.decompress(Cursor::new(&compressed), &header)),
                data
            );
        }
        assert!(table.compress(&data[1..], 11).is_err());
    }

    #[test]
    fn write() {
        use std::io::{Read, Seek, SeekFrom};

        let mut tape = setup!(NotoNaskhArabic);
        let mut header = ok!(Header::read(&mut tape));
        let start = ok!(tape.stream_position());
        let table = ok!(Directory::read(&mut tape, &header));
        let end = ok!(tape.stream_position());
        let mut data = vec![0; (end - start) as usize];
        ok!(tape.seek(SeekFrom::Start(start)));
        ok!(tape.read_exact(&mut data));
        assert_eq!(ok!(table.to_bytes(&header)), data);
        header.table_count += 1;
        assert!(table.to_bytes(&header).is_err());
    }
}

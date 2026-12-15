use crate::Result;

/// A four-byte unsigned integer with a variable-length encoding.
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, Default)]
pub struct v32(pub u32);

impl crate::value::Read for v32 {
    #[inline]
    fn read<T: crate::tape::Read>(tape: &mut T) -> Result<Self> {
        Ok(v32(parse(tape)?))
    }
}

impl crate::value::Write for v32 {
    fn write<T: crate::tape::Write>(&self, tape: &mut T) -> Result<()> {
        let count = match self.0 {
            0..=0x7f => 1,
            0x80..=0x3fff => 2,
            0x4000..=0x1fffff => 3,
            0x200000..=0xfffffff => 4,
            _ => 5,
        };
        let mut buffer = [0u8; 5];
        for (i, byte) in buffer[..count].iter_mut().enumerate() {
            *byte = (self.0 >> (7 * (count - 1 - i))) as u8 & 0x7f;
            if i + 1 < count {
                *byte |= 0x80;
            }
        }
        tape.give_bytes(&buffer[..count])
    }
}

graph! { v32 }

fn parse<T: crate::tape::Read>(tape: &mut T) -> Result<u32> {
    let mut value: u32 = 0;
    for i in 0..5 {
        let byte: u32 = tape.take::<u8>()? as _;
        if i == 0 && byte == 0x80 {
            break;
        }
        if value & 0xfe000000 > 0 {
            break;
        }
        value = (value << 7) | (byte & 0x7f);
        if (byte & 0x80) == 0 {
            return Ok(value);
        }
    }
    error!("found a malformed number")
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::v32;
    use crate::value::Write;

    macro_rules! ok(($result:expr) => ($result.unwrap()));

    #[test]
    fn parse_failure() {
        let mut tape = Cursor::new(&[0x80, 0x3f]);
        assert!(super::parse(&mut tape).is_err());
    }

    #[test]
    fn parse_success() {
        macro_rules! test(
            ($input:expr, $output:expr) => (
                let mut tape = Cursor::new($input);
                assert_eq!(ok!(super::parse(&mut tape)), $output);
            );
        );

        test!(&[0], 0);
        test!(&[0x3f], 63);
        test!(&[0x81, 0], 128);
        test!(&[0x8f, 0xff, 0xff, 0xff, 0x7f], 4294967295);
    }

    #[test]
    fn write() {
        macro_rules! test(
            ($input:expr, $output:expr) => (
                let data = ok!(v32($input).to_bytes());
                assert_eq!(data, $output);
                let mut tape = Cursor::new(&data);
                assert_eq!(ok!(super::parse(&mut tape)), $input);
            );
        );

        test!(0, &[0]);
        test!(0x7f, &[0x7f]);
        test!(0x80, &[0x81, 0]);
        test!(0x3fff, &[0xff, 0x7f]);
        test!(0x4000, &[0x81, 0x80, 0]);
        test!(0x1fffff, &[0xff, 0xff, 0x7f]);
        test!(0x200000, &[0x81, 0x80, 0x80, 0]);
        test!(0xfffffff, &[0xff, 0xff, 0xff, 0x7f]);
        test!(0x10000000, &[0x81, 0x80, 0x80, 0x80, 0]);
        test!(0xffffffff, &[0x8f, 0xff, 0xff, 0xff, 0x7f]);
    }
}

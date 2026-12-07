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

graph! { @read v32 }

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
}

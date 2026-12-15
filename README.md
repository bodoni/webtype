# WebType [![Package][package-img]][package-url] [![Documentation][documentation-img]][documentation-url] [![Build][build-img]][build-url]

The package provides a builder and parser of fonts in Web Open Font Format. It
might be helpful to have a look at a higher-level abstraction called
[`font`][font], which internally relies on this package.

## Example

The following shows how a compressed font can be read:

```rust
use webtype::opentype::truetype::tables::FontHeader;
use webtype::File;

macro_rules! ok(($result:expr) => ($result.unwrap()));

let path = "NotoNaskhArabic-Regular.woff2";
let mut tape = ok!(std::fs::File::open(path));
let File { mut fonts, mut tape, .. } = ok!(File::read(&mut tape));

let font_header = ok!(ok!(fonts[0].take::<_, FontHeader>(&mut tape)));
assert_eq!(font_header.units_per_em, 2048);
```

The following shows how a non-compressed font can be written:

```rust
use std::io::Cursor;

use webtype::opentype::Font;
use webtype::version2::Options;
use webtype::File;

macro_rules! ok(($result:expr) => ($result.unwrap()));

let path = "NotoNaskhArabic-Regular.ttf";
let mut tape = Cursor::new(ok!(std::fs::read(path)));
let font = ok!(Font::read(&mut tape));
let file = File { fonts: vec![font], tape, directory: None };

let path = "NotoNaskhArabic-Regular.woff2";
let mut tape = ok!(std::fs::File::create(path));
ok!(file.write(&mut tape, &Options::default()));
```

## Limitations

The transformations of the `glyf`, `loca`, and `hmtx` tables are not implemented
yet. When reading, transformed tables are given as they are stored, and the
table directory tells which ones are such. When writing, all tables are stored
without transformations, which is valid but gives larger files than those of an
encoder applying the transformations, and a file that has been read with
transformed tables cannot be written.

## Contribution

Your contribution is highly appreciated. Do not hesitate to open an issue or a
pull request. Note that any contribution submitted for inclusion in the project
will be licensed according to the terms given in [LICENSE.md](LICENSE.md).

[font]: https://github.com/bodoni/font

[build-img]: https://github.com/bodoni/webtype/workflows/build/badge.svg
[build-url]: https://github.com/bodoni/webtype/actions/workflows/build.yml
[documentation-img]: https://docs.rs/webtype/badge.svg
[documentation-url]: https://docs.rs/webtype
[package-img]: https://img.shields.io/crates/v/webtype.svg
[package-url]: https://crates.io/crates/webtype

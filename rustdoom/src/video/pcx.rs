//! The files of screen shots, after `WritePCXfile` in `m_misc.c`.

/// Two bits that mark a byte as a count in the picture's data.
const RUN: u8 = 0xc0;

/// A PCX file of a picture of `width` by `height` numbers of colours,
/// in rows, and its palette of 256 colours.
///
/// # Panics
///
/// If the picture is not of that size, or is wider or higher than the
/// format's 16 bits can tell.
pub fn pcx_file(data: &[u8], width: usize, height: usize, palette: &[u8; 768]) -> Vec<u8> {
    assert_eq!(data.len(), width * height);
    let short = |value: usize| {
        u16::try_from(value)
            .expect("a picture PCX can hold")
            .to_le_bytes()
    };

    let mut pcx = Vec::with_capacity(128 + 2 * data.len() + 1 + palette.len());
    // PCX id, 256 color, encoded, 256 color
    pcx.extend([0x0a, 5, 1, 8]);
    for value in [0, 0, width - 1, height - 1, width, height] {
        pcx.extend(short(value));
    }
    // a palette of 16 colors, and a byte kept free
    pcx.extend([0; 48 + 1]);
    // chunky image
    pcx.push(1);
    pcx.extend(short(width));
    // not a grey scale
    pcx.extend(short(2));
    pcx.resize(128, 0);

    // pack the image: a byte that looks like a count is a run of one
    for &pixel in data {
        if pixel & RUN == RUN {
            pcx.push(RUN | 1);
        }
        pcx.push(pixel);
    }

    // palette ID byte
    pcx.push(0x0c);
    pcx.extend(palette);
    pcx
}

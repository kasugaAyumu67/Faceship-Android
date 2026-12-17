//! TPL texture files, used by the game's 2D layouts (`timg/*.tpl` inside layout archives).

use super::{Image, be, gxtex};

const MAGIC: u32 = 0x0020_AF30;
const MAX_IMAGES: usize = 256;

pub fn is_tpl(data: &[u8]) -> bool {
    be::u32(data, 0) == Some(MAGIC)
}

/// Decodes every picture in the file (largest mip level only). Pictures that cannot be decoded
/// are skipped.
pub fn decode(data: &[u8], name: &str) -> Vec<Image> {
    let mut out = Vec::new();
    let Some(count) = be::u32(data, 4).map(|c| c as usize) else {
        return out;
    };
    let Some(table) = be::u32(data, 8).map(|t| t as usize) else {
        return out;
    };
    if !is_tpl(data) || count > MAX_IMAGES {
        return out;
    }
    for i in 0..count {
        if let Some(mut image) = decode_one(data, table + i * 8) {
            image.name = if count == 1 {
                name.to_string()
            } else {
                format!("{name}#{i}")
            };
            out.push(image);
        }
    }
    out
}

/// The key the HD texture pack knows the file's first picture by (`sb4_hd::texture_key`): the
/// key the game's renderer computes for the same bytes when the game uploads them. `None` for
/// a paletted picture, which has none.
pub fn key(data: &[u8]) -> Option<u64> {
    if !is_tpl(data) || be::u32(data, 4)? == 0 {
        return None;
    }
    let header = be::u32(data, be::u32(data, 8)? as usize)? as usize;
    let height = be::u16(data, header)? as u32;
    let width = be::u16(data, header + 2)? as u32;
    let format = be::u32(data, header + 4)?;
    if gxtex::is_indexed(format) {
        return None;
    }
    let pixels = data.get(be::u32(data, header + 8)? as usize..)?;
    let base = pixels.get(..gxtex::encoded_size(format, width, height)?)?;
    Some(sb4_hd::texture_key(format, width, height, base, None))
}

fn decode_one(data: &[u8], entry: usize) -> Option<Image> {
    let header = be::u32(data, entry)? as usize;
    let palette_header = be::u32(data, entry + 4)? as usize;
    let height = be::u16(data, header)? as u32;
    let width = be::u16(data, header + 2)? as u32;
    let format = be::u32(data, header + 4)?;
    let pixels = data.get(be::u32(data, header + 8)? as usize..)?;

    let palette = if gxtex::is_indexed(format) && palette_header != 0 {
        let count = be::u16(data, palette_header)? as usize;
        let tlut_format = be::u32(data, palette_header + 4)?;
        let tlut = data.get(be::u32(data, palette_header + 8)? as usize..)?;
        Some(gxtex::decode_palette(tlut_format, tlut, count)?)
    } else {
        None
    };

    let rgba = gxtex::decode(format, width, height, pixels, palette.as_deref())?;
    Some(Image {
        name: String::new(),
        width,
        height,
        rgba,
        format,
        hd: Image::hd_copy(format, width, height, pixels),
    })
}

#[cfg(test)]
mod tests {
    use super::super::encode::{TextureSpec, tpl_build};
    use super::*;

    fn checker(w: u32, h: u32, a: [u8; 4], b: [u8; 4]) -> Vec<u8> {
        let mut out = Vec::new();
        for y in 0..h {
            for x in 0..w {
                out.extend_from_slice(if (x / 2 + y / 2) % 2 == 0 { &a } else { &b });
            }
        }
        out
    }

    #[test]
    fn decodes_every_picture() {
        let red = checker(12, 6, [255, 0, 0, 255], [0, 0, 0, 0]);
        let grey = checker(8, 8, [255, 255, 255, 255], [0, 0, 0, 0]);
        let file = tpl_build(&[
            TextureSpec {
                name: "a",
                width: 12,
                height: 6,
                format: gxtex::RGBA8,
                rgba: &red,
            },
            TextureSpec {
                name: "b",
                width: 8,
                height: 8,
                format: gxtex::I4,
                rgba: &grey,
            },
        ]);
        assert!(is_tpl(&file));
        let images = decode(&file, "Logo.tpl");
        assert_eq!(images.len(), 2);
        assert_eq!(images[0].name, "Logo.tpl#0");
        assert_eq!((images[0].width, images[0].height), (12, 6));
        assert_eq!(images[0].rgba, red);
        assert_eq!(images[1].format, gxtex::I4);
        assert_eq!(images[1].rgba, grey);
        assert!((images[1].coverage() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn single_picture_keeps_the_plain_name() {
        let px = checker(4, 4, [1, 2, 3, 255], [4, 5, 6, 255]);
        let file = tpl_build(&[TextureSpec {
            name: "a",
            width: 4,
            height: 4,
            format: gxtex::RGBA8,
            rgba: &px,
        }]);
        assert_eq!(decode(&file, "Star.tpl")[0].name, "Star.tpl");
    }

    #[test]
    fn broken_files_give_no_pictures() {
        assert!(decode(&[], "x").is_empty());
        assert!(decode(&[0; 64], "x").is_empty());
        let px = checker(4, 4, [1, 2, 3, 255], [4, 5, 6, 255]);
        let file = tpl_build(&[TextureSpec {
            name: "a",
            width: 4,
            height: 4,
            format: gxtex::RGBA8,
            rgba: &px,
        }]);
        for cut in 0..file.len() {
            let _ = decode(&file[..cut], "x");
        }
        assert!(decode(&file[..file.len() - 1], "x").is_empty());
    }
}

//! Local opaque RGB8 artwork. No paths or image data come from Wayland.
use super::Result;
use png::{BitDepth, ColorType, DecodeOptions, Decoder, Limits};
use rustix::fs::OFlags;
use std::{
    fs::{File, Metadata},
    io::{Cursor, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};
use workspace_shell::SURFACE_DESKTOP;

const FILE: &str = "pixel-horizon-steel-blue.png";
const MAX_FILE: u64 = 4 << 20;
const GRAPHITE: [u8; 4] = (0xff000000 | SURFACE_DESKTOP.dark).to_le_bytes();

pub struct Image {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

fn location(exe: &Path) -> Result<(PathBuf, u32)> {
    if exe == Path::new("/usr/lib/ubuntu-server-workspace/workspace-shell") {
        return Ok(("/usr/share/ubuntu-server-workspace".into(), 0));
    }
    let dir = exe.parent().ok_or("Missing shell directory")?;
    let root = if dir.ends_with("target/debug") || dir.ends_with("target/release") {
        dir.ancestors().nth(2).ok_or("Missing project root")?
    } else {
        dir
    };
    Ok((root.join("assets"), exe.metadata()?.uid()))
}

pub fn load() -> Result<Image> {
    let (assets, owner) = location(&std::env::current_exe()?)?;
    read(&assets, owner)
}

fn read(assets: &Path, owner: u32) -> Result<Image> {
    let trusted = |m: &Metadata| (m.uid() == owner || m.uid() == 0) && m.mode() & 0o022 == 0;
    let dir = assets.join("wallpapers");
    for path in [assets, &dir] {
        let m = path.symlink_metadata()?;
        if !m.is_dir() || !trusted(&m) {
            return Err("Untrusted artwork directory".into());
        }
    }
    let file = File::options()
        .read(true)
        .custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY).bits() as i32)
        .open(dir.join(FILE))?;
    let m = file.metadata()?;
    if !m.is_file() || !trusted(&m) || !(1..=MAX_FILE).contains(&m.len()) {
        return Err("Invalid artwork file".into());
    }
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(m.len() as usize + 1)?;
    file.take(m.len() + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != m.len() {
        return Err("Artwork changed during read".into());
    }
    decode(&bytes)
}

fn decode(bytes: &[u8]) -> Result<Image> {
    let mut options = DecodeOptions::default();
    options.set_ignore_checksums(false);
    options.set_skip_ancillary_crc_failures(false);
    options.set_ignore_text_chunk(true);
    options.set_ignore_iccp_chunk(true);
    let mut decoder = Decoder::new_with_options(Cursor::new(bytes), options);
    decoder.set_limits(Limits { bytes: 4 << 20 });
    let header = decoder.read_header_info()?;
    let (width, height) = (header.width as usize, header.height as usize);
    if !(1..=4096).contains(&width)
        || !(1..=4096).contains(&height)
        || width * height > 4_194_304
        || header.color_type != ColorType::Rgb
        || header.bit_depth != BitDepth::Eight
        || header.interlaced
    {
        return Err("Unsupported wallpaper format or dimensions".into());
    }
    let mut reader = decoder.read_info()?;
    if reader.info().animation_control.is_some() || reader.info().trns.is_some() {
        return Err("Expected static opaque artwork".into());
    }
    let len = width * height * 3;
    let mut rgb = Vec::new();
    rgb.try_reserve_exact(len)?;
    rgb.resize(len, 0);
    reader.next_frame(&mut rgb)?;
    reader.finish()?;
    Ok(Image { width, height, rgb })
}

// Center a uniform scale. Crop at most 5% from either edge, otherwise fit.
// Rounding only at the raster boundary keeps the source pixel grid sharp.
fn scaled_size(image: &Image, width: usize, height: usize) -> (usize, usize) {
    let x = width as f64 / image.width as f64;
    let y = height as f64 / image.height as f64;
    let fit = x.min(y);
    let fill = x.max(y);
    let scale = if fit >= fill * 0.9 { fill } else { fit };
    let scaled = |n: usize| ((n as f64 * scale).round() as usize).max(1);
    (scaled(image.width), scaled(image.height))
}

pub fn paint(canvas: &mut [u8], width: usize, height: usize, image: Option<&Image>) {
    let Some(image) = image else {
        canvas.as_chunks_mut::<4>().0.fill(GRAPHITE);
        return;
    };
    let (w, h) = scaled_size(image, width, height);
    let left = width.saturating_sub(w) / 2;
    let top = height.saturating_sub(h) / 2;
    let sample = |i: usize, scaled: usize, output: usize, source: usize| {
        let cropped = scaled.saturating_sub(output) / 2;
        (2 * (i + cropped) + 1) * source / (2 * scaled)
    };
    let columns: Vec<_> = (0..width.min(w))
        .map(|x| sample(x, w, width, image.width) * 3)
        .collect();
    let pixels = canvas.as_chunks_mut::<4>().0;
    if w < width || h < height {
        pixels.fill(GRAPHITE);
    }
    for (y, row) in pixels.chunks_exact_mut(width).skip(top).take(h).enumerate() {
        let start = sample(y, h, height, image.height) * image.width * 3;
        let source = &image.rgb[start..];
        for (pixel, &i) in row[left..].iter_mut().zip(&columns) {
            *pixel = [source[i + 2], source[i + 1], source[i], 255];
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = include_bytes!("../../../assets/wallpapers/pixel-horizon-steel-blue.png");

    #[test]
    fn validates_through_iend_and_rejects_unsupported_or_oversized_headers() {
        for bytes in [
            &[][..],
            b"bad",
            &PNG[..PNG.len() / 2],
            &PNG[..PNG.len() - 1],
        ] {
            assert!(decode(bytes).is_err());
        }
        let mut corrupt = PNG.to_vec();
        corrupt[PNG.len() - 16] ^= 1;
        assert!(decode(&corrupt).is_err());
        for (width, height, color) in [
            (4097, 1, ColorType::Rgb),
            (2049, 2049, ColorType::Rgb),
            (2, 2, ColorType::Rgba),
        ] {
            let mut bytes = Vec::new();
            let mut encoder = png::Encoder::new(&mut bytes, width, height);
            encoder.set_color(color);
            encoder.write_header().unwrap();
            assert!(
                decode(&bytes)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("Unsupported wallpaper")
            );
        }
    }

    #[test]
    fn nearest_neighbour_preserves_colors_and_fills_exposed_pixels() {
        let image = Image {
            width: 2,
            height: 1,
            rgb: vec![1, 2, 3, 4, 5, 6],
        };
        let mut canvas = [0; 64];
        paint(&mut canvas, 4, 4, Some(&image));
        let pixels = canvas.as_chunks::<4>().0;
        let row = [
            [3, 2, 1, 255],
            [3, 2, 1, 255],
            [6, 5, 4, 255],
            [6, 5, 4, 255],
        ];
        assert_eq!(pixels[..4], [GRAPHITE; 4]);
        assert_eq!(pixels[4..8], row);
        assert_eq!(pixels[8..12], row);
        assert_eq!(pixels[12..], [GRAPHITE; 4]);
        paint(&mut canvas, 4, 4, None);
        assert_eq!(canvas.as_chunks::<4>().0, [[0x20, 0x1b, 0x17, 255]; 16]);
    }

    #[test]
    fn approved_composition_fills_common_displays_and_fits_extremes() {
        let image = decode(PNG).unwrap();
        assert_eq!((image.width, image.height), (1672, 941));
        for (w, h) in [
            (1280, 720),
            (1366, 768),
            (1920, 1080),
            (1920, 1200),
            (2560, 1440),
            (3840, 2160),
            (3440, 1440),
            (1080, 1920),
        ] {
            let (sw, sh) = scaled_size(&image, w, h);
            assert!((sw * image.height).abs_diff(sh * image.width) <= image.width / 2);
            if matches!(w, 3440 | 1080) {
                assert!(sw <= w && sh <= h && (sw == w || sh == h));
            } else {
                assert!(sw >= w && sh >= h && (sw == w || sh == h));
                assert!(w * 10 >= sw * 9 && h * 10 >= sh * 9);
            }
        }
    }

    #[test]
    fn installed_location_never_searches_development_files() {
        assert_eq!(
            location(Path::new(
                "/usr/lib/ubuntu-server-workspace/workspace-shell"
            ))
            .unwrap(),
            (PathBuf::from("/usr/share/ubuntu-server-workspace"), 0)
        );
    }
}

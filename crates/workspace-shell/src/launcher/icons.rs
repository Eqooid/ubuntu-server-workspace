//! Small local PNGs only. Negative lookups share the same transient cache.
use desktop_session::applications::Action;
use std::{
    collections::VecDeque,
    fs::OpenOptions,
    io::{BufReader, Read},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use tiny_skia::{Paint, PathBuilder, Pixmap, PixmapMut, PixmapPaint, Rect, Stroke, Transform};
use workspace_ui::color;

#[derive(Default)]
pub(super) struct Cache {
    pub roots: Vec<PathBuf>,
    images: VecDeque<(String, Option<Pixmap>)>,
}

impl Cache {
    fn image(&mut self, key: &str) -> Option<&Pixmap> {
        if key.is_empty() {
            return None;
        }
        let index = if let Some(i) = self.images.iter().position(|(k, _)| k == key) {
            i
        } else {
            let image = self.lookup(key);
            if self.images.len() == 24 {
                self.images.pop_front();
            }
            self.images.push_back((key.into(), image));
            self.images.len() - 1
        };
        self.images[index].1.as_ref()
    }

    fn lookup(&self, key: &str) -> Option<Pixmap> {
        let path = Path::new(key);
        if path.is_absolute() {
            return decode(path);
        }
        if key.contains('/') || key.len() > 128 || key.starts_with('.') {
            return None;
        }
        let name = format!("{}.png", key.strip_suffix(".png").unwrap_or(key));
        for root in &self.roots {
            for size in [24, 32, 22, 16, 48, 64] {
                let candidate = root.join(format!("icons/hicolor/{size}x{size}/apps/{name}"));
                if candidate.is_file() {
                    return decode(&candidate);
                }
            }
            let candidate = root.join("pixmaps").join(&name);
            if candidate.is_file() {
                return decode(&candidate);
            }
        }
        None
    }

    pub fn draw(&mut self, image: &mut PixmapMut<'_>, app: &super::ResultItem, y: i32, scale: i32) {
        let matrix =
            Transform::from_translate(18., (y - 10) as f32).post_scale(scale as f32, scale as f32);
        if let Some(icon) = self.image(&app.item.icon) {
            let (w, h) = (icon.width() as f32, icon.height() as f32);
            let fit = 20. / w.max(h);
            let t = Transform::from_scale(fit, fit)
                .post_translate((20. - w * fit) / 2., (20. - h * fit) / 2.)
                .post_concat(matrix);
            let paint = PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..Default::default()
            };
            image.draw_pixmap(0, 0, icon.as_ref(), &paint, t, None);
            return;
        }
        let mut path = PathBuilder::new();
        match app.item.action {
            Action::Home => {
                path.move_to(1., 9.);
                path.line_to(10., 2.);
                path.line_to(19., 9.);
                path.move_to(3., 8.);
                path.line_to(3., 18.);
                path.line_to(8., 18.);
                path.line_to(8., 12.);
                path.line_to(12., 12.);
                path.line_to(12., 18.);
                path.line_to(17., 18.);
                path.line_to(17., 8.);
            }
            Action::Terminal => {
                path.push_rect(Rect::from_xywh(1., 3., 18., 14.).unwrap());
                path.move_to(5., 7.);
                path.line_to(8., 10.);
                path.line_to(5., 13.);
                path.move_to(10., 13.);
                path.line_to(15., 13.);
            }
            Action::Desktop(_) => {
                path.push_rect(Rect::from_xywh(2., 3., 16., 14.).unwrap());
                path.move_to(2., 7.);
                path.line_to(18., 7.);
                path.move_to(7., 7.);
                path.line_to(7., 17.);
            }
        }
        outline(image, path, matrix);
    }
}

pub(super) fn outline(image: &mut PixmapMut<'_>, path: PathBuilder, matrix: Transform) {
    let mut paint = Paint::default();
    paint.set_color(color(workspace_shell::ICON_PRIMARY.dark));
    if let Some(path) = path.finish() {
        image.stroke_path(
            &path,
            &paint,
            &Stroke {
                width: 1.6,
                ..Default::default()
            },
            matrix,
            None,
        );
    }
}

fn decode(path: &Path) -> Option<Pixmap> {
    if path.extension()? != "png" || !path.is_file() {
        return None;
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(0o4000 | 0o400000)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > 256 * 1024 {
        return None;
    }
    let mut options = png::DecodeOptions::default();
    options.set_ignore_checksums(false);
    options.set_skip_ancillary_crc_failures(false);
    let mut decoder =
        png::Decoder::new_with_options(BufReader::new(file.take(256 * 1024)), options);
    decoder.set_limits(png::Limits { bytes: 512 * 1024 });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::EXPAND);
    let header = decoder.read_header_info().ok()?;
    if header.width > 128
        || header.height > 128
        || header.bit_depth == png::BitDepth::Sixteen
        || header.interlaced
    {
        return None;
    }
    let mut reader = decoder.read_info().ok()?;
    if reader.info().animation_control.is_some() {
        return None;
    }
    let mut bytes = vec![0; reader.output_buffer_size()?.min(128 * 128 * 4)];
    let frame = reader.next_frame(&mut bytes).ok()?;
    reader.finish().ok()?;
    if frame.bit_depth != png::BitDepth::Eight
        || !matches!(frame.color_type, png::ColorType::Rgb | png::ColorType::Rgba)
    {
        return None;
    }
    let mut icon = Pixmap::new(frame.width, frame.height)?;
    for (src, dst) in bytes
        .chunks_exact(frame.color_type.samples())
        .zip(icon.pixels_mut())
    {
        *dst = tiny_skia::ColorU8::from_rgba(
            src[2],
            src[1],
            src[0],
            src.get(3).copied().unwrap_or(255),
        )
        .premultiply()
    }
    Some(icon)
}
#[test]
fn png_cache_checks_size_format_and_negative_entries() {
    let root = std::env::temp_dir().join(format!("launcher-icons-{}", std::process::id()));
    std::fs::create_dir(&root).unwrap();
    let folder = root.join("icons/hicolor/24x24/apps");
    std::fs::create_dir_all(&folder).unwrap();
    let mut cache = Cache {
        roots: vec![root.clone()],
        ..Default::default()
    };
    let path = folder.join("sample.png");
    let write = |width| {
        let file = std::fs::File::create(&path).unwrap();
        let mut enc = png::Encoder::new(file, width, 12);
        enc.set_color(png::ColorType::Rgba);
        enc.write_header()
            .unwrap()
            .write_image_data(&vec![255; 48 * width as usize])
            .unwrap()
    };
    write(24);
    let image = cache.image("sample").unwrap();
    assert_eq!((image.width(), image.height()), (24, 12));
    assert!(cache.image("../sample").is_none());
    write(129);
    assert!(decode(&path).is_none());
    std::fs::write(&path, b"broken").unwrap();
    assert!(decode(&path).is_none());
    for n in 0..40 {
        assert!(cache.image(&format!("missing-{n}")).is_none())
    }
    assert_eq!(cache.images.len(), 24);
    std::fs::remove_dir_all(root).unwrap()
}

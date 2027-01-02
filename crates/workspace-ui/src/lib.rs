//! Shared, bounded local font outlines for the two native clients.
#![forbid(unsafe_code)]
use skrifa::{
    FontRef, MetadataProvider,
    instance::Size as Em,
    outline::{DrawSettings, OutlinePen},
};
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Transform};
pub struct Fonts {
    pub body: Face,
    pub heading: Face,
    pub mono: Face,
}

// Keep one reusable outline per printable ASCII character. Store in
// logical em units with the vertical axis pointing down, like the canvas.
type Glyph = (f32, Option<tiny_skia::Path>);
pub struct Face {
    glyphs: Vec<Glyph>,
    source: String,
    weight: f32,
    extra: BTreeMap<char, Glyph>,
    bytes: Option<Vec<u8>>,
    baseline: f32,
}

impl Face {
    /// Build an independent transient face only when localized text needs it.
    /// The extra outlines and source bytes leave with the caller.
    pub fn localized(&self) -> Option<Self> {
        let bytes = read_font(&self.source)?;
        Some(Self {
            glyphs: self.glyphs.clone(),
            source: self.source.clone(),
            weight: self.weight,
            baseline: self.baseline,
            extra: BTreeMap::new(),
            bytes: Some(bytes),
        })
    }

    pub fn prepare(&mut self, chars: impl Iterator<Item = char>) {
        let Some(font) = self
            .bytes
            .as_deref()
            .and_then(|data| FontRef::new(data).ok())
        else {
            return;
        };
        let cmap = font.charmap();
        let location = font.axes().location([("wght", self.weight)]);
        let em = Em::new(64.);
        let widths = font.glyph_metrics(em, &location);
        let outlines = font.outline_glyphs();
        for ch in chars.filter(|c| !c.is_ascii()) {
            if self.extra.len() >= 192 {
                break;
            }
            if self.extra.contains_key(&ch) {
                continue;
            }
            let glyph = (|| {
                let id = cmap.map(ch)?;
                let mut pen = Pen(PathBuilder::new());
                outlines
                    .get(id)?
                    .draw(DrawSettings::unhinted(em, &location), &mut pen)
                    .ok()?;
                if pen.0.len() > 512 {
                    return None;
                }
                Some((widths.advance_width(id)?, pen.0.finish()))
            })();
            self.extra
                .insert(ch, glyph.unwrap_or_else(|| self.glyphs[31].clone()));
        }
    }

    fn glyph(&self, ch: char) -> &Glyph {
        if !ch.is_ascii()
            && let Some(value) = self.extra.get(&ch)
        {
            return value;
        }
        &self.glyphs[if (' '..='~').contains(&ch) {
            ch as usize - 32
        } else {
            31
        }]
    }
}

struct Pen(PathBuilder);

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, -y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, -y);
    }
    fn quad_to(&mut self, a: f32, b: f32, x: f32, y: f32) {
        self.0.quad_to(a, -b, x, -y);
    }
    fn curve_to(&mut self, a: f32, b: f32, c: f32, d: f32, x: f32, y: f32) {
        self.0.cubic_to(a, -b, c, -d, x, -y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn read_font(name: &str) -> Option<Vec<u8>> {
    let file = File::open(format!("/usr/share/fonts/{name}")).ok()?;
    let mut bytes = Vec::new();
    const LIMIT: u64 = 4 * 1024 * 1024;
    file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= LIMIT).then_some(bytes)
}

fn load(paths: &[&str], weight: f32) -> Option<Face> {
    paths.iter().find_map(|name| {
        let bytes = read_font(name)?;
        let font = FontRef::new(&bytes).ok()?;
        let cmap = font.charmap();
        let location = font.axes().location([("wght", weight)]);
        let em = Em::new(64.);
        let metrics = font.metrics(em, &location);
        let widths = font.glyph_metrics(em, &location);
        let outlines = font.outline_glyphs();
        let mut glyphs = Vec::with_capacity(95);
        for ch in ' '..='~' {
            let id = cmap.map(ch)?;
            let mut pen = Pen(PathBuilder::new());
            outlines
                .get(id)?
                .draw(DrawSettings::unhinted(em, &location), &mut pen)
                .ok()?;
            if pen.0.len() > 4096 {
                return None;
            }
            let path = pen.0.finish();
            if ch != ' ' && path.is_none() {
                return None;
            }
            glyphs.push((widths.advance_width(id)?, path));
        }
        Some(Face {
            source: (*name).into(),
            weight,
            extra: BTreeMap::new(),
            bytes: None,
            glyphs,
            baseline: (metrics.ascent + metrics.descent) / 2.,
        })
    })
}

impl Fonts {
    pub fn system() -> Option<Self> {
        let variable = "truetype/inter-vf/Inter.var.ttf";
        Some(Self {
            body: load(
                &[
                    variable,
                    "opentype/inter/Inter-Regular.otf",
                    "truetype/inter/Inter-Regular.ttf",
                    "truetype/dejavu/DejaVuSans.ttf",
                    "truetype/liberation2/LiberationSans-Regular.ttf",
                ],
                400.,
            )?,
            heading: load(
                &[
                    variable,
                    "opentype/inter/Inter-SemiBold.otf",
                    "truetype/inter/Inter-SemiBold.ttf",
                    "truetype/dejavu/DejaVuSans-Bold.ttf",
                    "truetype/liberation2/LiberationSans-Bold.ttf",
                ],
                600.,
            )?,
            mono: load(
                &[
                    "truetype/jetbrains-mono/JetBrainsMono-Regular.ttf",
                    "truetype/jetbrainsmono/JetBrainsMono-Regular.ttf",
                    "truetype/dejavu/DejaVuSansMono.ttf",
                    "truetype/liberation2/LiberationMono-Regular.ttf",
                ],
                400.,
            )?,
        })
    }
}

pub fn color(rgb: u32) -> Color {
    Color::from_rgba8(rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, 255)
}

pub struct Text<'a> {
    pub face: &'a Face,
    pub px: i32,
    pub scale: i32,
}

impl Text<'_> {
    pub fn width(&self, label: &str) -> i32 {
        (label.chars().map(|c| self.face.glyph(c).0).sum::<f32>() * self.px as f32 / 64.).ceil()
            as i32
    }
    /// Negative available width anchors the label at the right edge.
    pub fn draw(
        &self,
        image: &mut PixmapMut<'_>,
        label: &str,
        rgb: u32,
        x: i32,
        center: i32,
        available: i32,
    ) {
        let scale = (self.px * self.scale) as f32 / 64.;
        let glyph = |ch| self.face.glyph(ch);
        let advance = |ch| glyph(ch).0 * scale;
        let width = label.chars().map(advance).sum::<f32>();
        let limit = (available.abs() * self.scale) as f32;
        if width > limit && 3. * advance('.') > limit {
            return;
        }
        let mut pen = (x * self.scale) as f32;
        if available < 0 {
            pen -= width.min(limit);
        }
        let end = pen + limit;
        let baseline = ((center * self.scale) as f32 + self.face.baseline * scale).round();
        let mut paint = Paint::default();
        paint.set_color(color(rgb));
        let mut draw = |ch, at: f32| {
            if let Some(path) = &glyph(ch).1 {
                let matrix = Transform::from_scale(scale, scale).post_translate(at, baseline);
                image.fill_path(path, &paint, tiny_skia::FillRule::Winding, matrix, None);
            }
        };
        for ch in label.chars() {
            let step = advance(ch);
            if width > limit && pen + step + 3. * advance('.') > end {
                for _ in 0..3 {
                    draw('.', pen);
                    pen += advance('.');
                }
                break;
            }
            draw(ch, pen);
            pen += step;
        }
    }
}
#[test]
fn missing_font_is_unavailable() {
    assert!(load(&["missing-font"], 400.).is_none());
}

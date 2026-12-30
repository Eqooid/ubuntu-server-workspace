//! Paint opaque BGRA directly into a released wl_shm canvas.
use crate::ui::{Button, Layout, MIN, Rect, Ui};
use skrifa::{
    FontRef, MetadataProvider,
    instance::Size as Em,
    outline::{DrawSettings, OutlinePen},
};
use std::fs::File;
use std::io::Read;
use tiny_skia::{Color, Paint, PathBuilder, PixmapMut, Stroke, Transform};

#[derive(Clone, Copy)]
pub struct Size {
    pub width: i32,
    pub height: i32,
    pub scale: i32,
}

impl Size {
    pub fn checked(w: u32, h: u32, scale: i32) -> Option<Self> {
        if w < MIN.0 || h < MIN.1 || w > 8192 || h > 8192 || !(1..=4).contains(&scale) {
            return None;
        }
        let size = Self {
            width: w as i32,
            height: h as i32,
            scale,
        };
        (size.bytes() <= 32 * 1024 * 1024).then_some(size)
    }
    pub fn pixels(self) -> (i32, i32) {
        (self.width * self.scale, self.height * self.scale)
    }
    pub fn bytes(self) -> usize {
        let (w, h) = self.pixels();
        w as usize * h as usize * 4
    }
    pub fn layout(self, confirm: bool) -> Layout {
        Layout::new(self.width, self.height, confirm)
    }
}

pub struct Fonts {
    body: Face,
    heading: Face,
    mono: Face,
}

// Keep one reusable outline per printable ASCII character. Store in
// logical em units with the vertical axis pointing down, like the canvas.
struct Face {
    glyphs: Vec<(f32, Option<tiny_skia::Path>)>,
    baseline: f32,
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

fn load(paths: &[&str], weight: f32) -> Option<Face> {
    paths.iter().find_map(|name| {
        let file = File::open(format!("/usr/share/fonts/{name}")).ok()?;
        let mut bytes = Vec::new();
        const LIMIT: u64 = 4 * 1024 * 1024;
        file.take(LIMIT + 1).read_to_end(&mut bytes).ok()?;
        if bytes.len() as u64 > LIMIT {
            return None;
        }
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

#[derive(Clone, Copy)]
struct Theme {
    window: u32,
    panel: u32,
    line: u32,
    text: u32,
    secondary: u32,
    accent: u32,
    border: u32,
    danger: u32,
    hover: u32,
    pressed: u32,
}
const DARK: Theme = Theme {
    window: 0x191e23,
    panel: 0x1d2329,
    line: 0x39434d,
    text: 0xe6ebef,
    secondary: 0xb5c0ca,
    accent: 0x91bfe5,
    border: 0x8195a7,
    danger: 0xf59898,
    hover: 0x282f37,
    pressed: 0x303841,
};
const LIGHT: Theme = Theme {
    window: 0xffffff,
    panel: 0xf8fafb,
    line: 0xd4dce3,
    text: 0x202830,
    secondary: 0x435362,
    accent: 0x245c89,
    border: 0x718495,
    danger: 0xa12c34,
    hover: 0xeaf0f4,
    pressed: 0xe1e7ec,
};
const PRIMARY: [u32; 3] = [0x38668c, 0x305a7c, 0x294c68];

fn color(rgb: u32) -> Color {
    Color::from_rgba8(rgb as u8, (rgb >> 8) as u8, (rgb >> 16) as u8, 255)
}

struct Canvas<'a> {
    image: PixmapMut<'a>,
    fonts: &'a Fonts,
    scale: i32,
    theme: Theme,
}

#[derive(Clone, Copy)]
enum Style {
    Title,
    Section,
    Body,
    Mono,
}

impl Canvas<'_> {
    fn fill(&mut self, r: Rect, radius: i32, rgb: u32) {
        let mut paint = Paint::default();
        paint.set_color(color(rgb));
        let (x, y, w, h, d) = (
            r.x as f32,
            r.y as f32,
            r.w as f32,
            r.h as f32,
            radius as f32,
        );
        let matrix = Transform::from_scale(self.scale as f32, self.scale as f32);
        if radius == 0 {
            if let Some(rect) = tiny_skia::Rect::from_xywh(x, y, w, h) {
                self.image.fill_rect(rect, &paint, matrix, None);
            }
            return;
        }
        let mut p = PathBuilder::new();
        p.move_to(x + d, y);
        p.line_to(x + w - d, y);
        p.quad_to(x + w, y, x + w, y + d);
        p.line_to(x + w, y + h - d);
        p.quad_to(x + w, y + h, x + w - d, y + h);
        p.line_to(x + d, y + h);
        p.quad_to(x, y + h, x, y + h - d);
        p.line_to(x, y + d);
        p.quad_to(x, y, x + d, y);
        p.close();
        if let Some(path) = p.finish() {
            self.image
                .fill_path(&path, &paint, tiny_skia::FillRule::Winding, matrix, None);
        }
    }

    fn icon(&mut self, x: i32, y: i32, exit: bool, rgb: u32) {
        let mut p = PathBuilder::new();
        if exit {
            p.move_to(8., 2.);
            p.line_to(2., 2.);
            p.line_to(2., 14.);
            p.line_to(8., 14.);
            p.move_to(6., 8.);
            p.line_to(15., 8.);
            p.move_to(11., 4.);
            p.line_to(15., 8.);
            p.line_to(11., 12.);
        } else {
            p.move_to(2., 3.);
            p.line_to(7., 8.);
            p.line_to(2., 13.);
            p.move_to(8., 13.);
            p.line_to(15., 13.);
        }
        let mut paint = Paint::default();
        paint.set_color(color(rgb));
        let s = self.scale as f32;
        let matrix = Transform::from_translate(x as f32, y as f32).post_scale(s, s);
        let stroke = Stroke {
            width: 1.75,
            ..Stroke::default()
        };
        if let Some(path) = p.finish() {
            self.image.stroke_path(&path, &paint, &stroke, matrix, None);
        }
    }

    // Negative available width anchors the text at its right edge.
    fn text(&mut self, label: &str, style: Style, rgb: u32, x: i32, center: i32, available: i32) {
        let (font, px) = match style {
            Style::Title => (&self.fonts.heading, 16),
            Style::Section => (&self.fonts.heading, 14),
            Style::Body => (&self.fonts.body, 13),
            Style::Mono => (&self.fonts.mono, 13),
        };
        let scale = (px * self.scale) as f32 / 64.;
        let glyph = |ch: char| {
            &font.glyphs[if (' '..='~').contains(&ch) {
                ch as usize - 32
            } else {
                31
            }]
        };
        let advance = |ch| glyph(ch).0 * scale;
        let width = label.chars().map(advance).sum::<f32>();
        let limit = (available.abs() * self.scale) as f32;
        let mut pen = (x * self.scale) as f32;
        if available < 0 {
            pen -= width.min(limit);
        }
        let end = pen + limit;
        let baseline = ((center * self.scale) as f32 + font.baseline * scale).round();
        let mut paint = Paint::default();
        paint.set_color(color(rgb));
        let mut draw = |ch, at: f32| {
            if let Some(path) = &glyph(ch).1 {
                let matrix = Transform::from_scale(scale, scale).post_translate(at, baseline);
                self.image
                    .fill_path(path, &paint, tiny_skia::FillRule::Winding, matrix, None);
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

    fn button(&mut self, r: Rect, button: Button, ui: &Ui) {
        let t = self.theme;
        let exit = button == Button::Exit;
        let index = if ui.pressed(button) {
            2
        } else {
            usize::from(ui.hover == Some(button))
        };
        let (bg, fg) = if exit {
            ([t.panel, t.hover, t.pressed][index], t.danger)
        } else {
            (PRIMARY[index], 0xffffff)
        };
        let expand = |n| Rect {
            x: r.x - n,
            y: r.y - n,
            w: r.w + 2 * n,
            h: r.h + 2 * n,
        };
        if ui.focused && button == ui.focus {
            self.fill(expand(4), 6, t.accent);
            self.fill(expand(2), 5, t.window);
        }
        self.fill(r, 4, if exit { t.border } else { t.accent });
        self.fill(expand(-1), 3, bg);
        let label = if exit {
            "Exit Desktop"
        } else if ui.confirm {
            "Cancel"
        } else {
            "Open Terminal"
        };
        let text_x = if !exit && ui.confirm {
            r.x + 54
        } else {
            self.icon(r.x + 14, r.y + 8, exit, fg);
            r.x + 38
        };
        self.text(label, Style::Body, fg, text_x, r.y + 16, r.w - 42);
    }
}

pub fn draw(data: &mut [u8], size: Size, fonts: &Fonts, ui: &Ui, hostname: &str) -> Option<()> {
    use Style::*;
    let t = if cfg!(feature = "light") { LIGHT } else { DARK };
    let (w, h) = size.pixels();
    let image = PixmapMut::from_bytes(data, w as u32, h as u32)?;
    let mut c = Canvas {
        image,
        fonts,
        scale: size.scale,
        theme: t,
    };
    let l = size.layout(ui.confirm);
    let x = l.left;
    let right = x + l.width;
    let row = |n| l.top + 40 + l.step * n;
    let line = |y| Rect {
        x,
        y,
        w: l.width,
        h: 1,
    };
    c.image.fill(color(t.window));
    c.fill(
        Rect {
            x: 0,
            y: 0,
            w: size.width,
            h: l.top + 48,
        },
        0,
        t.panel,
    );
    c.text(
        "Ubuntu Server Workspace",
        Title,
        t.text,
        x,
        l.top + 24,
        l.width,
    );
    c.fill(line(l.top + 48), 0, t.line);
    let details = |n| row(n) + 8;
    c.text("Host", Body, t.secondary, x, details(1), 76);
    c.text(hostname, Mono, t.text, x + 84, details(1), l.width - 84);
    c.text("Session", Body, t.secondary, x, details(2), 76);
    c.text(
        "Connected to Sway (Wayland)",
        Mono,
        t.text,
        x + 84,
        details(2),
        l.width - 84,
    );
    c.fill(line(row(3) + 8 - l.step / 2), 0, t.line);
    c.text(
        "Keyboard shortcuts",
        Section,
        t.text,
        x,
        row(3) + 8,
        l.width,
    );
    let wide = l.width >= 440;
    for (i, (name, keys)) in [
        (
            "Open terminal",
            if wide {
                "Super+Enter   /   Ctrl+Alt+T"
            } else {
                "Super+Enter"
            },
        ),
        ("Another terminal", "Ctrl+Shift+N"),
        ("Home / terminals", "Super+H   /   Super+T"),
        (
            "Exit desktop",
            if wide {
                "Super+Shift+E   /   Ctrl+Alt+Shift+Q"
            } else {
                "Super+Shift+E"
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let y = row(4 + i as i32) + 8;
        c.text(name, Body, t.secondary, x, y, 136);
        c.text(keys, Mono, t.text, right, y, -(l.width - 140));
    }
    let status = l.primary.y - 26;
    c.fill(line(status - 17), 0, t.line);
    let (message, ink) = if ui.confirm {
        ("Exit closes terminals and may lose work.", t.danger)
    } else if let Some(e) = ui.error {
        (e, t.danger)
    } else if ui.pending.is_some() {
        ("Waiting for the session...", t.secondary)
    } else {
        ("Tab to select   /   Enter to activate", t.secondary)
    };
    c.text(message, Body, ink, x, status, l.width);
    c.button(l.primary, Button::Primary, ui);
    c.button(l.exit, Button::Exit, ui);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds_scale_stride_and_allocation() {
        for (w, h, s) in [
            (0, 420, 1),
            (640, 0, 1),
            (640, 420, 0),
            (640, 420, -1),
            (u32::MAX, 320, 1),
            (5000, 4000, 4),
        ] {
            assert!(Size::checked(w, h, s).is_none());
        }
        assert_eq!(Size::checked(640, 420, 2).unwrap().bytes(), 640 * 420 * 16);
        assert!(Size::checked(3840, 2160, 1).is_some());
    }

    fn luminance(rgb: u32) -> f64 {
        let [b, g, r, _] = rgb.to_le_bytes();
        let linear = |c: u8| {
            let v = c as f64 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    }

    #[test]
    fn text_and_control_contrast() {
        let check = |fg, bg, min| {
            let (a, b) = (luminance(fg), luminance(bg));
            let ratio = (a.max(b) + 0.05) / (a.min(b) + 0.05);
            assert!(ratio >= min, "{fg:x} vs {bg:x} = {ratio}");
        };
        for t in [DARK, LIGHT] {
            check(t.text, t.window, 7.);
            check(t.text, t.panel, 7.);
            check(t.secondary, t.window, 4.5);
            check(t.danger, t.window, 4.5);
            check(t.accent, t.window, 3.);
            check(t.border, t.window, 3.);
            for surface in [t.panel, t.hover, t.pressed] {
                check(t.danger, surface, 4.5);
            }
        }
        for surface in PRIMARY {
            check(0xffffff, surface, 4.5);
        }
    }

    #[test]
    fn fallback_and_offline_rendering() {
        let Some(fonts) = Fonts::system() else {
            eprintln!("No supported system fonts");
            return;
        };
        assert!(load(&["missing-font"], 400.).is_none());
        let mut ui = Ui::default();
        ui.focused = true;
        for (w, h, s) in [(640, 420, 1), (360, 320, 1), (640, 420, 2)] {
            let size = Size::checked(w, h, s).unwrap();
            let mut data = vec![0; size.bytes()];
            draw(&mut data, size, &fonts, &ui, &crate::hostname()).unwrap();
            let pixels = data.as_chunks::<4>().0;
            assert!(pixels.iter().all(|p| p[3] == 255));
            assert!(pixels.iter().any(|p| p != &pixels[0]));
            if let Some(dir) = std::env::var_os("HOME_PREVIEW_DIR") {
                let path = std::path::Path::new(&dir).join(format!("home-{w}-{s}.bgra"));
                std::fs::write(path, data).unwrap();
            }
        }
    }
}

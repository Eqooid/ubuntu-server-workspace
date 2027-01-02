use super::{Hit, Launcher, ROW, TOP, icons};
use tiny_skia::{FillRule, Paint, PathBuilder, PixmapMut, Rect, Transform};
use workspace_shell::*;
use workspace_ui::{Fonts, Text, color};

impl Launcher {
    pub fn paint(&mut self, data: &mut [u8], scale: i32, fonts: &Fonts) -> Option<()> {
        let (width, height) = self.dimensions();
        let (w, h) = (width as i32, height as i32);
        let mut image = PixmapMut::from_bytes(data, width * scale as u32, height * scale as u32)?;
        let matrix = Transform::from_scale(scale as f32, scale as f32);
        let fill = |image: &mut PixmapMut<'_>, [x, y, w, h]: [i32; 4], r: i32, token: Color| {
            let mut paint = Paint::default();
            paint.set_color(color(token.dark));
            let (x, y, right, bottom, d) =
                (x as f32, y as f32, (x + w) as f32, (y + h) as f32, r as f32);
            if r == 0 {
                if let Some(rect) = Rect::from_xywh(x, y, w as f32, h as f32) {
                    image.fill_rect(rect, &paint, matrix, None)
                }
                return;
            }
            let mut p = PathBuilder::new();
            p.move_to(x + d, y);
            p.line_to(right - d, y);
            p.quad_to(right, y, right, y + d);
            p.line_to(right, bottom - d);
            p.quad_to(right, bottom, right - d, bottom);
            p.line_to(x + d, bottom);
            p.quad_to(x, bottom, x, bottom - d);
            p.line_to(x, y + d);
            p.quad_to(x, y, x + d, y);
            p.close();
            if let Some(path) = p.finish() {
                image.fill_path(&path, &paint, FillRule::Winding, matrix, None)
            }
        };
        let chars = self.query.chars().chain(
            self.matches
                .iter()
                .skip(self.first)
                .take(self.rows)
                .flat_map(|&i| self.items[i].item.name.chars()),
        );
        if chars.clone().any(|c| !c.is_ascii()) {
            self.localized.get_or_init(|| fonts.body.localized());
            if let Some(Some(face)) = self.localized.get_mut() {
                face.prepare(chars)
            }
        }
        let body = Text {
            face: self
                .localized
                .get()
                .and_then(Option::as_ref)
                .unwrap_or(&fonts.body),
            px: 13,
            scale,
        };
        let label = Text {
            face: &fonts.heading,
            px: 12,
            scale,
        };
        let mono = Text {
            face: &fonts.mono,
            px: 12,
            scale,
        };
        let hint = Text {
            face: &fonts.body,
            px: 12,
            scale,
        };
        fill(&mut image, [0, 0, w, h], 4, BORDER_DEFAULT);
        fill(&mut image, [1, 1, w - 2, h - 2], 3, SURFACE_MENU);
        fill(&mut image, [8, 8, w - 16, 44], 4, BORDER_FOCUS);
        fill(&mut image, [10, 10, w - 20, 40], 3, SURFACE_MENU);
        fill(&mut image, [12, 12, w - 24, 36], 2, BORDER_CONTROL);
        fill(&mut image, [13, 13, w - 26, 34], 2, SURFACE_INPUT);
        let mut glass = PathBuilder::new();
        glass.push_circle(28., 29., 5.5);
        glass.move_to(32., 33.);
        glass.line_to(37., 38.);
        icons::outline(&mut image, glass, matrix);
        let mut start = 0;
        let space = w - 94;
        while body.width(&self.query[start..self.cursor]) > space - 4 {
            start += self.query[start..].chars().next()?.len_utf8();
        }
        let mut end = self.query.len();
        while body.width(&self.query[start..end]) > space {
            end -= self.query[start..end].chars().next_back()?.len_utf8()
        }
        if self.query.is_empty() {
            body.draw(
                &mut image,
                "Search applications",
                TEXT_SECONDARY.dark,
                48,
                30,
                w - 68,
            );
        } else {
            if self.all {
                fill(
                    &mut image,
                    [45, 20, body.width(&self.query[start..end]) + 2, 20],
                    0,
                    ACTION_PRIMARY,
                )
            }
            body.draw(
                &mut image,
                &self.query[start..end],
                if self.all {
                    TEXT_ON_ACCENT.dark
                } else {
                    TEXT_PRIMARY.dark
                },
                46,
                30,
                space,
            );
            if self.hover == Some(Hit::Clear) {
                fill(&mut image, [w - 43, 17, 26, 26], 2, ACTION_HOVER)
            }
            let mut clear = PathBuilder::new();
            clear.move_to((w - 35) as f32, 25.);
            clear.line_to((w - 25) as f32, 35.);
            clear.move_to((w - 25) as f32, 25.);
            clear.line_to((w - 35) as f32, 35.);
            icons::outline(&mut image, clear, matrix)
        }
        if !self.all {
            let x = 46 + body.width(&self.query[start..self.cursor]);
            fill(&mut image, [x, 21, 1, 18], 0, BORDER_FOCUS);
        }
        let count = self.matches.len();
        if count == 0 {
            let center = |text: &Text<'_>, s: &str| ((w - text.width(s)) / 2).max(8);
            let message = "No applications found";
            let secondary = "Try a different name.";
            label.draw(
                &mut image,
                message,
                TEXT_PRIMARY.dark,
                center(&label, message),
                TOP + 14,
                w - 16,
            );
            hint.draw(
                &mut image,
                secondary,
                TEXT_SECONDARY.dark,
                center(&hint, secondary),
                TOP + 34,
                w - 16,
            );
            let bg = if self.hover == Some(Hit::Clear) {
                ACTION_HOVER
            } else {
                SURFACE_MENU
            };
            fill(&mut image, [w / 2 - 54, h - 69, 108, 28], 3, BORDER_CONTROL);
            fill(&mut image, [w / 2 - 53, h - 68, 106, 26], 2, bg);
            hint.draw(
                &mut image,
                "Clear search",
                TEXT_ACCENT.dark,
                center(&hint, "Clear search"),
                h - 55,
                104,
            );
        }
        for (row, &index) in self
            .matches
            .iter()
            .enumerate()
            .skip(self.first)
            .take(self.rows)
        {
            let y = TOP + (row - self.first) as i32 * ROW;
            let app = &self.items[index];
            let hover = self.hover == Some(Hit::Row(row));
            if row == self.selected || hover {
                fill(
                    &mut image,
                    [8, y, w - 16, ROW],
                    2,
                    if hover { ACTION_HOVER } else { ACTION_SELECTED },
                );
                if row == self.selected {
                    fill(&mut image, [8, y + 4, 2, ROW - 8], 0, BORDER_SELECTED)
                }
            }
            self.icons.draw(&mut image, app, y + 18, scale);
            body.draw(
                &mut image,
                &app.item.name,
                TEXT_PRIMARY.dark,
                48,
                y + 18,
                w - 72,
            );
        }
        if count > self.rows {
            let track = self.rows as i32 * ROW;
            let thumb = (track * self.rows as i32 / count as i32).max(16);
            let top = TOP + (track - thumb) * self.first as i32 / (count - self.rows) as i32;
            fill(&mut image, [w - 7, top, 3, thumb], 1, BORDER_CONTROL);
        }
        fill(&mut image, [1, h - 33, w - 2, 1], 0, BORDER_SUBTLE);
        fill(&mut image, [1, h - 32, w - 2, 30], 0, SURFACE_PANEL);
        if let Some(error) = self.error {
            hint.draw(
                &mut image,
                if w < 250 { "Failed" } else { error },
                TEXT_PRIMARY.dark,
                12,
                h - 17,
                w - 92,
            );
            fill(&mut image, [5, h - 25, 2, 16], 0, STATUS_ERROR);
            if self.hover == Some(Hit::Retry) {
                fill(&mut image, [w - 72, h - 30, 64, 26], 2, ACTION_HOVER)
            }
            label.draw(&mut image, "Retry", TEXT_ACCENT.dark, w - 56, h - 17, 50);
        } else if self.waiting {
            hint.draw(
                &mut image,
                "Opening...",
                TEXT_SECONDARY.dark,
                12,
                h - 17,
                w - 24,
            );
        } else {
            let mut x = 12;
            let action = if count == 0 { "Clear" } else { "Open" };
            for (key, verb) in [("Up/Down", "Select"), ("Enter", action), ("Esc", "Close")] {
                if (w < 320 || count < 2) && key == "Up/Down" {
                    continue;
                }
                let kw = mono.width(key) + 12;
                fill(&mut image, [x, h - 27, kw, 20], 2, BORDER_DEFAULT);
                fill(&mut image, [x + 1, h - 26, kw - 2, 18], 2, SURFACE_MENU);
                mono.draw(&mut image, key, TEXT_PRIMARY.dark, x + 6, h - 17, kw - 8);
                x += kw + 6;
                if w >= 212 {
                    hint.draw(&mut image, verb, TEXT_SECONDARY.dark, x, h - 17, w - x - 6);
                    x += hint.width(verb) + 16;
                }
            }
        }
        self.rows_changed = false;
        self.dirty = false;
        Some(())
    }
}

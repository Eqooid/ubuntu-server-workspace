//! Logical geometry is also the hit map of the last committed frame.
use crate::{
    Size,
    model::{Model, Target},
};
use smithay_client_toolkit::seat::keyboard::Keysym;
use tiny_skia::{Paint, PixmapMut, Rect, Transform};
use workspace_shell::*;
use workspace_ui::{Fonts, Text, color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Action {
    Select(Target),
    MoreSpaces(usize),
    MoreWindows(usize),
}

#[derive(Debug)]
struct Cell {
    action: Action,
    x: i32,
    width: i32,
    active: bool,
    occupied: bool,
    label: String,
    title: String,
}

#[derive(Default)]
pub struct Panel {
    pub model: Option<Model>,
    cells: Vec<Cell>,
    hover: Option<Action>,
    pressed: Option<Action>,
    pub focus: Option<Target>,
    space_page: Option<usize>,
    window_page: Option<usize>,
    pub request: Option<Target>,
    pub dirty: bool,
    pub open: bool,
    pub unavailable: bool,
}

impl Panel {
    pub fn reset(&mut self) {
        self.cancel();
        self.hover = None;
        self.cells.clear();
        self.request = None;
        self.dirty = true;
    }

    pub fn set(&mut self, mut model: Option<Model>) {
        // While the layer owns keyboard focus, Sway can report no focused
        // tree node. Keep the workspace context only if it still exists.
        if let (Some(new), Some(old)) = (&mut model, &self.model)
            && (self.focus.is_some() || self.open)
            && new.active.is_none()
        {
            new.active = old
                .active
                .filter(|id| new.spaces.iter().any(|s| s.id == *id));
        }
        if self.model != model {
            let same_targets = self
                .model
                .as_ref()
                .zip(model.as_ref())
                .is_some_and(|(a, b)| a.active == b.active && a.targets().eq(b.targets()));
            self.model = model;
            self.dirty = true;
            if same_targets {
                return;
            }
            let focus = self.focus.filter(|t| {
                self.model
                    .as_ref()
                    .is_some_and(|m| m.targets().any(|x| x == *t))
            });
            self.reset();
            self.focus = focus;
        }
    }

    pub fn cancel(&mut self) {
        self.dirty |= self.focus.take().is_some();
        self.dirty |= self.pressed.take().is_some();
        self.dirty |= self.space_page.take().is_some();
        self.dirty |= self.window_page.take().is_some();
    }

    pub fn toggle(&mut self) {
        if self.focus.is_some() {
            self.cancel();
            return;
        }
        if let Some(m) = &self.model {
            self.focus = m.active.map(Target::Space).or_else(|| m.targets().next());
            self.dirty = true;
        }
    }

    pub fn key(&mut self, key: Keysym) {
        let (Some(focus), Some(m)) = (self.focus, &self.model) else {
            return;
        };
        match key {
            Keysym::Escape => self.cancel(),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                self.request = Some(focus);
                self.cancel()
            }
            Keysym::Left | Keysym::Right | Keysym::Tab | Keysym::ISO_Left_Tab => {
                let items: Vec<_> = m.targets().collect();
                let Some(i) = items.iter().position(|t| *t == focus) else {
                    self.cancel();
                    return;
                };
                let step = if matches!(key, Keysym::Left | Keysym::ISO_Left_Tab) {
                    items.len() - 1
                } else {
                    1
                };
                self.focus = Some(items[(i + step) % items.len()]);
                self.dirty = true;
            }
            _ => {}
        }
    }

    fn hit(&self, (x, y): (f64, f64)) -> Option<Action> {
        self.cells
            .iter()
            .find(|cell| {
                (0.0..PANEL_HEIGHT as f64).contains(&y)
                    && (cell.x as f64..(cell.x + cell.width) as f64).contains(&x)
            })
            .map(|c| c.action)
    }

    pub fn motion(&mut self, position: Option<(f64, f64)>) -> bool {
        let hit = position.and_then(|p| self.hit(p));
        self.dirty |= self.hover != hit;
        self.hover = hit;
        if position.is_none() {
            self.pressed = None
        }
        hit.is_some()
    }

    pub fn click(&mut self, down: bool) {
        self.dirty = true;
        if down {
            self.focus = None;
            self.pressed = self.hover;
        } else if let Some(action) = self.pressed.take()
            && self.hover == Some(action)
        {
            match action {
                Action::Select(t) => {
                    self.request = Some(t);
                    self.cancel()
                }
                Action::MoreSpaces(page) => self.space_page = Some(page),
                Action::MoreWindows(page) => self.window_page = Some(page),
            }
        }
    }

    fn layout(&self, width: i32) -> Vec<Cell> {
        let mut cells = vec![];
        let Some(m) = &self.model else { return cells };
        if width < 160 {
            return cells;
        }
        let tight = width < 240;
        let gap = CONTROL_GAP as i32;
        let section = if tight { gap } else { SECTION_GAP as i32 };
        let mut x = if tight { 4 } else { PANEL_PADDING as i32 };
        let end = width - x;
        let button = if tight {
            24
        } else if width < 400 {
            32
        } else {
            132
        };
        cells.push(Cell {
            action: Action::Select(Target::Applications),
            x,
            width: button,
            active: self.open,
            occupied: false,
            label: if self.unavailable {
                "Retry apps"
            } else {
                "Applications"
            }
            .into(),
            title: String::new(),
        });
        x += button + gap;
        let budget = (width / 3).clamp(56, 480).min(end - x - section - 56);
        let named = m.spaces.iter().any(|s| s.name.len() > 2);
        let cell_width = if tight {
            24
        } else if named && budget >= 128 {
            96
        } else {
            32
        };
        let count = m.spaces.len();
        let more = count as i32 * (cell_width + gap) > budget + gap;
        let capacity =
            ((budget + gap - if more { 32 } else { 0 }) / (cell_width + gap)).max(1) as usize;
        let selected = m
            .spaces
            .iter()
            .position(|s| self.focus == Some(Target::Space(s.id)));
        let active = m.spaces.iter().position(|s| Some(s.id) == m.active);
        let first = page_start(selected, self.space_page, active, capacity, count);
        for s in m.spaces.iter().skip(first).take(capacity) {
            cells.push(Cell {
                action: Action::Select(Target::Space(s.id)),
                x,
                width: cell_width,
                active: Some(s.id) == m.active,
                occupied: !s.windows.is_empty(),
                label: s.name.clone(),
                title: String::new(),
            });
            x += cell_width + gap;
        }
        if more {
            cells.push(more_cell(
                x,
                Action::MoreSpaces(next(first, capacity, count)),
            ));
            x += 24 + gap;
        }
        x += section - gap;
        let windows = m.windows();
        let count = windows.len();
        if count == 0 {
            return cells;
        }
        let budget = end - x;
        let more = count > 1 && count as i32 * 168 > budget + gap;
        let space = budget + gap - if more { 32 } else { 0 };
        let capacity = (space / 168).max(1) as usize;
        let selected = windows
            .iter()
            .position(|w| self.focus == Some(Target::Window(w.id)));
        let active = windows.iter().position(|w| w.focused);
        let first = page_start(selected, self.window_page, active, capacity, count);
        let step = (space / count.min(capacity) as i32).min(if count == 1 { 568 } else { 328 });
        for w in windows.iter().skip(first).take(capacity) {
            let label = if count > 1 {
                format!("#{}  {}", w.id, w.app)
            } else {
                w.app.clone()
            };
            cells.push(Cell {
                action: Action::Select(Target::Window(w.id)),
                x,
                width: step - gap,
                active: w.focused,
                occupied: false,
                label,
                title: if w.title == w.app {
                    String::new()
                } else {
                    w.title.clone()
                },
            });
            x += step;
        }
        if more {
            cells.push(more_cell(
                end - 24,
                Action::MoreWindows(next(first, capacity, count)),
            ))
        }
        cells
    }

    pub fn paint(&mut self, data: &mut [u8], size: Size, fonts: &Fonts) -> Option<()> {
        let scale = size.scale;
        let width = size.width / scale;
        let mut image = PixmapMut::from_bytes(data, size.width as u32, size.height as u32)?;
        image.fill(color(SURFACE_PANEL.dark));
        let matrix = Transform::from_scale(scale as f32, scale as f32);
        let fill = |image: &mut PixmapMut<'_>, x: i32, y: i32, w: i32, h: i32, token: Color| {
            if let Some(r) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
                let mut p = Paint::default();
                p.set_color(color(token.dark));
                image.fill_rect(r, &p, matrix, None)
            }
        };
        fill(&mut image, 0, 31, width, 1, BORDER_SUBTLE);
        let body = Text {
            face: &fonts.body,
            px: BODY.0.into(),
            scale,
        };
        let heading = Text {
            face: &fonts.heading,
            px: LABEL.0.into(),
            scale,
        };
        let mono = Text {
            face: &fonts.mono,
            px: TECHNICAL.0.into(),
            scale,
        };
        self.cells = self.layout(width);
        if let Some(last) = self.cells.last_mut()
            && matches!(last.action, Action::Select(Target::Window(_)))
            && self.model.as_ref().is_some_and(|m| m.windows().len() == 1)
        {
            let text = heading.width(&last.label) + body.width(&last.title);
            let natural = (text + if last.title.is_empty() { 24 } else { 40 } + 3) / 4 * 4;
            last.width = last.width.min(natural.max(144));
        }
        if self.model.is_none() {
            body.draw(
                &mut image,
                "Window information unavailable",
                TEXT_SECONDARY.dark,
                12,
                16,
                (width - 24).max(0),
            );
        }
        let mut first_window = true;
        for cell in &self.cells {
            let (x, w) = (cell.x, cell.width);
            let hover = self.hover == Some(cell.action);
            let pressed = hover && self.pressed == self.hover;
            let focused = self.focus.is_some_and(|t| cell.action == Action::Select(t));
            if focused {
                fill(&mut image, x - 4, 0, w + 8, 32, BORDER_FOCUS);
                fill(&mut image, x - 2, 2, w + 4, 28, SURFACE_PANEL);
            }
            let bg = if pressed {
                ACTION_PRESSED
            } else if hover {
                ACTION_HOVER
            } else if cell.active {
                ACTION_SELECTED
            } else {
                SURFACE_PANEL
            };
            fill(&mut image, x, 4, w, 24, bg);
            if cell.active {
                fill(&mut image, x, 26, w, 2, BORDER_SELECTED)
            }
            if pressed {
                fill(&mut image, x, 4, w, 2, BORDER_CONTROL)
            }
            let ink = if cell.active || hover || focused {
                TEXT_PRIMARY
            } else {
                TEXT_SECONDARY
            };
            if cell.action == Action::Select(Target::Applications) {
                if self.unavailable {
                    fill(&mut image, x, 4, 2, 24, STATUS_ERROR)
                }
                let left = x + if w > 32 { 10 } else { (w - 14) / 2 };
                for dx in [0, 8] {
                    for dy in [9, 17] {
                        fill(&mut image, left + dx, dy, 6, 6, ink);
                        fill(&mut image, left + dx + 1, dy + 1, 4, 4, bg);
                    }
                }
                if w > 32 {
                    heading.draw(&mut image, &cell.label, ink.dark, x + 34, 16, w - 38)
                }
            } else if matches!(cell.action, Action::Select(Target::Window(_))) {
                if first_window {
                    fill(&mut image, x - 8, 8, 1, 16, BORDER_CONTROL);
                    first_window = false;
                }
                let available = w - 16;
                let label_width = if cell.title.is_empty() || w < 128 {
                    available
                } else {
                    (heading.width(&cell.label) + 4).min(available / 2)
                };
                heading.draw(&mut image, &cell.label, ink.dark, x + 8, 16, label_width);
                if label_width < available {
                    let start = x + 8 + label_width;
                    fill(&mut image, start + 4, 10, 1, 12, BORDER_CONTROL);
                    body.draw(
                        &mut image,
                        &cell.title,
                        ink.dark,
                        start + 12,
                        16,
                        available - label_width - 12,
                    );
                }
            } else {
                let pad = ((w - mono.width(&cell.label)) / 2).max(4);
                mono.draw(&mut image, &cell.label, ink.dark, x + pad, 16, w - pad - 2);
                if cell.occupied {
                    fill(&mut image, x + w - 6, 7, 3, 3, ink)
                }
            }
        }
        self.dirty = false;
        Some(())
    }
}

fn more_cell(x: i32, action: Action) -> Cell {
    Cell {
        action,
        x,
        width: 24,
        active: false,
        occupied: false,
        label: ">".into(),
        title: String::new(),
    }
}

fn page_start(
    selected: Option<usize>,
    page: Option<usize>,
    active: Option<usize>,
    capacity: usize,
    count: usize,
) -> usize {
    selected
        .or(page)
        .or(active)
        .unwrap_or(0)
        .min(count.saturating_sub(1))
        / capacity
        * capacity
}

fn next(first: usize, capacity: usize, count: usize) -> usize {
    if first + capacity >= count {
        0
    } else {
        first + capacity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixtures::tree;

    #[test]
    fn scaled_layouts_page_without_losing_targets() {
        let mut p = Panel::default();
        p.set(Model::parse(&tree(100, 300, 2, "long title")));
        for physical in [320, 400, 640, 1024, 1280, 1366, 1920, 2560, 3440, 3840] {
            for percent in [100, 125, 150, 175, 200] {
                let width = physical * 100 / percent;
                for target in [
                    Target::Space(10100),
                    Target::Window(319),
                    Target::Window(20),
                ] {
                    p.focus = Some(target);
                    let cells = p.layout(width);
                    assert!(
                        cells
                            .iter()
                            .all(|c| c.width >= 24 && c.x >= 4 && c.x + c.width <= width - 4)
                    );
                    assert!(
                        cells
                            .windows(2)
                            .all(|pair| pair[0].x + pair[0].width + 8 <= pair[1].x)
                    );
                    assert!(cells.iter().any(|c| c.action == Action::Select(target)));
                }
            }
        }
    }

    #[test]
    fn pointer_hit_press_cancel_and_overflow() {
        let mut p = Panel::default();
        p.set(Model::parse(&tree(10, 5, 2, "bash")));
        p.cells = p.layout(320);
        assert!(!p.motion(Some((12., 32.))));
        assert!(p.motion(Some((12., 12.))));
        assert_eq!(p.focus, None);
        p.click(true);
        p.motion(None);
        p.click(false);
        assert_eq!(p.request, None);
        p.motion(Some((12., 10.)));
        p.click(true);
        p.click(false);
        assert_eq!(p.request.take(), Some(Target::Applications));
        let x = p.cells[1].x;
        p.motion(Some((x as f64, 10.)));
        p.click(true);
        p.click(false);
        assert_eq!(p.request.take(), Some(Target::Space(10001)));
        let x = p.cells.last().unwrap().x;
        p.motion(Some((x as f64, 5.)));
        p.click(true);
        p.click(false);
        assert_eq!(p.window_page, Some(1));
        p.cells = p.layout(320);
        let x = p
            .cells
            .iter()
            .find(|c| c.action == Action::Select(Target::Window(21)))
            .unwrap()
            .x;
        p.motion(Some((x as f64, 5.)));
        p.click(true);
        p.click(false);
        assert_eq!(p.request.take(), Some(Target::Window(21)));
    }
}
#[test]
fn launcher_keyboard_precedes_switcher_and_never_runs_a_sway_command() {
    let mut panel = Panel::default();
    panel.set(Model::parse(&crate::fixtures::tree(1, 0, 1, "")));
    panel.toggle();
    panel.key(Keysym::Left);
    assert_eq!(panel.focus, Some(Target::Applications));
    panel.key(Keysym::Return);
    assert_eq!(panel.request, Some(Target::Applications));
    assert!(panel.model.unwrap().command(Target::Applications).is_none());
}

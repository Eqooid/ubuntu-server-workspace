//! Transient launcher model. Input and paint use the same logical geometry.
mod icons;
mod paint;

use desktop_session::{
    Message,
    applications::{Action, Catalog, Item},
};
use smithay_client_toolkit::seat::keyboard::{Keysym, Modifiers};

const ROW: i32 = 36;
const TOP: i32 = 56;
const CHROME: i32 = 96;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hit {
    Row(usize),
    Clear,
    Retry,
}

struct ResultItem {
    item: Item,
    name: String,
    terms: String,
}

pub struct Launcher {
    items: Vec<ResultItem>,
    matches: Vec<usize>,
    query: String,
    cursor: usize,
    all: bool,
    first: usize,
    selected: usize,
    rows: usize,
    width: i32,
    hover: Option<Hit>,
    pressed: Option<Hit>,
    error: Option<&'static str>,
    icons: icons::Cache,
    localized: std::cell::OnceCell<Option<workspace_ui::Face>>,
    pub dirty: bool,
    pub rows_changed: bool,
    pub dismiss: bool,
    pub request: Option<Action>,
    pub waiting: bool,
}

impl Launcher {
    pub fn open(width: u32, height: u32) -> Option<Self> {
        let catalog = Catalog::local();
        let mut menu = Self::new(width, height, catalog.items())?;
        menu.icons.roots = catalog.roots;
        Some(menu)
    }

    fn new(width: u32, height: u32, items: Vec<Item>) -> Option<Self> {
        let width = width.saturating_sub(12).min(380) as i32;
        let available = height.saturating_sub(42).min(520) as i32;
        if width < 148 || available < CHROME + 2 * ROW {
            return None;
        }
        let rows = ((available - CHROME) / ROW) as usize;
        let items = items
            .into_iter()
            .map(|item| ResultItem {
                name: item.name.to_lowercase(),
                terms: item.terms.to_lowercase(),
                item,
            })
            .collect();
        let mut menu = Self {
            items,
            matches: vec![],
            query: String::new(),
            cursor: 0,
            all: false,
            first: 0,
            selected: 0,
            rows,
            width,
            hover: None,
            pressed: None,
            error: None,
            icons: icons::Cache::default(),
            localized: Default::default(),
            dirty: true,
            rows_changed: true,
            dismiss: false,
            request: None,
            waiting: false,
        };
        menu.filter();
        Some(menu)
    }

    pub fn dimensions(&self) -> (u32, u32) {
        let n = if self.matches.is_empty() {
            3
        } else {
            self.matches.len()
        };
        (
            self.width as u32,
            (CHROME + ROW * n.min(self.rows) as i32) as u32,
        )
    }

    fn filter(&mut self) {
        let q = self.query.trim().to_lowercase();
        let mut ranked = Vec::new();
        for (index, app) in self.items.iter().enumerate() {
            let rank = if q.is_empty() {
                0
            } else if app.name == q {
                1
            } else if app.name.starts_with(&q) {
                2
            } else if app.name.contains(&q) {
                3
            } else if app.terms.contains(&q) {
                4
            } else {
                continue;
            };
            let group = match app.item.action {
                Action::Home => 0,
                Action::Terminal => 1,
                Action::Desktop(_) => 2,
            };
            ranked.push((rank, group, &app.name, index))
        }
        ranked.sort_unstable();
        self.matches = ranked.into_iter().map(|(_, _, _, i)| i).collect();
        self.selected = 0;
        self.first = 0;
        self.changed();
    }

    fn changed(&mut self) {
        self.error = None;
        self.rows_changed = true;
        self.hover = None;
        self.pressed = None;
        self.dirty = true;
    }

    fn clear(&mut self) {
        self.query.clear();
        self.all = false;
        self.cursor = 0;
        self.filter()
    }

    fn navigate(&mut self, step: isize) {
        if self.matches.is_empty() {
            return;
        }
        self.selected = self
            .selected
            .saturating_add_signed(step)
            .min(self.matches.len() - 1);
        self.first = self
            .first
            .min(self.selected)
            .max((self.selected + 1).saturating_sub(self.rows));
        self.changed();
    }

    pub fn wheel(&mut self, down: bool) {
        if self.waiting {
            return;
        }
        self.first = self
            .first
            .saturating_add_signed(if down { 1 } else { -1 })
            .min(self.matches.len().saturating_sub(self.rows));
        self.selected = self.selected.clamp(self.first, self.first + self.rows - 1);
        self.changed();
    }

    fn activate(&mut self) {
        if let Some(&i) = self.matches.get(self.selected) {
            self.request = Some(self.items[i].item.action);
            self.waiting = true;
            self.changed();
        }
    }

    pub fn reply(&mut self, message: Message) {
        self.waiting = false;
        self.dirty = true;
        match message {
            Message::Opened => self.dismiss = true,
            Message::Unavailable => self.error = Some("Unavailable. Reopen Applications."),
            Message::Limit => self.error = Some("Close a terminal first."),
            _ => self.error = Some("Cannot open application."),
        }
    }

    pub fn key(&mut self, key: Keysym, text: Option<&str>, mods: Modifiers) {
        if key == Keysym::Escape {
            self.dismiss = true;
            return;
        }
        if self.waiting || mods.logo || mods.alt {
            return;
        }
        if mods.ctrl {
            if matches!(key, Keysym::a | Keysym::A) {
                self.all = !self.query.is_empty();
                self.cursor = self.query.len();
                self.dirty = true;
            }
            return;
        }
        let prev = self.query[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = self.query[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |c| self.cursor + c.len_utf8());
        match key {
            Keysym::Up => self.navigate(-1),
            Keysym::Down => self.navigate(1),
            Keysym::Return | Keysym::KP_Enter => {
                if self.matches.is_empty() {
                    self.clear()
                } else {
                    self.activate()
                }
            }
            Keysym::Left | Keysym::Right | Keysym::Home | Keysym::End => {
                self.cursor = match key {
                    Keysym::Left if !self.all => prev,
                    Keysym::Right if !self.all => next,
                    Keysym::Left | Keysym::Home => 0,
                    _ => self.query.len(),
                };
                self.all = false;
                self.dirty = true;
            }
            Keysym::BackSpace | Keysym::Delete => {
                if self.all {
                    self.clear();
                    return;
                }
                if key == Keysym::BackSpace {
                    self.query.drain(prev..self.cursor);
                    self.cursor = prev;
                } else {
                    self.query.drain(self.cursor..next);
                }
                self.filter()
            }
            _ => {
                let Some(value) = text.filter(|s| {
                    !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control)
                }) else {
                    return;
                };
                if self.all {
                    self.clear()
                }
                if self.query.len() + value.len() <= 256 {
                    self.query.insert_str(self.cursor, value);
                    self.cursor += value.len();
                    self.filter()
                }
            }
        }
    }

    fn hit(&self, (x, y): (f64, f64)) -> Option<Hit> {
        let w = self.width as f64;
        let h = self.dimensions().1 as f64;
        if self.waiting || !(8.0..w - 8.).contains(&x) {
            return None;
        }
        if !self.query.is_empty() && x >= w - 46. && (12.0..48.).contains(&y) {
            return Some(Hit::Clear);
        }
        if self.error.is_some() && x >= w - 76. && (h - 34.0..h - 4.).contains(&y) {
            return Some(Hit::Retry);
        }
        if self.matches.is_empty() && (x - w / 2.).abs() <= 54. && (h - 70.0..h - 40.).contains(&y)
        {
            return Some(Hit::Clear);
        }
        if (TOP as f64..h - 40.).contains(&y) {
            let row = self.first + (y as usize - TOP as usize) / ROW as usize;
            if row < self.matches.len() {
                return Some(Hit::Row(row));
            }
        }
        None
    }

    pub fn motion(&mut self, pos: Option<(f64, f64)>) -> bool {
        let hit = pos.and_then(|p| self.hit(p));
        self.dirty |= self.hover != hit;
        self.hover = hit;
        if pos.is_none() {
            self.pressed = None
        }
        hit.is_some()
    }

    pub fn click(&mut self, down: bool) {
        if down {
            self.pressed = self.hover
        } else if let Some(hit) = self.pressed.take()
            && self.hover == Some(hit)
        {
            match hit {
                Hit::Clear => self.clear(),
                Hit::Row(row) => {
                    self.selected = row;
                    self.activate()
                }
                Hit::Retry => self.activate(),
            }
        }
    }
}

#[cfg(test)]
mod tests;

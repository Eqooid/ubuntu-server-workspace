use desktop_session::Message;
use smithay_client_toolkit::seat::keyboard::Keysym;

#[derive(Debug, Default, Copy, Clone, PartialEq, Eq)]
pub enum Button {
    #[default]
    Primary,
    Exit,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum Press {
    Key(u32),
    Pointer(Button),
}

#[derive(Default, Clone, PartialEq, Eq)]
pub struct Ui {
    pub focused: bool,
    pub focus: Button,
    pub hover: Option<Button>,
    pub confirm: bool,
    pub error: Option<&'static str>,
    pub pending: Option<Message>,
    press: Option<Press>,
}

impl Ui {
    pub fn pressed(&self, button: Button) -> bool {
        match self.press {
            Some(Press::Key(_)) => self.focus == button,
            Some(Press::Pointer(b)) => b == button,
            None => false,
        }
    }

    pub fn blur(&mut self) {
        self.focused = false;
        self.hover = None;
        self.press = None;
    }

    pub fn motion(&mut self, hit: Option<Button>) {
        self.hover = hit;
        if matches!(self.press, Some(Press::Pointer(b)) if Some(b) != hit) {
            self.press = None;
        }
    }

    pub fn click(&mut self, down: bool) {
        if self.pending.is_some() {
            return;
        }
        if down {
            self.press = self.hover.map(Press::Pointer);
            if let Some(b) = self.hover {
                self.focus = b;
            }
        } else if let Some(Press::Pointer(b)) = self.press.take()
            && Some(b) == self.hover
        {
            self.activate(b);
        }
    }

    pub fn key(&mut self, key: Keysym, code: u32) {
        if !self.focused || self.pending.is_some() {
            return;
        }
        match key {
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                // With two controls, forward and backward both toggle focus.
                self.press = None;
                self.focus = match self.focus {
                    Button::Primary => Button::Exit,
                    Button::Exit => Button::Primary,
                }
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                self.press = Some(Press::Key(code))
            }
            Keysym::Escape => {
                self.press = None;
                if self.confirm {
                    self.activate(Button::Primary);
                }
            }
            _ => self.press = None,
        }
    }

    pub fn release(&mut self, code: u32) {
        if self.press == Some(Press::Key(code)) {
            self.activate(self.focus);
        }
    }

    pub fn close(&mut self) {
        if !self.confirm {
            self.activate(Button::Exit);
        }
    }

    fn activate(&mut self, button: Button) {
        self.press = None;
        if self.pending.is_some() {
            return;
        }
        self.pending = Some(match (self.confirm, button) {
            (false, Button::Primary) => Message::OpenTerminal,
            (false, Button::Exit) => Message::RequestExit,
            (true, Button::Primary) => Message::CancelExit,
            (true, Button::Exit) => Message::ConfirmExit,
        });
    }

    pub fn reply(&mut self, message: Message) -> Result<(), &'static str> {
        use Message::*;
        match (self.pending, message) {
            (_, SessionError) => {
                self.error = Some("Use Super+H or repeat the exit shortcut.");
                return Ok(());
            }
            (_, TerminalError) => {
                self.error = Some("Check Foot and retry Super+Enter.");
                return Ok(());
            }
            (Some(OpenTerminal), Opened) => self.error = None,
            (Some(OpenTerminal), Failed) => {
                self.error = Some("Check /usr/bin/foot and retry Super+Enter.")
            }
            (Some(OpenTerminal), Limit) => self.error = Some("Close a terminal first (limit 32)."),
            (Some(RequestExit), Confirm) => {
                self.confirm = true;
                self.hover = None;
                self.focus = Button::Primary;
            }
            (Some(CancelExit), Cancelled) => {
                self.confirm = false;
                self.hover = None;
                self.focus = Button::Exit;
            }
            _ => return Err("Unexpected session response"),
        }
        self.pending = None;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(self, (x, y): (f64, f64)) -> bool {
        x >= self.x as f64
            && x < (self.x + self.w) as f64
            && y >= self.y as f64
            && y < (self.y + self.h) as f64
    }
}

pub const MIN: (u32, u32) = (360, 320);

pub struct Layout {
    pub left: i32,
    pub width: i32,
    pub top: i32,
    pub step: i32,
    pub primary: Rect,
    pub exit: Rect,
}

impl Layout {
    pub fn new(w: i32, h: i32, confirm: bool) -> Self {
        let width = (w - 40).min(640);
        let left = (w - width) / 2;
        let top = (h - 440).max(0) / 2;
        let y = top + h.min(440) - 52;
        let step = ((y - top - 84) / 8).clamp(22, 36);
        // Put Cancel under the original Exit button. A double click alone
        // must never confirm losing terminal work.
        let primary = Rect {
            x: if confirm { left + width - 156 } else { left },
            y,
            w: 156,
            h: 32,
        };
        let exit = Rect {
            x: if confirm { left } else { left + width - 136 },
            y,
            w: 136,
            h: 32,
        };
        Self {
            left,
            width,
            top,
            step,
            primary,
            exit,
        }
    }

    pub fn hit(&self, pos: (f64, f64)) -> Option<Button> {
        if self.primary.contains(pos) {
            Some(Button::Primary)
        } else if self.exit.contains(pos) {
            Some(Button::Exit)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Message::*;

    #[test]
    fn tab_reverse_and_confirm_default_to_cancel() {
        let mut ui = Ui {
            focused: true,
            ..Ui::default()
        };
        ui.key(Keysym::Tab, 1);
        assert_eq!(ui.focus, Button::Exit);
        ui.key(Keysym::ISO_Left_Tab, 1);
        assert_eq!(ui.focus, Button::Primary);
        ui.key(Keysym::space, 2);
        ui.release(2);
        assert_eq!(ui.pending, Some(OpenTerminal));
        ui.close();
        ui.reply(Failed).unwrap();
        assert!(ui.error.is_some());
        ui.close();
        ui.reply(Confirm).unwrap();
        ui.close();
        assert!(ui.pending.is_none());
        assert_eq!(ui.focus, Button::Primary);
        ui.key(Keysym::Escape, 3);
        ui.reply(Cancelled).unwrap();
        assert_eq!(ui.focus, Button::Exit);
        ui.key(Keysym::Return, 4);
        ui.release(4);
        ui.reply(Confirm).unwrap();
        ui.key(Keysym::Tab, 1);
        ui.key(Keysym::Return, 4);
        ui.release(4);
        assert_eq!(ui.pending, Some(ConfirmExit));
        assert!(ui.reply(Opened).is_err());
    }

    #[test]
    fn abort_on_drag_leave_escape_or_focus_loss() {
        let mut ui = Ui {
            focused: true,
            ..Ui::default()
        };
        ui.motion(Some(Button::Exit));
        ui.click(true);
        ui.motion(None);
        ui.motion(Some(Button::Exit));
        ui.click(false);
        assert_eq!(ui.pending, None);
        ui.click(true);
        ui.key(Keysym::Escape, 1);
        ui.click(false);
        assert_eq!(ui.pending, None);
        ui.key(Keysym::space, 2);
        ui.blur();
        ui.release(2);
        assert_eq!(ui.pending, None);
        ui.motion(Some(Button::Primary));
        ui.click(true);
        ui.click(false);
        assert_eq!(ui.pending, Some(OpenTerminal));
    }

    #[test]
    fn hit_targets_are_disjoint_and_inside_window() {
        for (w, h) in [(360, 320), (640, 420), (4096, 2160)] {
            let l = Layout::new(w, h, false);
            let confirm = Layout::new(w, h, true);
            assert_eq!(
                confirm.hit((l.exit.x as f64, l.exit.y as f64)),
                Some(Button::Primary)
            );
            assert!(l.primary.x + l.primary.w + 8 < l.exit.x);
            assert!(l.exit.x + l.exit.w <= w && l.exit.y + 32 <= h);
            assert_eq!(
                l.hit((l.left as f64, l.primary.y as f64)),
                Some(Button::Primary)
            );
            assert_eq!(
                l.hit(((l.left + l.primary.w) as f64, l.primary.y as f64)),
                None
            );
            assert_eq!(l.hit((f64::NAN, 0.)), None);
        }
    }
}

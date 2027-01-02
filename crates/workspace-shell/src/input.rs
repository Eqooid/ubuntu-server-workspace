use super::{Connection, QueueHandle, Shell, WaylandSurface, WlKeyboard, WlSurface};
use smithay_client_toolkit::{
    reexports::client::protocol::{wl_pointer::WlPointer, wl_seat::WlSeat},
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec},
    },
};

impl Shell {
    fn is_panel(&self, s: &WlSurface) -> bool {
        self.bar
            .as_ref()
            .is_some_and(|b| b.surface.layer.wl_surface() == s)
    }
}

impl SeatHandler for Shell {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        cap: Capability,
    ) {
        match cap {
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = self.seats.get_keyboard(qh, &seat, None).ok()
            }
            Capability::Pointer if self.pointer.is_none() => {
                self.pointer = self
                    .seats
                    .get_pointer_with_theme::<Self, ()>(
                        qh,
                        &seat,
                        self.shm.wl_shm(),
                        self.compositor.create_surface(qh),
                        ThemeSpec::default(),
                    )
                    .ok();
            }
            _ => {}
        }
    }
    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        cap: Capability,
    ) {
        match cap {
            Capability::Keyboard => {
                self.dismiss();
                self.entered = false;
                self.panel.cancel();
                if let Some(k) = self.keyboard.take() {
                    k.release();
                }
            }
            Capability::Pointer => {
                self.panel.motion(None);
                self.pointer = None;
            }
            _ => {}
        }
    }
    fn remove_seat(&mut self, c: &Connection, q: &QueueHandle<Self>, seat: WlSeat) {
        self.remove_capability(c, q, seat.clone(), Capability::Keyboard);
        self.remove_capability(c, q, seat, Capability::Pointer);
    }
}

impl KeyboardHandler for Shell {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        s: &WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.entered = self.is_panel(s);
        if !self.entered {
            self.panel.cancel()
        }
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
        self.entered = false;
        self.dismiss();
        self.refocus = true;
        if self.panel.focus.is_some() {
            self.panel.cancel()
        }
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        key: KeyEvent,
    ) {
        if !self.entered {
            return;
        }
        if let Some(p) = &mut self.popup {
            p.menu.key(key.keysym, key.utf8.as_deref(), self.modifiers);
        } else if !self.modifiers.logo && !self.modifiers.ctrl && !self.modifiers.alt {
            self.panel.key(key.keysym);
        }
    }
    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        mods: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = mods;
    }
}

impl PointerHandler for Shell {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        use PointerEventKind::*;
        for event in events {
            const LEFT: u32 = 0x110;
            if let Some(p) = &mut self.popup
                && p.layer.wl_surface() == &event.surface
            {
                let menu = &mut p.menu;
                if matches!(event.kind, Leave { .. }) {
                    menu.motion(None);
                    continue;
                }
                // A pair of unreleased buffers may still show the old rows.
                if menu.rows_changed {
                    continue;
                }
                let hand = menu.motion(Some(event.position));
                if (matches!(event.kind, Enter { .. }) || menu.dirty)
                    && let Some(ptr) = &self.pointer
                {
                    let _ = ptr.set_cursor(
                        conn,
                        if hand {
                            CursorIcon::Pointer
                        } else {
                            CursorIcon::Default
                        },
                    );
                }
                match event.kind {
                    Press { button: LEFT, .. } => menu.click(true),
                    Release { button: LEFT, .. } => menu.click(false),
                    Axis { vertical, .. } => {
                        let delta = if vertical.absolute != 0. {
                            vertical.absolute
                        } else if vertical.value120 != 0 {
                            vertical.value120 as f64
                        } else {
                            vertical.discrete as f64
                        };
                        if delta != 0. {
                            menu.wheel(delta > 0.)
                        }
                    }
                    _ => {}
                }
                continue;
            }
            if !self.is_panel(&event.surface) {
                continue;
            }
            if matches!(event.kind, Leave { .. }) {
                self.panel.motion(None);
                continue;
            }
            let hand = self.panel.motion(Some(event.position));
            if (matches!(event.kind, Enter { .. }) || self.panel.dirty)
                && let Some(p) = &self.pointer
            {
                let _ = p.set_cursor(
                    conn,
                    if hand {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    },
                );
            }

            match event.kind {
                Press { button: LEFT, .. } => self.panel.click(true),
                Release { button: LEFT, .. } => {
                    self.panel.click(false);
                    if self.panel.request != Some(crate::model::Target::Applications) {
                        self.dismiss()
                    }
                }
                _ => {}
            }
        }
    }
}

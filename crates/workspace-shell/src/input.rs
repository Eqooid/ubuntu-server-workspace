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
        self.panel.key(key.keysym);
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
        _: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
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
            const LEFT: u32 = 0x110;
            match event.kind {
                Press { button: LEFT, .. } => self.panel.click(true),
                Release { button: LEFT, .. } => self.panel.click(false),
                _ => {}
            }
        }
    }
}

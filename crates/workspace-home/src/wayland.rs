use crate::render::{self, Fonts, Size};
use crate::ui::{MIN, Ui};
use desktop_session::{Channel, Message};
use rustix::event::{PollFd, PollFlags, poll};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        Connection, QueueHandle,
        globals::registry_queue_init,
        protocol::{
            wl_keyboard::WlKeyboard,
            wl_output::{Transform, WlOutput},
            wl_pointer::WlPointer,
            wl_seat::WlSeat,
            wl_shm::Format,
            wl_surface::WlSurface,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{
            CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
        },
    },
    shell::{
        WaylandSurface,
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Buffer, SlotPool},
    },
};
use std::{
    io,
    os::{
        fd::AsFd,
        unix::net::{UnixDatagram, UnixStream},
    },
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Frame {
    pool: SlotPool,
    buffer: Buffer,
    pixels: (i32, i32),
}

impl Frame {
    fn new(size: Size, shm: &Shm) -> Result<Self> {
        let (w, h) = size.pixels();
        let mut pool = SlotPool::new(size.bytes().next_multiple_of(64), shm)?;
        let (buffer, _) = pool.create_buffer(w, h, w * 4, Format::Argb8888)?;
        Ok(Self {
            pool,
            buffer,
            pixels: (w, h),
        })
    }
}

struct App {
    registry: RegistryState,
    seats: SeatState,
    outputs: OutputState,
    compositor: CompositorState,
    window: Window,
    shm: Shm,
    keyboard: Option<WlKeyboard>,
    pointer: Option<ThemedPointer>,
    modifiers: Modifiers,
    ui: Ui,
    fonts: Fonts,
    hostname: String,
    width: u32,
    height: u32,
    scale: i32,
    frames: [Option<Frame>; 2],
    configured: bool,
    dirty: bool,
    waiting: bool,
    presented: bool,
}

pub fn run() -> Result<()> {
    // Neither endpoint needs a name, path or inherited environment.
    let control = UnixDatagram::from(io::stdin().as_fd().try_clone_to_owned()?);
    control.peer_addr()?;
    let stream = UnixStream::from(io::stdout().as_fd().try_clone_to_owned()?);
    stream.peer_addr()?;
    let mut channel = Channel::new(control)?;
    let conn = Connection::from_socket(stream)?;
    let (globals, mut queue) = registry_queue_init::<App>(&conn)?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shell = XdgShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let window = shell.create_window(
        compositor.create_surface(&qh),
        WindowDecorations::RequestServer,
        &qh,
    );
    window.set_title("Workspace Home");
    window.set_app_id("org.eqooid.WorkspaceHome");
    window.set_min_size(Some(MIN));
    window.commit();
    let mut app = App {
        registry: RegistryState::new(&globals),
        seats: SeatState::new(&globals, &qh),
        outputs: OutputState::new(&globals, &qh),
        compositor,
        window,
        shm,
        keyboard: None,
        pointer: None,
        modifiers: Modifiers::default(),
        ui: Ui::default(),
        fonts: Fonts::system().ok_or("Missing local fonts")?,
        hostname: crate::hostname(),
        width: 640,
        height: 420,
        scale: 1,
        frames: [None, None],
        configured: false,
        dirty: true,
        waiting: false,
        presented: false,
    };
    let mut ready = false;
    let mut active = false;
    let mut sent = false;
    loop {
        let before = app.ui.clone();
        queue.dispatch_pending(&mut app)?;
        // Retire old sizes as soon as Sway releases them, including while idle.
        let pixels = app.size().map(Size::pixels);
        for slot in &mut app.frames {
            if slot
                .as_ref()
                .is_some_and(|f| Some(f.pixels) != pixels && !f.buffer.slot().has_active_buffers())
            {
                *slot = None;
            }
        }
        while let Some(message) = channel.receive()? {
            match message {
                Message::Shutdown => return Ok(()),
                Message::Active if ready && !active => active = true,
                _ if active => {
                    app.ui.reply(message)?;
                    if app.ui.pending.is_none() {
                        sent = false;
                    }
                }
                _ => return Err("Unexpected startup message".into()),
            }
        }
        if app.presented && !ready {
            channel.send(Message::Ready)?;
            ready = true;
        }
        if active
            && !sent
            && let Some(request) = app.ui.pending
        {
            channel.send(request)?;
            sent = true;
        }
        app.dirty |= before != app.ui;
        if app.configured && app.dirty && !app.waiting {
            app.paint(&qh)?;
        }
        queue.flush()?;
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let mut fds = [
            PollFd::new(&conn, PollFlags::IN),
            PollFd::new(channel.socket(), PollFlags::IN),
        ];
        match poll(&mut fds, None) {
            Err(rustix::io::Errno::INTR) => continue,
            other => {
                other?;
            }
        }
        if fds.iter().any(|fd| {
            fd.revents()
                .intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL)
        }) {
            return Err("Session disconnected".into());
        }
        if fds[0].revents().contains(PollFlags::IN) {
            guard.read()?;
        }
    }
}

impl App {
    fn size(&self) -> Option<Size> {
        Size::checked(self.width, self.height, self.scale)
    }

    fn paint(&mut self, qh: &QueueHandle<Self>) -> Result<()> {
        let size = self.size().ok_or("Unsupported surface dimensions")?;
        // Each pool holds exactly one image. A release event makes its
        // canvas available again, even if both were busy at frame time.
        let Some(slot) = self.frames.iter_mut().find(|f| {
            f.as_ref()
                .is_none_or(|f| !f.buffer.slot().has_active_buffers())
        }) else {
            return Ok(());
        };
        if slot.is_none() {
            *slot = Some(Frame::new(size, &self.shm)?);
        }
        let frame = slot.as_mut().ok_or("Missing buffer")?;
        let canvas = frame.buffer.canvas(&mut frame.pool).ok_or("Busy buffer")?;
        render::draw(canvas, size, &self.fonts, &self.ui, &self.hostname)
            .ok_or("Cannot draw surface")?;
        let surface = self.window.wl_surface();
        surface.set_buffer_scale(size.scale);
        surface.damage_buffer(0, 0, frame.pixels.0, frame.pixels.1);
        surface.frame(qh, FrameCallbackData(surface.clone()));
        frame.buffer.attach_to(surface)?;
        self.window.commit();
        self.dirty = false;
        self.waiting = true;
        Ok(())
    }
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.ui.close();
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &Window,
        c: WindowConfigure,
        _: u32,
    ) {
        let (w, h) = c.new_size;
        let width = w.map_or(self.width, |n| n.get()).max(MIN.0);
        let height = h.map_or(self.height, |n| n.get()).max(MIN.1);
        if (width, height) != (self.width, self.height) {
            self.width = width;
            self.height = height;
            self.ui.motion(None);
            self.dirty = true;
        }
        self.configured = true;
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        surface: &WlSurface,
        scale: i32,
    ) {
        if surface == self.window.wl_surface() && scale != self.scale {
            self.scale = scale;
            self.dirty = true;
        }
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {
        self.waiting = false;
        self.presented = true;
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: Transform,
    ) {
    }
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: &WlOutput,
    ) {
    }
}

impl SeatHandler for App {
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
                self.ui.blur();
                if let Some(k) = self.keyboard.take() {
                    k.release();
                }
            }
            Capability::Pointer => {
                self.ui.motion(None);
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

impl KeyboardHandler for App {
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
        self.ui.focused = s == self.window.wl_surface();
    }
    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: &WlSurface,
        _: u32,
    ) {
        self.ui.blur();
        self.modifiers = Modifiers::default();
    }
    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        key: KeyEvent,
    ) {
        if !(self.modifiers.ctrl || self.modifiers.alt || self.modifiers.logo) {
            self.ui.key(key.keysym, key.raw_code);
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
        key: KeyEvent,
    ) {
        self.ui.release(key.raw_code);
    }
    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlKeyboard,
        _: u32,
        m: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.modifiers = m;
    }
}

impl PointerHandler for App {
    fn pointer_frame(
        &mut self,
        conn: &Connection,
        _: &QueueHandle<Self>,
        _: &WlPointer,
        events: &[PointerEvent],
    ) {
        use PointerEventKind::*;
        for event in events {
            if &event.surface != self.window.wl_surface() {
                continue;
            }
            if matches!(event.kind, Leave { .. }) {
                self.ui.motion(None);
                continue;
            }
            let old = self.ui.hover;
            self.ui.motion(
                self.size()
                    .and_then(|s| s.layout(self.ui.confirm).hit(event.position)),
            );
            if (matches!(event.kind, Enter { .. }) || old != self.ui.hover)
                && let Some(p) = &self.pointer
            {
                let _ = p.set_cursor(
                    conn,
                    if self.ui.hover.is_some() {
                        CursorIcon::Pointer
                    } else {
                        CursorIcon::Default
                    },
                );
            }
            const LEFT: u32 = 0x110;
            match event.kind {
                Press { button: LEFT, .. } => self.ui.click(true),
                Release { button: LEFT, .. } => self.ui.click(false),
                _ => {}
            }
        }
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}
}
impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState,];
}
delegate_registry!(App);
delegate_dispatch2!(App);

//! Optional, supervised Layer Shell client. No ambient display discovery.
#![forbid(unsafe_code)]

mod input;
mod ipc;
mod launcher;
mod model;
mod panel;
mod popup;
mod wallpaper;
use ipc::{Endpoint, Link};
use panel::Panel;
use workspace_shell::PANEL_HEIGHT;
use workspace_ui::Fonts;

use desktop_session::{Channel, Message, NO_LAYER_SHELL};
use rustix::event::{PollFd, PollFlags, poll};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        Connection, Proxy, QueueHandle,
        backend::WaylandError,
        globals::registry_queue_init,
        protocol::{
            wl_keyboard::WlKeyboard,
            wl_output::{Transform, WlOutput},
            wl_shm::Format,
            wl_surface::WlSurface,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{SeatState, pointer::ThemedPointer},
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{
        Shm, ShmHandler,
        slot::{Slot, SlotPool},
    },
};
use std::{
    io,
    os::{
        fd::AsFd,
        unix::net::{UnixDatagram, UnixStream},
    },
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const MAX_OUTPUTS: usize = 8;

fn main() -> ExitCode {
    match run() {
        Ok(status) => status,
        Err(_) => {
            eprintln!(
                "Workspace Shell requires desktop-session start and a connected Wayland display with shared memory."
            );
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<ExitCode> {
    if std::env::args_os().len() != 1 {
        return Err("Unexpected arguments".into());
    }
    let control = UnixDatagram::from(io::stdin().as_fd().try_clone_to_owned()?);
    control.peer_addr()?;
    let display = UnixStream::from(io::stdout().as_fd().try_clone_to_owned()?);
    display.peer_addr()?;
    let mut channel = Channel::new(control)?;
    let endpoint = std::env::var_os("WORKSPACE_SWAY_SOCKET").and_then(|path| {
        Some(Endpoint {
            path: path.into(),
            peer: rustix::net::sockopt::socket_peercred(&display).ok()?,
        })
    });
    let mut link = None;
    let mut retry = true;
    let conn = Connection::from_socket(display)?;
    // The supervisor's deadline covers even the initial registry round trip.
    let (globals, mut queue) = registry_queue_init::<Shell>(&conn)?;
    let qh = queue.handle();
    let Ok(layers) = LayerShell::bind(&globals, &qh) else {
        eprintln!("Workspace Shell requires zwlr_layer_shell_v1.");
        return Ok(ExitCode::from(NO_LAYER_SHELL));
    };
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let mut shell = Shell {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        input: Region::new(&compositor)?,
        compositor,
        layers,
        shm,
        surfaces: Vec::new(),
        seats: SeatState::new(&globals, &qh),
        keyboard: None,
        entered: false,
        refocus: false,
        pointer: None,
        panel: Panel::default(),
        popup: None,
        menu_slots: vec![],
        modifiers: Default::default(),
        launching: false,
        home_confirm: false,
        bar: None,
        fonts: None,
        pending: vec![],
    };
    let mut ready = false;
    let mut active = false;
    let mut busy = Vec::new();
    let mut graphite = false;
    loop {
        queue.dispatch_pending(&mut shell)?;
        match channel.receive()? {
            Some(Message::Shutdown) => {
                drop(shell);
                queue.flush()?;
                return Ok(ExitCode::SUCCESS);
            }
            Some(Message::Active) if ready && !active => {
                active = true;
                if let Some(address) = &endpoint {
                    shell.fonts = Fonts::system();
                    if shell.fonts.is_some() {
                        shell.open_panel(&qh);
                        link = address.connect().ok();
                        if link.is_none() {
                            link = address.connect().ok();
                            retry = false
                        }
                    }
                }
            }
            Some(
                reply @ (Message::Opened | Message::Failed | Message::Limit | Message::Unavailable),
            ) if shell.launching => {
                shell.launching = false;
                if let Some(popup) = &mut shell.popup {
                    popup.menu.reply(reply)
                }
            }
            Some(Message::AppExited) if active => {
                shell.panel.unavailable = true;
                shell.panel.dirty = true;
            }
            Some(reply @ (Message::Confirm | Message::Cancelled)) if active => {
                shell.home_confirm = reply == Message::Confirm;
            }
            Some(_) => return Err("Unexpected supervisor message".into()),
            None => {}
        }
        if let Some(ipc) = &mut link {
            // Wayland and IPC are independent streams. Wait for keyboard
            // leave before checking a target against application focus.
            if std::mem::take(&mut shell.refocus) {
                ipc.invalidate()
            }
            let toggle_menu = shell.panel.request == Some(model::Target::Applications);
            if toggle_menu {
                shell.panel.request = None;
            }
            let action = if shell.entered || ipc.busy() {
                None
            } else {
                shell.panel.request.take()
            };
            if ipc.update(action).is_err() {
                shell.dismiss();
                shell.panel.set(None);
                shell.panel.reset();
                link = if std::mem::take(&mut retry) {
                    endpoint.as_ref().and_then(|ep| ep.connect().ok())
                } else {
                    None
                };
            } else {
                if let Some(model) = ipc.snapshot.take() {
                    shell.panel.set(Some(model))
                }
                let toggle = std::mem::take(&mut ipc.toggle);
                let other = std::mem::take(&mut ipc.other_binding);
                if ipc.confirming || shell.home_confirm || other {
                    shell.dismiss();
                    shell.panel.cancel();
                    shell.panel.request = None;
                } else if toggle_menu && shell.panel.model.is_some() {
                    if shell.popup.is_some() {
                        shell.dismiss()
                    } else if !shell.launching && shell.open_launcher(&qh).is_err() {
                        shell.launcher_failed()
                    }
                } else if toggle && shell.popup.is_some() {
                    shell.dismiss()
                } else if toggle
                    && shell.keyboard.is_some()
                    && shell
                        .bar
                        .as_ref()
                        .is_some_and(|bar| bar.surface.committed.is_some())
                {
                    shell.panel.toggle();
                }
            }
        }
        shell.draw(&qh, &mut busy, &mut graphite)?;
        if shell.popup.as_ref().is_some_and(|popup| popup.menu.dismiss) {
            shell.dismiss()
        }
        if let Some(action) = shell
            .popup
            .as_mut()
            .and_then(|popup| popup.menu.request.take())
        {
            channel.launch(action)?;
            shell.launching = true;
        }
        if shell.draw_launcher().is_err() {
            shell.launcher_failed()
        }
        if shell.draw_panel().is_err() {
            shell.close_panel();
            shell.fonts = None;
            link = None;
        }
        if !ready && shell.surfaces.iter().any(|s| s.presented) {
            channel.send(if graphite {
                Message::ReadyGraphite
            } else {
                Message::Ready
            })?;
            ready = true;
        }
        queue.flush()?;
        if !shell.entered
            && shell.panel.request.is_some()
            && link.as_ref().is_some_and(|l| !l.busy())
        {
            continue;
        }
        let Some(guard) = queue.prepare_read() else {
            continue;
        };
        let mut fds = vec![
            PollFd::new(&conn, PollFlags::IN),
            PollFd::new(channel.socket(), PollFlags::IN),
        ];
        if let Some(ipc) = &link {
            fds.push(PollFd::new(&ipc.stream, PollFlags::IN))
        }
        let timeout = link
            .as_ref()
            .and_then(Link::timeout)
            .into_iter()
            .chain(shell.popup.as_ref().and_then(popup::Popup::timeout))
            .min();
        match poll(&mut fds, timeout.as_ref()) {
            Err(rustix::io::Errno::INTR) => continue,
            result => {
                result?;
            }
        }
        if fds[..2].iter().any(|fd| {
            fd.revents()
                .intersects(PollFlags::ERR | PollFlags::HUP | PollFlags::NVAL)
        }) {
            return Err("Session disconnected".into());
        }
        if fds[0].revents().contains(PollFlags::IN) {
            // A readable stream can contain just part of a configure event.
            match guard.read() {
                Ok(_) => {}
                Err(WaylandError::Io(e)) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
}

struct Shell {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    input: Region,
    surfaces: Vec<Surface>,
    seats: SeatState,
    keyboard: Option<WlKeyboard>,
    entered: bool,
    refocus: bool,
    pointer: Option<ThemedPointer>,
    panel: Panel,
    popup: Option<popup::Popup>,
    menu_slots: Vec<Slot>,
    modifiers: smithay_client_toolkit::seat::keyboard::Modifiers,
    launching: bool,
    home_confirm: bool,
    bar: Option<Bar>,
    fonts: Option<Fonts>,
    pending: Vec<Slot>,
}

struct Bar {
    surface: Surface,
    interactive: bool,
}

struct Surface {
    output: WlOutput,
    layer: LayerSurface,
    configured: Option<(u32, u32)>,
    scale: i32,
    committed: Option<Size>,
    presented: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct Size {
    width: i32,
    height: i32,
    scale: i32,
    bytes: usize,
}

impl Size {
    fn new((w, h): (u32, u32), scale: i32) -> Option<Self> {
        let width = i32::try_from(w).ok()?.checked_mul(scale)?;
        let height = i32::try_from(h).ok()?.checked_mul(scale)?;
        if !(1..=8192).contains(&width) || !(1..=8192).contains(&height) {
            return None;
        }
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (bytes <= 40 << 20).then_some(Self {
            width,
            height,
            scale,
            bytes,
        })
    }
}

impl Shell {
    fn open_panel(&mut self, qh: &QueueHandle<Self>) {
        if self.fonts.is_none() || self.bar.is_some() {
            return;
        }
        let Some(background) = self.surfaces.first() else {
            return;
        };
        let layer = self.layers.create_layer_surface(
            qh,
            self.compositor.create_surface(qh),
            Layer::Top,
            Some("workspace-panel"),
            Some(&background.output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, PANEL_HEIGHT.into());
        layer.set_exclusive_zone(PANEL_HEIGHT.into());
        layer.commit();
        self.bar = Some(Bar {
            interactive: false,
            surface: Surface {
                output: background.output.clone(),
                scale: background.scale,
                layer,
                configured: None,
                committed: None,
                presented: false,
            },
        });
        self.panel.reset();
    }

    fn close_panel(&mut self) {
        self.dismiss();
        self.bar = None;
        self.entered = false;
        self.panel.reset();
    }

    fn draw_panel(&mut self) -> Result<()> {
        self.pending.retain(Slot::has_active_buffers);
        let Some(bar) = &mut self.bar else {
            return Ok(());
        };
        let surface = &mut bar.surface;
        let wl = surface.layer.wl_surface();
        let interactive =
            self.panel.focus.is_some() || self.popup.is_some() && self.keyboard.is_some();
        if interactive != bar.interactive {
            surface.layer.set_keyboard_interactivity(if interactive {
                KeyboardInteractivity::Exclusive
            } else {
                KeyboardInteractivity::None
            });
            surface.layer.commit();
            bar.interactive = interactive;
        }
        let Some((width, _)) = surface.configured else {
            return Ok(());
        };
        let scale = if wl.version() >= 3 { surface.scale } else { 1 };
        let size = Size::new((width, PANEL_HEIGHT.into()), scale)
            .filter(|_| width >= 160)
            .filter(|_| (1..=4).contains(&scale))
            .ok_or("Unsupported panel size")?;
        if self.pending.len() >= 2 || (!self.panel.dirty && surface.committed == Some(size)) {
            return Ok(());
        }
        let mut pool = SlotPool::new(size.bytes.next_multiple_of(64), &self.shm)?;
        let (buffer, canvas) =
            pool.create_buffer(size.width, size.height, size.width * 4, Format::Xrgb8888)?;
        self.panel
            .paint(canvas, size, self.fonts.as_ref().ok_or("No panel fonts")?)
            .ok_or("Invalid panel canvas")?;
        if wl.version() >= 3 {
            wl.set_buffer_scale(scale)
        }
        buffer.attach_to(wl)?;
        wl.damage(0, 0, width as i32, PANEL_HEIGHT.into());
        surface.layer.commit();
        surface.committed = Some(size);
        self.pending.push(buffer.slot());
        Ok(())
    }

    fn draw(
        &mut self,
        qh: &QueueHandle<Self>,
        busy: &mut Vec<(WlSurface, Slot)>,
        graphite: &mut bool,
    ) -> Result<()> {
        // Keep counting outstanding buffers even after output removal. A
        // release wakes the event loop and allows the latest size to proceed.
        busy.retain(|(_, slot)| slot.has_active_buffers());
        let mut image = None;
        for surface in &mut self.surfaces {
            let wl = surface.layer.wl_surface();
            let scale = if wl.version() >= 3 { surface.scale } else { 1 };
            let Some(size) = surface.configured.and_then(|dims| Size::new(dims, scale)) else {
                continue;
            };
            if surface.committed == Some(size)
                || busy.len() >= MAX_OUTPUTS * 2
                || busy.iter().filter(|(owner, _)| owner == wl).count() >= 2
            {
                continue;
            }
            // Decode once for all pending outputs, then drop the RGB pixels
            // before blocking. A failed asset stays disabled for this session.
            if image.is_none() && !*graphite {
                image = wallpaper::load().ok();
                *graphite = image.is_none();
            }
            let mut pool = SlotPool::new(size.bytes.next_multiple_of(64), &self.shm)?;
            let (buffer, canvas) =
                pool.create_buffer(size.width, size.height, size.width * 4, Format::Xrgb8888)?;
            wallpaper::paint(
                canvas,
                size.width as usize,
                size.height as usize,
                image.as_ref(),
            );
            if wl.version() >= 3 {
                wl.set_buffer_scale(scale);
            }
            buffer.attach_to(wl)?;
            wl.damage(0, 0, size.width / scale, size.height / scale);
            if surface.committed.is_none() {
                wl.frame(qh, FrameCallbackData(wl.clone()));
            }
            surface.layer.commit();
            surface.committed = Some(size);
            // Unmap the immutable pool now. Wayland retains the backing
            // storage and SCTK defers buffer destruction until release.
            busy.push((wl.clone(), buffer.slot()));
        }
        Ok(())
    }
}

impl OutputHandler for Shell {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        if self.surfaces.len() >= MAX_OUTPUTS {
            return;
        }
        let layer = self.layers.create_layer_surface(
            qh,
            self.compositor.create_surface(qh),
            Layer::Background,
            Some("workspace-shell"),
            Some(&output),
        );
        // Empty input, default keyboard interactivity (none), no reserved space.
        layer
            .wl_surface()
            .set_input_region(Some(self.input.wl_region()));
        layer.set_size(0, 0);
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_exclusive_zone(-1);
        layer.commit();
        self.surfaces.push(Surface {
            scale: self
                .outputs
                .info(&output)
                .map_or(1, |info| info.scale_factor),
            output,
            layer,
            configured: None,
            committed: None,
            presented: false,
        });
        self.open_panel(qh);
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        if let Some(info) = self.outputs.info(&output) {
            for surface in self
                .surfaces
                .iter_mut()
                .chain(self.bar.iter_mut().map(|b| &mut b.surface))
                .filter(|s| s.output == output)
            {
                surface.scale = info.scale_factor;
            }
        }
    }

    fn output_destroyed(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        self.surfaces.retain(|s| s.output != output);
        if self
            .bar
            .as_ref()
            .is_some_and(|b| b.surface.output == output)
        {
            self.close_panel()
        }
        self.open_panel(qh);
    }
}

impl LayerShellHandler for Shell {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        if self.popup.as_ref().is_some_and(|p| &p.layer == layer) {
            self.dismiss()
        }
        self.surfaces.retain(|s| &s.layer != layer);
        if self.bar.as_ref().is_some_and(|b| &b.surface.layer == layer) {
            self.close_panel()
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        // SCTK acknowledges every serial before this callback.
        if let Some(popup) = &mut self.popup
            && &popup.layer == layer
        {
            popup.configured = Some(configure.new_size);
        }
        if let Some(bar) = &mut self.bar
            && &bar.surface.layer == layer
        {
            if bar.surface.configured.map(|v| v.0) != Some(configure.new_size.0) {
                self.popup = None;
                self.panel.open = false;
                self.panel.reset()
            }
            bar.surface.configured = Some(configure.new_size);
        }
        if let Some(surface) = self.surfaces.iter_mut().find(|s| &s.layer == layer) {
            if surface.configured != Some(configure.new_size)
                && let Some(popup) = &mut self.popup
            {
                popup.menu.dismiss = true
            }
            surface.configured = Some(configure.new_size);
        }
    }
}

impl CompositorHandler for Shell {
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, wl: &WlSurface, _: u32) {
        if let Some(surface) = self
            .surfaces
            .iter_mut()
            .find(|s| s.layer.wl_surface() == wl)
            && surface.committed.is_some()
        {
            surface.presented = true;
        }
    }
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        wl: &WlSurface,
        scale: i32,
    ) {
        if let Some(surface) = self
            .surfaces
            .iter_mut()
            .find(|s| s.layer.wl_surface() == wl)
        {
            surface.scale = scale;
        }
        if let Some(bar) = &mut self.bar
            && bar.surface.layer.wl_surface() == wl
        {
            bar.surface.scale = scale
        }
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

impl ShmHandler for Shell {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ProvidesRegistryState for Shell {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState,];
}
delegate_registry!(Shell);
delegate_dispatch2!(Shell);

#[test]
fn bounded_physical_buffer_dimensions() {
    assert_eq!(Size::new((1920, 1080), 2).unwrap().bytes, 33_177_600);
    for (w, h, s) in [
        (0, 1, 1),
        (1, 1, 0),
        (1, 1, -1),
        (8193, 4, 1),
        (4096, 4096, 1),
        (u32::MAX, 8, 1),
        (1920, 1080, i32::MAX),
    ] {
        assert_eq!(Size::new((w, h), s), None);
    }
}

#[cfg(test)]
mod fixtures;

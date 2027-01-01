//! Optional, supervised Layer Shell client. No ambient display discovery.
#![forbid(unsafe_code)]

use desktop_session::{Channel, Message, NO_LAYER_SHELL};
use rustix::event::{PollFd, PollFlags, poll};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, FrameCallbackData, Region},
    delegate_dispatch2, delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::client::{
        Connection, QueueHandle,
        globals::registry_queue_init,
        protocol::{
            wl_output::{Transform, WlOutput},
            wl_shm::Format,
            wl_surface::WlSurface,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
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
    // All surfaces share one immutable transparent pixel. Each attachment
    // gets its own wl_buffer and release event, never a writable busy canvas.
    let mut pool = SlotPool::new(64, &shm)?;
    let pixel = pool.new_slot(4)?;
    pool.canvas(&pixel)
        .ok_or("Cannot initialize shell pixel")?
        .fill(0);
    let mut shell = Shell {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        input: Region::new(&compositor)?,
        compositor,
        layers,
        shm,
        surfaces: Vec::new(),
    };
    let mut ready = false;
    let mut active = false;
    loop {
        queue.dispatch_pending(&mut shell)?;
        match channel.receive()? {
            Some(Message::Shutdown) => {
                drop(shell);
                drop(pool);
                queue.flush()?;
                return Ok(ExitCode::SUCCESS);
            }
            Some(Message::Active) if ready && !active => active = true,
            Some(_) => return Err("Unexpected supervisor message".into()),
            None => {}
        }
        for surface in &mut shell.surfaces {
            if surface.phase == Phase::Configured {
                let buffer = pool.create_buffer_in(&pixel, 1, 1, 4, Format::Argb8888)?;
                let wl = surface.layer.wl_surface();
                buffer.attach_to(wl)?;
                wl.damage(0, 0, 1, 1);
                wl.frame(&qh, FrameCallbackData(wl.clone()));
                surface.layer.commit();
                // SCTK defers active buffer destruction until wl_buffer.release.
                surface.phase = Phase::Committed;
            }
            if !ready && surface.phase == Phase::Presented {
                channel.send(Message::Ready)?;
                ready = true;
            }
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
            result => {
                result?;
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

struct Shell {
    registry: RegistryState,
    outputs: OutputState,
    compositor: CompositorState,
    layers: LayerShell,
    shm: Shm,
    input: Region,
    surfaces: Vec<Surface>,
}

struct Surface {
    output: WlOutput,
    layer: LayerSurface,
    phase: Phase,
}

#[derive(PartialEq)]
enum Phase {
    Initial,
    Configured,
    Committed,
    Presented,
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
            Layer::Bottom,
            Some("workspace-shell"),
            Some(&output),
        );
        // Empty input, default keyboard interactivity (none), no reserved space.
        layer
            .wl_surface()
            .set_input_region(Some(self.input.wl_region()));
        layer.set_size(1, 1);
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.commit();
        self.surfaces.push(Surface {
            output,
            layer,
            phase: Phase::Initial,
        });
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.surfaces.retain(|s| s.output != output);
    }
}

impl LayerShellHandler for Shell {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.surfaces.retain(|s| &s.layer != layer);
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        _: LayerSurfaceConfigure,
        _: u32,
    ) {
        // SCTK acknowledges every serial before this callback. Suggested sizes
        // and output scale changes do not change the fixed transparent content.
        if let Some(surface) = self.surfaces.iter_mut().find(|s| &s.layer == layer)
            && surface.phase == Phase::Initial
        {
            surface.phase = Phase::Configured;
        }
    }
}

impl CompositorHandler for Shell {
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, wl: &WlSurface, _: u32) {
        if let Some(surface) = self
            .surfaces
            .iter_mut()
            .find(|s| s.layer.wl_surface() == wl)
            && surface.phase == Phase::Committed
        {
            surface.phase = Phase::Presented;
        }
    }
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlSurface,
        _: i32,
    ) {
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
    registry_handlers![OutputState,];
}
delegate_registry!(Shell);
delegate_dispatch2!(Shell);

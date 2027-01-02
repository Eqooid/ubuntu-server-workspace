//! The panel lends its temporary keyboard focus to a pointer-enabled overlay.
use super::{
    Anchor, Format, Layer, LayerSurface, Proxy, QueueHandle, Result, Shell, Size, Slot, SlotPool,
    WaylandSurface, launcher::Launcher,
};
use std::time::{Duration, Instant};

pub(super) struct Popup {
    pub layer: LayerSurface,
    pub menu: Launcher,
    pub configured: Option<(u32, u32)>,
    requested: (u32, u32),
    scale: i32,
    deadline: Instant,
}

impl Popup {
    pub fn timeout(&self) -> Option<rustix::event::Timespec> {
        (self.scale == 0).then(|| {
            self.deadline
                .saturating_duration_since(Instant::now())
                .try_into()
                .unwrap()
        })
    }
}

impl Shell {
    pub(super) fn dismiss(&mut self) {
        if self.popup.take().is_some() {
            self.panel.open = false;
            self.panel.dirty = true;
            self.refocus = true;
        }
    }

    pub(super) fn launcher_failed(&mut self) {
        self.dismiss();
        self.panel.cancel();
        self.panel.unavailable = true;
        self.panel.dirty = true;
    }

    pub(super) fn open_launcher(&mut self, qh: &QueueHandle<Self>) -> Result<()> {
        let bar = &self.bar.as_ref().ok_or("Missing panel")?.surface;
        let (width, _) = bar.configured.ok_or("Waiting for panel")?;
        let (_, height) = self
            .surfaces
            .iter()
            .find(|s| s.output == bar.output)
            .and_then(|s| s.configured)
            .ok_or("Missing output")?;
        let menu = Launcher::open(width, height).ok_or("Insufficient space")?;
        let layer = self.layers.create_layer_surface(
            qh,
            self.compositor.create_surface(qh),
            Layer::Overlay,
            Some("workspace-applications"),
            Some(&bar.output),
        );
        let requested = menu.dimensions();
        layer.set_anchor(Anchor::TOP | Anchor::LEFT);
        layer.set_exclusive_zone(-1);
        layer.set_margin(36, 0, 0, 6);
        layer.set_size(requested.0, requested.1);
        layer.commit();
        self.popup = Some(Popup {
            layer,
            menu,
            configured: None,
            requested,
            scale: 0,
            deadline: Instant::now() + Duration::from_secs(2),
        });
        self.panel.cancel();
        self.panel.unavailable = false;
        self.panel.open = true;
        self.panel.dirty = true;
        Ok(())
    }

    pub(super) fn draw_launcher(&mut self) -> Result<()> {
        self.menu_slots.retain(Slot::has_active_buffers);
        let Some(p) = &mut self.popup else {
            return Ok(());
        };
        if p.scale == 0 && Instant::now() >= p.deadline {
            return Err("Launcher configure timeout".into());
        }
        let Some(configured) = p.configured else {
            return Ok(());
        };
        let wl = p.layer.wl_surface();
        let scale = if wl.version() >= 3 {
            self.bar.as_ref().ok_or("Missing panel")?.surface.scale
        } else {
            1
        };
        let dims = p.menu.dimensions();
        if p.requested != dims {
            p.layer.set_size(dims.0, dims.1);
            p.requested = dims;
        }
        if self.menu_slots.len() >= 2 || (!p.menu.dirty && p.scale == scale) {
            return Ok(());
        }
        if configured.0 != dims.0 || !(1..=4).contains(&scale) {
            return Err("Unsupported launcher geometry".into());
        }
        let size = Size::new(dims, scale).ok_or("Unsupported launcher size")?;
        let mut pool = SlotPool::new(size.bytes.next_multiple_of(64), &self.shm)?;
        let (buffer, canvas) =
            pool.create_buffer(size.width, size.height, size.width * 4, Format::Argb8888)?;
        p.menu
            .paint(canvas, scale, self.fonts.as_ref().ok_or("Missing fonts")?)
            .ok_or("Invalid launcher canvas")?;
        if wl.version() >= 3 {
            wl.set_buffer_scale(scale)
        }
        buffer.attach_to(wl)?;
        wl.damage(0, 0, dims.0 as i32, dims.1 as i32);
        p.layer.commit();
        self.menu_slots.push(buffer.slot());
        p.scale = scale;
        Ok(())
    }
}

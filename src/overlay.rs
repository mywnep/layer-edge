use anyhow::{Context, Result, bail, ensure};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            EventLoop,
            channel::{Channel, Event},
        },
        calloop_wayland_source::WaylandSource,
        client::{
            Connection, QueueHandle,
            globals::registry_queue_init,
            protocol::{
                wl_output::{Transform, WlOutput},
                wl_shm::Format,
                wl_surface::WlSurface,
            },
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};

use crate::{config::Color, monitor::Display};

pub fn run(states: Channel<Display>) -> Result<()> {
    let connection = Connection::connect_to_env().context("无法连接 Wayland 会话")?;
    let (globals, queue) = registry_queue_init(&connection)?;
    let qh = queue.handle();
    let compositor = CompositorState::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;
    let mut pool = SlotPool::new(4096, &shm)?;
    let mut app = Overlay {
        registry: RegistryState::new(&globals),
        outputs: OutputState::new(&globals, &qh),
        shell: LayerShell::bind(&globals, &qh).context("合成器不支持 zwlr_layer_shell_v1")?,
        empty_input: Region::new(&compositor)?,
        compositor,
        shm,
        height: 0,
        strips: Vec::new(),
        color: Some(Color::CLEAR),
    };

    let mut events = EventLoop::<Overlay>::try_new()?;
    WaylandSource::new(connection, queue)
        .insert(events.handle())
        .map_err(|e| e.error)?;
    events
        .handle()
        .insert_source(states, move |event, _, app| match event {
            Event::Msg(display) => app.update(&qh, display),
            Event::Closed => app.color = None,
        })
        .map_err(|e| e.error)?;

    loop {
        events.dispatch(None, &mut app)?;
        let Some(color) = app.color else {
            bail!("输入法状态监听线程已退出");
        };
        for strip in &mut app.strips {
            strip.draw(&mut pool, color)?;
        }
    }
}

struct Overlay {
    registry: RegistryState,
    outputs: OutputState,
    shell: LayerShell,
    compositor: CompositorState,
    empty_input: Region,
    shm: Shm,
    height: u32,
    strips: Vec<Strip>,
    color: Option<Color>,
}

struct Strip {
    output: WlOutput,
    layer: LayerSurface,
    size: Option<(u32, u32)>,
    painted: Option<Color>,
}

impl Strip {
    fn draw(&mut self, pool: &mut SlotPool, color: Color) -> Result<()> {
        // Layer shell forbids attaching a buffer before the first configure.
        let Some((width, height)) = self.size else {
            return Ok(());
        };
        if self.painted == Some(color) {
            return Ok(());
        }
        let width = i32::try_from(width)?;
        let height = i32::try_from(height)?;
        let stride = width.checked_mul(4).context("指示线宽度超出范围")?;
        ensure!(stride.checked_mul(height).is_some(), "指示线尺寸超出范围");
        let (buffer, pixels) = pool.create_buffer(width, height, stride, Format::Argb8888)?;
        pixels.as_chunks_mut::<4>().0.fill(color.pixel());
        let surface = self.layer.wl_surface();
        buffer.attach_to(surface)?;
        surface.damage(0, 0, width, height);
        self.layer.commit();
        self.painted = Some(color);
        Ok(())
    }
}

impl Overlay {
    fn update(&mut self, qh: &QueueHandle<Self>, display: Display) {
        let color = if display.color.0[3] == 0 {
            Color::CLEAR
        } else {
            display.color
        };
        let previous = self.color.replace(color);
        let resized = self.height != display.height;
        self.height = display.height;
        if color == Color::CLEAR {
            // Remove the surfaces completely while the indicator is hidden.
            self.strips.clear();
        } else if previous == Some(Color::CLEAR) {
            for output in self.outputs.outputs() {
                self.add_strip(qh, output);
            }
        } else if resized {
            for strip in &mut self.strips {
                strip.layer.set_size(0, self.height);
                strip.layer.commit();
            }
        }
    }

    fn add_strip(&mut self, qh: &QueueHandle<Self>, output: WlOutput) {
        // The first State reply can arrive before the output's initial done event.
        if self.strips.iter().any(|strip| strip.output == output) {
            return;
        }
        let surface = self.compositor.create_surface(qh);
        surface.set_input_region(Some(self.empty_input.wl_region()));
        let layer = self.shell.create_layer_surface(
            qh,
            surface,
            Layer::Overlay,
            Some("layer-edge"),
            Some(&output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, self.height);
        // Ignore other panels' exclusive zones and never reserve any work area.
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        layer.commit();
        self.strips.push(Strip {
            output,
            layer,
            size: None,
            painted: None,
        });
    }
}

impl OutputHandler for Overlay {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }

    fn new_output(&mut self, _: &Connection, qh: &QueueHandle<Self>, output: WlOutput) {
        if self.color != Some(Color::CLEAR) {
            self.add_strip(qh, output);
        }
    }

    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlOutput) {}

    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, output: WlOutput) {
        self.strips.retain(|strip| strip.output != output);
    }
}

impl LayerShellHandler for Overlay {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, layer: &LayerSurface) {
        self.strips.retain(|strip| &strip.layer != layer);
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        layer: &LayerSurface,
        configure: LayerSurfaceConfigure,
        _: u32,
    ) {
        let Some(strip) = self.strips.iter_mut().find(|s| &s.layer == layer) else {
            return;
        };
        let (mut width, height) = configure.new_size;
        if width == 0 {
            width = self
                .outputs
                .info(&strip.output)
                .and_then(|info| info.logical_size)
                .map_or(1, |(w, _)| w.max(1) as u32);
        }
        let height = if height == 0 { self.height } else { height };
        strip.size = Some((width, height));
        strip.painted = None;
    }
}

// A flat color needs no higher-resolution detail. Use the logical dimensions
// from layer configure at buffer scale 1, including on fractional-scale outputs.
impl CompositorHandler for Overlay {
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
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlSurface, _: u32) {}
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

impl ShmHandler for Overlay {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

impl ProvidesRegistryState for Overlay {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState];
}

delegate_registry!(Overlay);
delegate_output!(Overlay);
delegate_compositor!(Overlay);
delegate_layer!(Overlay);
delegate_shm!(Overlay);

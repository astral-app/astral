use std::collections::HashMap;

use astral_layout::Frame;
use astral_layout::draw::Shape;
use wgpu::util::DeviceExt as _;

use crate::renderer::{Renderer, Screen, Target};
use crate::scene::{Ink, Layer, Step, Steps};
use crate::{packed_overlay, packed_shape};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES_PER_PIXEL: u32 = 4;

pub struct Sheet {
    pub width: u32,
    pub height: u32,
    pub premultiplied_rgba: Vec<u8>,
}

#[derive(Default)]
pub struct Sheets {
    pub glyphs: Option<Sheet>,
    pub labels: Vec<Sheet>,
    pub pictures: HashMap<String, Sheet>,
}

pub struct Canvas {
    renderer: Renderer,
    target: wgpu::Texture,
    screen: Screen,
}

fn padded_row(width: u32) -> u32 {
    (width * BYTES_PER_PIXEL).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
}

fn premultiplied([red, green, blue, alpha]: [f32; 4]) -> wgpu::Color {
    wgpu::Color {
        r: f64::from(red * alpha),
        g: f64::from(green * alpha),
        b: f64::from(blue * alpha),
        a: f64::from(alpha),
    }
}

fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn canvas_texture(width: u32, height: u32) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("astral-paint canvas"),
        size: extent(width, height),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    }
}

impl Canvas {
    pub fn new(width: u32, height: u32, scale: f32, background: [f32; 4]) -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(|error| format!("Failed to find a GPU: {error}"))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                .map_err(|error| format!("Failed to open the GPU: {error}"))?;
        let target = device.create_texture(&canvas_texture(width, height));

        let canvas = Self {
            renderer: Renderer::new(device, queue, FORMAT),
            target,
            screen: Screen {
                size: [width as f32 / scale, height as f32 / scale],
                pixels: [width, height],
                scale,
            },
        };

        canvas.paint(
            Steps::default(),
            wgpu::LoadOp::Clear(premultiplied(background)),
            None,
        );

        Ok(canvas)
    }

    fn whole(&self) -> Frame {
        let [width, height] = self.screen.size;

        [0.0, 0.0, width, height]
    }

    fn step(&self, count: usize, ink: Ink) -> Vec<Step> {
        vec![Step {
            layer: 0,
            bounds: self.whole(),
            first: 0,
            count: count as u32,
            ink,
        }]
    }

    fn paint(
        &self,
        steps: Steps,
        load: wgpu::LoadOp<wgpu::Color>,
        picture: Option<&wgpu::BindGroup>,
    ) {
        self.paint_layers(steps, &[Layer::default()], load, &|_| picture);
    }

    fn paint_layers<'a>(
        &self,
        steps: Steps,
        layers: &[Layer],
        load: wgpu::LoadOp<wgpu::Color>,
        group_of: &dyn Fn(&Ink) -> Option<&'a wgpu::BindGroup>,
    ) {
        let prepared = self.renderer.prepare(steps, layers.len());
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .renderer
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        self.renderer.draw(
            &mut encoder,
            Target { view: &view, load },
            &prepared,
            layers,
            self.screen,
            group_of,
        );
        self.renderer.queue.submit([encoder.finish()]);
    }

    fn uploaded(&self, sheet: &Sheet) -> wgpu::Texture {
        self.filled(
            self.renderer.picture_texture(sheet.width, sheet.height),
            sheet,
        )
    }

    fn shrinking(&self, sheet: &Sheet) -> wgpu::Texture {
        let texture = self.filled(
            self.renderer.shrinking_texture(sheet.width, sheet.height),
            sheet,
        );
        self.renderer.shrink(&texture);

        texture
    }

    fn filled(&self, texture: wgpu::Texture, sheet: &Sheet) -> wgpu::Texture {
        self.renderer.queue.write_texture(
            texture.as_image_copy(),
            &sheet.premultiplied_rgba,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(sheet.width * BYTES_PER_PIXEL),
                rows_per_image: Some(sheet.height),
            },
            extent(sheet.width, sheet.height),
        );

        texture
    }

    pub fn scene(&self, steps: Steps, layers: &[Layer], sheets: &Sheets) {
        let group = |sheet: &Sheet| self.renderer.picture_group(&self.uploaded(sheet));
        let glyphs = sheets.glyphs.as_ref().map(group);
        let labels: Vec<_> = sheets.labels.iter().map(group).collect();
        let pictures: HashMap<&str, _> = sheets
            .pictures
            .iter()
            .map(|(source, sheet)| {
                let group = self.renderer.picture_group(&self.shrinking(sheet));

                (source.as_str(), group)
            })
            .collect();

        self.paint_layers(steps, layers, wgpu::LoadOp::Load, &|ink| match ink {
            Ink::Glyphs => glyphs.as_ref(),
            Ink::Label(index) => labels.get(*index),
            Ink::Picture(source) => pictures.get(source.as_str()),
            Ink::Box | Ink::Hole => None,
        });
    }

    pub fn shapes(&self, shapes: &[Shape]) {
        if shapes.is_empty() {
            return;
        }

        let steps = Steps {
            list: self.step(shapes.len(), Ink::Box),
            boxes: shapes.iter().flat_map(packed_shape).collect(),
            pictures: Vec::new(),
        };

        self.paint(steps, wgpu::LoadOp::Load, None);
    }

    pub fn overlay(&self, premultiplied_rgba: &[u8]) {
        let [width, height] = self.screen.pixels;
        let texture = self.uploaded(&Sheet {
            width,
            height,
            premultiplied_rgba: premultiplied_rgba.to_vec(),
        });

        let steps = Steps {
            list: self.step(1, Ink::Label(0)),
            boxes: Vec::new(),
            pictures: packed_overlay(self.whole()).to_vec(),
        };

        self.paint(
            steps,
            wgpu::LoadOp::Load,
            Some(&self.renderer.exact_picture_group(&texture)),
        );
    }

    pub fn shaded(&self, source: &str, inputs: &[f32]) -> Result<Sheet, String> {
        let [width, height] = self.screen.pixels;
        let device = &self.renderer.device;
        let errors = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("astral-paint shader"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("astral-paint shader"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(FORMAT.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let numbers = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("astral-paint shader inputs"),
            contents: bytemuck::cast_slice(inputs),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: numbers.as_entire_binding(),
            }],
        });
        let texture = device.create_texture(&canvas_texture(width, height));
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }

        self.renderer.queue.submit([encoder.finish()]);

        if let Some(error) = pollster::block_on(errors.pop()) {
            return Err(format!("the shader does not run: {error}"));
        }

        Ok(Sheet {
            width,
            height,
            premultiplied_rgba: self.read_texture(&texture, width, height)?,
        })
    }

    pub fn read(&self) -> Result<Vec<u8>, String> {
        let [width, height] = self.screen.pixels;

        self.read_texture(&self.target, width, height)
    }

    fn read_texture(
        &self,
        texture: &wgpu::Texture,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, String> {
        let row = padded_row(width);
        let device = &self.renderer.device;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("astral-paint readback"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            extent(width, height),
        );
        self.renderer.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |mapped| {
            let _ = sender.send(mapped);
        });
        device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| format!("Failed to wait for the GPU: {error}"))?;
        receiver
            .recv()
            .map_err(|error| error.to_string())?
            .map_err(|error| format!("Failed to read the canvas: {error}"))?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|error| format!("Failed to map the canvas: {error}"))?;
        let tight = (width * BYTES_PER_PIXEL) as usize;

        Ok(mapped
            .chunks(row as usize)
            .flat_map(|line| &line[..tight])
            .copied()
            .collect())
    }
}

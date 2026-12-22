use wgpu::util::DeviceExt;

use crate::{
    LAYER_FLOATS, Rect, Shape, packed_layer, packed_overlay, packed_shape, picture_shader,
    shape_shader,
};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const BYTES_PER_PIXEL: u32 = 4;
const CORNERS: u32 = 6;

pub struct Canvas {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: wgpu::Texture,
    pixels: (u32, u32),
    points: (f32, f32),
    layer: wgpu::BindGroup,
    shapes: wgpu::RenderPipeline,
    pictures: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    layouts: Layouts,
}

fn blend() -> wgpu::BlendState {
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };

    wgpu::BlendState {
        color: over,
        alpha: over,
    }
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn buffer_entry(binding: u32, ty: wgpu::BufferBindingType) -> wgpu::BindGroupLayoutEntry {
    entry(
        binding,
        wgpu::ShaderStages::VERTEX_FRAGMENT,
        wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
    )
}

fn group_layout(
    device: &wgpu::Device,
    entries: &[wgpu::BindGroupLayoutEntry],
) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("astral-paint group"),
        entries,
    })
}

struct Layouts {
    layer: wgpu::BindGroupLayout,
    shapes: wgpu::BindGroupLayout,
    placed: wgpu::BindGroupLayout,
    picture: wgpu::BindGroupLayout,
}

impl Layouts {
    fn new(device: &wgpu::Device) -> Self {
        let storage = wgpu::BufferBindingType::Storage { read_only: true };

        Self {
            layer: group_layout(device, &[buffer_entry(0, wgpu::BufferBindingType::Uniform)]),
            shapes: group_layout(device, &[buffer_entry(0, storage)]),
            placed: group_layout(device, &[buffer_entry(1, storage)]),
            picture: group_layout(
                device,
                &[
                    entry(
                        0,
                        wgpu::ShaderStages::FRAGMENT,
                        wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                            view_dimension: wgpu::TextureViewDimension::D2,
                            multisampled: false,
                        },
                    ),
                    entry(
                        1,
                        wgpu::ShaderStages::FRAGMENT,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                ],
            ),
        }
    }
}

fn pipeline(
    device: &wgpu::Device,
    label: &str,
    source: String,
    groups: &[&wgpu::BindGroupLayout],
) -> wgpu::RenderPipeline {
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = groups.iter().copied().map(Some).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(source.into()),
    });

    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vertex_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fragment_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: FORMAT,
                blend: Some(blend()),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn storage(device: &wgpu::Device, floats: &[f32]) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("astral-paint storage"),
        contents: bytemuck::cast_slice(floats),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

fn padded_row(width: u32) -> u32 {
    (width * BYTES_PER_PIXEL).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT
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

        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("astral-paint canvas"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });

        let points = (width as f32 / scale, height as f32 / scale);
        let layouts = Layouts::new(&device);
        let shapes = pipeline(
            &device,
            "astral-paint shapes",
            shape_shader(),
            &[&layouts.layer, &layouts.shapes],
        );
        let pictures = pipeline(
            &device,
            "astral-paint pictures",
            picture_shader(),
            &[&layouts.layer, &layouts.placed, &layouts.picture],
        );
        let layer_floats: [f32; LAYER_FLOATS] = packed_layer(points.0, points.1, scale);
        let layer_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("astral-paint layer"),
            contents: bytemuck::cast_slice(&layer_floats),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let layer = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("astral-paint layer"),
            layout: &layouts.layer,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: layer_buffer.as_entire_binding(),
            }],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..wgpu::SamplerDescriptor::default()
        });

        let canvas = Self {
            device,
            queue,
            target,
            pixels: (width, height),
            points,
            layer,
            shapes,
            pictures,
            sampler,
            layouts,
        };

        canvas.pass(Some(background), |_| {});

        Ok(canvas)
    }

    fn pass(&self, clear: Option<[f32; 4]>, draw: impl FnOnce(&mut wgpu::RenderPass<'_>)) {
        let view = self
            .target
            .create_view(&wgpu::TextureViewDescriptor::default());
        let load = clear.map_or(wgpu::LoadOp::Load, |[red, green, blue, alpha]| {
            wgpu::LoadOp::Clear(wgpu::Color {
                r: f64::from(red * alpha),
                g: f64::from(green * alpha),
                b: f64::from(blue * alpha),
                a: f64::from(alpha),
            })
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("astral-paint pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });

            pass.set_bind_group(0, &self.layer, &[]);
            draw(&mut pass);
        }

        self.queue.submit([encoder.finish()]);
    }

    pub fn shapes(&self, shapes: &[Shape]) {
        if shapes.is_empty() {
            return;
        }

        let floats: Vec<f32> = shapes.iter().flat_map(packed_shape).collect();
        let buffer = storage(&self.device, &floats);
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("astral-paint shapes"),
            layout: &self.layouts.shapes,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });

        self.pass(None, |pass| {
            pass.set_pipeline(&self.shapes);
            pass.set_bind_group(1, &group, &[]);
            pass.draw(0..CORNERS, 0..shapes.len() as u32);
        });
    }

    pub fn overlay(&self, premultiplied_rgba: &[u8]) {
        let (width, height) = self.pixels;
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture_with_data(
            &self.queue,
            &wgpu::TextureDescriptor {
                label: Some("astral-paint overlay"),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            premultiplied_rgba,
        );
        let whole = Rect {
            left: 0.0,
            top: 0.0,
            width: self.points.0,
            height: self.points.1,
        };
        let buffer = storage(&self.device, &packed_overlay(whole));
        let placed = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("astral-paint overlay placement"),
            layout: &self.layouts.placed,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: buffer.as_entire_binding(),
            }],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let picture = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("astral-paint overlay picture"),
            layout: &self.layouts.picture,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });

        self.pass(None, |pass| {
            pass.set_pipeline(&self.pictures);
            pass.set_bind_group(1, &placed, &[]);
            pass.set_bind_group(2, &picture, &[]);
            pass.draw(0..CORNERS, 0..1);
        });
    }

    pub fn read(&self) -> Result<Vec<u8>, String> {
        let (width, height) = self.pixels;
        let row = padded_row(width);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("astral-paint readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        let (sender, receiver) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |mapped| {
            let _ = sender.send(mapped);
        });
        self.device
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

use std::num::NonZeroU64;

use wgpu::util::DeviceExt;

use crate::scene::{Ink, Layer, Step, Steps, is_seen, scissor_of, sources_of};

use crate::{
    GLASS, LAYER_FLOATS, MAX_REGIONS, REGION_FLOATS, SHRINK, packed_layer, picture_shader,
    shape_shader,
};

const CORNERS: u32 = 6;
const TRIANGLE: u32 = 3;
const PICTURE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const LAYER_STRIDE: usize = 256;
const BYTES_PER_FLOAT: usize = size_of::<f32>();
const LAYER_BYTES: u64 = (LAYER_FLOATS * BYTES_PER_FLOAT) as u64;
const SCREEN_FLOATS: usize = 4;

struct Layouts {
    layer: wgpu::BindGroupLayout,
    boxes: wgpu::BindGroupLayout,
    placed: wgpu::BindGroupLayout,
    picture: wgpu::BindGroupLayout,
    glass: wgpu::BindGroupLayout,
}

struct Pipelines {
    boxes: wgpu::RenderPipeline,
    holes: wgpu::RenderPipeline,
    pictures: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    shrink: wgpu::RenderPipeline,
}

pub struct Renderer {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
    layouts: Layouts,
    pipelines: Pipelines,
    linear: wgpu::Sampler,
    nearest: wgpu::Sampler,
    glass_screen: wgpu::Buffer,
    glass_regions: wgpu::Buffer,
}

pub struct Prepared {
    steps: Vec<Step>,
    instances: [wgpu::Buffer; 2],
    layers: wgpu::Buffer,
    layer_groups: Vec<wgpu::BindGroup>,
    boxes: wgpu::BindGroup,
    pictures: wgpu::BindGroup,
}

impl Prepared {
    pub fn sources(&self) -> impl Iterator<Item = &str> {
        sources_of(&self.steps)
    }
}

impl Drop for Prepared {
    fn drop(&mut self) {
        self.layers.destroy();
        self.instances.iter().for_each(wgpu::Buffer::destroy);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub size: [f32; 2],
    pub pixels: [u32; 2],
    pub scale: f32,
}

#[derive(Default)]
pub struct Backdrop(Option<wgpu::Texture>);

impl Backdrop {
    fn release(&mut self) {
        if let Some(held) = self.0.take() {
            held.destroy();
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        self.release();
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

fn picture_entries(first: u32) -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        entry(
            first,
            wgpu::ShaderStages::FRAGMENT,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            first + 1,
            wgpu::ShaderStages::FRAGMENT,
            wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        ),
    ]
}

impl Layouts {
    fn new(device: &wgpu::Device) -> Self {
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: None,
                entries,
            })
        };

        let storage = wgpu::BufferBindingType::Storage { read_only: true };
        let uniform = buffer_entry(0, wgpu::BufferBindingType::Uniform);
        let [backdrop, sampler] = picture_entries(2);

        Self {
            layer: layout(&[uniform]),
            boxes: layout(&[buffer_entry(0, storage)]),
            placed: layout(&[buffer_entry(1, storage)]),
            picture: layout(&picture_entries(0)),
            glass: layout(&[uniform, buffer_entry(1, storage), backdrop, sampler]),
        }
    }
}

fn blend(src_factor: wgpu::BlendFactor) -> wgpu::BlendState {
    let over = wgpu::BlendComponent {
        src_factor,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };

    wgpu::BlendState {
        color: over,
        alpha: over,
    }
}

struct PipelineMaker<'a> {
    device: &'a wgpu::Device,
    format: wgpu::TextureFormat,
}

impl PipelineMaker<'_> {
    fn pipeline(
        &self,
        source: String,
        groups: &[&wgpu::BindGroupLayout],
        src_factor: wgpu::BlendFactor,
    ) -> wgpu::RenderPipeline {
        let groups: Vec<Option<&wgpu::BindGroupLayout>> =
            groups.iter().copied().map(Some).collect();
        let layout = self
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: None,
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(source.into()),
            });

        self.device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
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
                        format: self.format,
                        blend: Some(blend(src_factor)),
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
}

fn whole_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn level_view(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..wgpu::TextureViewDescriptor::default()
    })
}

fn buffer_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    binding: u32,
    resource: wgpu::BindingResource<'_>,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout,
        entries: &[wgpu::BindGroupEntry { binding, resource }],
    })
}

impl Renderer {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let layouts = Layouts::new(&device);

        let maker = PipelineMaker {
            device: &device,
            format,
        };

        let over = wgpu::BlendFactor::One;

        let pipelines = Pipelines {
            boxes: maker.pipeline(shape_shader(), &[&layouts.layer, &layouts.boxes], over),
            holes: maker.pipeline(
                shape_shader(),
                &[&layouts.layer, &layouts.boxes],
                wgpu::BlendFactor::Zero,
            ),
            pictures: maker.pipeline(
                picture_shader(),
                &[&layouts.layer, &layouts.placed, &layouts.picture],
                over,
            ),
            glass: maker.pipeline(GLASS.to_owned(), &[&layouts.glass], over),
            shrink: PipelineMaker {
                device: &device,
                format: PICTURE_FORMAT,
            }
            .pipeline(SHRINK.to_owned(), &[&layouts.picture], over),
        };

        let sampler = |filter: wgpu::FilterMode, mipmaps: wgpu::MipmapFilterMode| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: mipmaps,
                ..wgpu::SamplerDescriptor::default()
            })
        };

        let linear = sampler(wgpu::FilterMode::Linear, wgpu::MipmapFilterMode::Linear);
        let nearest = sampler(wgpu::FilterMode::Nearest, wgpu::MipmapFilterMode::Nearest);

        let floats = |count: usize, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: (count * BYTES_PER_FLOAT) as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };

        let glass_screen = floats(SCREEN_FLOATS, wgpu::BufferUsages::UNIFORM);
        let glass_regions = floats(MAX_REGIONS * REGION_FLOATS, wgpu::BufferUsages::STORAGE);

        Self {
            glass_screen,
            glass_regions,
            device,
            queue,
            format,
            layouts,
            pipelines,
            linear,
            nearest,
        }
    }

    fn picture_group_with(
        &self,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layouts.picture,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        })
    }

    pub fn picture_group(&self, texture: &wgpu::Texture) -> wgpu::BindGroup {
        self.picture_group_with(&whole_view(texture), &self.linear)
    }

    pub fn exact_picture_group(&self, texture: &wgpu::Texture) -> wgpu::BindGroup {
        self.picture_group_with(&whole_view(texture), &self.nearest)
    }

    pub fn picture_texture(&self, width: u32, height: u32) -> wgpu::Texture {
        self.texture(width, height, 1)
    }

    /// A picture that `shrink` gives smaller copies, so it stays clean when drawn small.
    pub fn shrinking_texture(&self, width: u32, height: u32) -> wgpu::Texture {
        self.texture(width, height, width.max(height).max(1).ilog2() + 1)
    }

    /// Fills a picture's smaller copies from its largest one.
    pub fn shrink(&self, texture: &wgpu::Texture) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

        for level in 1..texture.mip_level_count() {
            let larger = self.picture_group_with(&level_view(texture, level - 1), &self.linear);
            let smaller = level_view(texture, level);
            let mut pass = begin_pass(
                &mut encoder,
                Target {
                    view: &smaller,
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                },
            );

            pass.set_pipeline(&self.pipelines.shrink);
            pass.set_bind_group(0, &larger, &[]);
            pass.draw(0..TRIANGLE, 0..1);
        }

        self.queue.submit([encoder.finish()]);
    }

    fn texture(&self, width: u32, height: u32, mip_level_count: u32) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: PICTURE_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    fn instances(&self, floats: &[f32], stride: usize) -> wgpu::Buffer {
        let empty = vec![0.0; stride];
        let contents = if floats.is_empty() { &empty } else { floats };

        self.device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: None,
                contents: bytemuck::cast_slice(contents),
                usage: wgpu::BufferUsages::STORAGE,
            })
    }

    pub fn prepare(&self, steps: Steps, layer_count: usize) -> Prepared {
        let boxes = self.instances(&steps.boxes, crate::SHAPE_FLOATS);
        let pictures = self.instances(&steps.pictures, crate::PICTURE_FLOATS);
        let layers = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (layer_count * LAYER_STRIDE) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let layer_groups = (0..layer_count)
            .map(|index| {
                buffer_group(
                    &self.device,
                    &self.layouts.layer,
                    0,
                    wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &layers,
                        offset: (index * LAYER_STRIDE) as u64,
                        size: NonZeroU64::new(LAYER_BYTES),
                    }),
                )
            })
            .collect();

        Prepared {
            steps: steps.list,
            layer_groups,
            boxes: buffer_group(
                &self.device,
                &self.layouts.boxes,
                0,
                boxes.as_entire_binding(),
            ),
            pictures: buffer_group(
                &self.device,
                &self.layouts.placed,
                1,
                pictures.as_entire_binding(),
            ),
            instances: [boxes, pictures],
            layers,
        }
    }

    fn write_layers(&self, prepared: &Prepared, layers: &[Layer], screen: Screen) {
        let stride = LAYER_STRIDE / BYTES_PER_FLOAT;
        let mut floats = vec![0.0f32; layers.len() * stride];

        for (slot, layer) in floats.chunks_mut(stride).zip(layers) {
            slot[..LAYER_FLOATS].copy_from_slice(&packed_layer(screen.size, layer, screen.scale));
        }

        self.queue
            .write_buffer(&prepared.layers, 0, bytemuck::cast_slice(&floats));
    }

    pub fn draw<'a, 'group>(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: Target<'_>,
        prepared: &'a Prepared,
        layers: &[Layer],
        screen: Screen,
        group_of: &dyn Fn(&Ink) -> Option<&'group wgpu::BindGroup>,
    ) -> Vec<&'a str> {
        self.write_layers(prepared, layers, screen);

        let scissors: Vec<_> = layers
            .iter()
            .map(|layer| scissor_of(layer, screen.size, screen.pixels, screen.scale))
            .collect();
        let mut painted = Vec::new();
        let mut current_layer = None;
        let mut current_ink = None;
        let mut pass = begin_pass(encoder, target);

        for step in &prepared.steps {
            let (Some(layer), Some(Some(scissor))) =
                (layers.get(step.layer), scissors.get(step.layer))
            else {
                continue;
            };

            let group = group_of(&step.ink);

            if (!step.ink.is_box() && group.is_none()) || !is_seen(step, layer, screen.size) {
                continue;
            }

            if let Ink::Picture(source) = &step.ink {
                painted.push(source.as_str());
            }

            let kind = (step.ink.is_box(), step.ink == Ink::Hole);

            if current_ink != Some(kind) {
                current_ink = Some(kind);

                let (pipeline, content) = match kind {
                    (true, true) => (&self.pipelines.holes, &prepared.boxes),
                    (true, false) => (&self.pipelines.boxes, &prepared.boxes),
                    _ => (&self.pipelines.pictures, &prepared.pictures),
                };

                pass.set_pipeline(pipeline);
                pass.set_bind_group(1, content, &[]);
            }

            if current_layer != Some(step.layer) {
                current_layer = Some(step.layer);
                pass.set_bind_group(0, &prepared.layer_groups[step.layer], &[]);
                pass.set_scissor_rect(scissor.left, scissor.top, scissor.width, scissor.height);
            }

            if let Some(group) = group {
                pass.set_bind_group(2, group, &[]);
            }

            pass.draw(0..CORNERS, step.first..step.first + step.count);
        }

        painted
    }

    pub fn draw_glass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::Texture,
        backdrop: &mut Backdrop,
        regions: &[f32],
        scale: f32,
    ) {
        let count = (regions.len() / REGION_FLOATS).min(MAX_REGIONS);

        if count == 0 {
            return;
        }

        let copy = self.backdrop_for(backdrop, target);
        let screen: [f32; SCREEN_FLOATS] = [
            target.width() as f32,
            target.height() as f32,
            count as f32,
            scale,
        ];

        self.queue
            .write_buffer(&self.glass_screen, 0, bytemuck::cast_slice(&screen));
        self.queue.write_buffer(
            &self.glass_regions,
            0,
            bytemuck::cast_slice(&regions[..count * REGION_FLOATS]),
        );

        let seen = copy.create_view(&wgpu::TextureViewDescriptor::default());
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layouts.glass,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.glass_screen.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: self.glass_regions.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&seen),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::Sampler(&self.linear),
                },
            ],
        });

        encoder.copy_texture_to_texture(
            target.as_image_copy(),
            copy.as_image_copy(),
            target.size(),
        );

        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut pass = begin_pass(
            encoder,
            Target {
                view: &view,
                load: wgpu::LoadOp::Load,
            },
        );

        pass.set_pipeline(&self.pipelines.glass);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..CORNERS, 0..count as u32);
    }

    fn backdrop_for<'a>(
        &self,
        backdrop: &'a mut Backdrop,
        target: &wgpu::Texture,
    ) -> &'a wgpu::Texture {
        let fits = backdrop
            .0
            .as_ref()
            .is_some_and(|held| held.size() == target.size());

        if !fits {
            backdrop.release();
        }

        backdrop.0.get_or_insert_with(|| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: target.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        })
    }
}

#[derive(Clone, Copy)]
pub struct Target<'a> {
    pub view: &'a wgpu::TextureView,
    pub load: wgpu::LoadOp<wgpu::Color>,
}

fn begin_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    Target { view, load }: Target<'_>,
) -> wgpu::RenderPass<'a> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
        })],
        ..wgpu::RenderPassDescriptor::default()
    })
}

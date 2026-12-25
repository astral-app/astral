use std::rc::Rc;

use astral_layout::Frame;
use astral_layout::draw::{Label, Scroller, Shape};
use astral_paint::renderer::{Prepared, Screen, Target};

use astral_paint::scene::{
    Ink, Layer, PlacedGlyph, PlacedLabel, Scrolled, TextInk, place_layers, steps,
};

use wasm_bindgen::prelude::*;
use web_sys::HtmlCanvasElement;

use crate::Shared;
use crate::labels::Setting;

const LAYER_NUMBERS: usize = 6;
const SCROLLED_NUMBERS: usize = 4;

struct Scene {
    prepared: Prepared,
    scrollers: Vec<Scroller>,
    layers: Vec<Layer>,
    screen: Screen,
    label_groups: Vec<wgpu::BindGroup>,
}

struct Words<'a> {
    shared: &'a Shared,
    setting: Setting<'a>,
}

impl TextInk for Words<'_> {
    fn glyphs(&mut self, label: &Label, frame: Frame) -> Option<Vec<PlacedGlyph>> {
        if self.setting.right_to_left || self.setting.pack.is_some() {
            return None;
        }

        self.shared.glyphs.borrow_mut().layout(
            &self.shared.renderer,
            &self.shared.page,
            label,
            frame,
        )
    }

    fn label(&mut self, label: &Label, frame: Frame, scale: f32) -> Option<PlacedLabel> {
        self.shared.labels.borrow_mut().place(
            &self.shared.renderer,
            &self.setting,
            label,
            frame,
            scale,
        )
    }

    fn source(&mut self, uri: &str) -> Option<String> {
        self.shared.page.source(uri)
    }
}

#[wasm_bindgen]
pub struct Painter {
    shared: Rc<Shared>,
    surface: wgpu::Surface<'static>,
    size: [u32; 2],
    scene: Option<Scene>,
}

fn scrolled(numbers: &[f32]) -> Vec<Scrolled> {
    let (places, _) = numbers.as_chunks::<SCROLLED_NUMBERS>();

    places
        .iter()
        .map(|&[left, top, sideways, down]| Scrolled {
            offset: [left, top],
            stretch: [sideways, down],
        })
        .collect()
}

fn surface_config(
    format: wgpu::TextureFormat,
    [width, height]: [u32; 2],
    copied: wgpu::TextureUsages,
) -> wgpu::SurfaceConfiguration {
    wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | copied,
        format,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width,
        height,
        present_mode: wgpu::PresentMode::Fifo,
        desired_maximum_frame_latency: 2,
        alpha_mode: wgpu::CompositeAlphaMode::PreMultiplied,
        view_formats: Vec::new(),
    }
}

fn frame_of(surface: &wgpu::Surface<'_>) -> Option<wgpu::SurfaceTexture> {
    match surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(frame)
        | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => Some(frame),
        _ => None,
    }
}

impl Painter {
    pub(crate) fn new(shared: Rc<Shared>, canvas: HtmlCanvasElement) -> Option<Self> {
        let surface = shared
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .ok()?;

        Some(Self {
            shared,
            surface,
            size: [0, 0],
            scene: None,
        })
    }

    fn resize(&mut self, size: [u32; 2]) {
        if self.size != size {
            self.size = size;
            self.surface.configure(
                &self.shared.renderer.device,
                &surface_config(
                    self.shared.renderer.format,
                    size,
                    wgpu::TextureUsages::COPY_SRC,
                ),
            );
        }
    }
}

#[wasm_bindgen]
impl Painter {
    #[allow(clippy::too_many_arguments)]
    pub fn load(
        &mut self,
        shapes: &str,
        scrollers: &str,
        size: &[f64],
        places: &[f32],
        hidden: Vec<String>,
        right_to_left: bool,
        pack: Option<String>,
    ) -> Result<Vec<String>, String> {
        let shapes: Vec<Shape> = serde_json::from_str(shapes).map_err(|error| error.to_string())?;
        let scrollers: Vec<Scroller> =
            serde_json::from_str(scrollers).map_err(|error| error.to_string())?;

        let &[width, height, scale] = size else {
            return Err("a screen has a width, a height and a scale".to_owned());
        };

        let pixels = [width, height].map(|side| ((side * scale).ceil() as u32).max(1));
        let [width, height, scale] = [width, height, scale].map(|number| number as f32);

        self.resize(pixels);
        self.shared.labels.borrow_mut().trim();
        self.shared.glyphs.borrow_mut().trim();

        let mut words = Words {
            shared: &self.shared,
            setting: Setting {
                page: &self.shared.page,
                right_to_left,
                pack: pack.as_deref(),
            },
        };

        let steps = steps(&shapes, &hidden, &mut words, scale);
        let mut missing: Vec<String> = steps
            .sources()
            .filter(|source| !self.shared.has_picture(source))
            .map(str::to_owned)
            .collect();

        missing.sort_unstable();
        missing.dedup();

        let renderer = &self.shared.renderer;
        let mut labels = self.shared.labels.borrow_mut();

        labels.upload(&renderer.queue);
        self.scene = Some(Scene {
            prepared: renderer.prepare(steps, scrollers.len() + 1),
            layers: place_layers(&scrollers, &scrolled(places), scale),
            scrollers,
            screen: Screen {
                size: [width, height],
                pixels,
                scale,
            },
            label_groups: (0..)
                .map_while(|page| labels.group(page).cloned())
                .collect(),
        });

        Ok(missing)
    }

    pub fn sources(&self) -> Vec<String> {
        self.scene
            .iter()
            .flat_map(|scene| scene.prepared.sources())
            .map(str::to_owned)
            .collect()
    }

    pub fn scroll(&mut self, places: &[f32]) {
        if let Some(scene) = &mut self.scene {
            scene.layers = place_layers(&scene.scrollers, &scrolled(places), scene.screen.scale);
        }
    }

    pub fn paint(&mut self, regions: &[f32]) -> Vec<String> {
        let Some(scene) = &self.scene else {
            return Vec::new();
        };

        let Some(frame) = frame_of(&self.surface) else {
            return Vec::new();
        };

        let renderer = &self.shared.renderer;
        let pictures = self.shared.pictures.borrow();
        let glyphs = self.shared.glyphs.borrow().group.clone();

        let group_of = |ink: &Ink| match ink {
            Ink::Picture(source) => pictures.get(source).map(|picture| &picture.group),
            Ink::Glyphs => Some(&glyphs),
            Ink::Label(page) => scene.label_groups.get(*page),
            Ink::Box | Ink::Hole => None,
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = renderer
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let moving = renderer
            .draw(
                &mut encoder,
                Target {
                    view: &view,
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                },
                &scene.prepared,
                &scene.layers,
                scene.screen,
                &group_of,
            )
            .into_iter()
            .filter(|source| self.shared.is_moving(source))
            .map(str::to_owned)
            .collect();

        renderer.draw_glass(
            &mut encoder,
            &frame.texture,
            &mut self.shared.backdrop.borrow_mut(),
            regions,
            scene.screen.scale,
        );
        renderer.queue.submit([encoder.finish()]);
        renderer.queue.present(frame);
        moving
    }

    pub fn copy(&self, photo: HtmlCanvasElement, left: i32, top: i32) -> bool {
        let size = [photo.width(), photo.height()];
        let renderer = &self.shared.renderer;

        if self.scene.is_none() || size.contains(&0) {
            return false;
        }

        let Ok(target) = self
            .shared
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(photo))
        else {
            return false;
        };

        target.configure(
            &renderer.device,
            &surface_config(renderer.format, size, wgpu::TextureUsages::COPY_DST),
        );

        let (Some(from), Some(to)) = (frame_of(&self.surface), frame_of(&target)) else {
            return false;
        };

        let start = [left.max(0), top.max(0)];
        let landing = [start[0] - left, start[1] - top];
        let extent = [0, 1].map(|axis| {
            (self.size[axis] as i32 - start[axis]).min(size[axis] as i32 - landing[axis])
        });

        if extent.iter().all(|side| *side > 0) {
            let at = |[x, y]: [i32; 2]| wgpu::Origin3d {
                x: x as u32,
                y: y as u32,
                z: 0,
            };

            let mut encoder = renderer
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());

            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    origin: at(start),
                    ..from.texture.as_image_copy()
                },
                wgpu::TexelCopyTextureInfo {
                    origin: at(landing),
                    ..to.texture.as_image_copy()
                },
                wgpu::Extent3d {
                    width: extent[0] as u32,
                    height: extent[1] as u32,
                    depth_or_array_layers: 1,
                },
            );
            renderer.queue.submit([encoder.finish()]);
        }

        renderer.queue.present(to);
        true
    }

    pub fn layers(&self) -> Vec<f32> {
        let Some(scene) = &self.scene else {
            return Vec::new();
        };

        let [width, height] = scene.screen.size;
        let screen = [0.0, 0.0, width, height];
        let mut numbers = Vec::with_capacity(scene.layers.len() * LAYER_NUMBERS);

        for layer in &scene.layers {
            numbers.extend(layer.shift);
            numbers.extend(layer.clip.unwrap_or(screen));
        }

        numbers
    }
}

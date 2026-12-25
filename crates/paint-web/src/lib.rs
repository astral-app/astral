#![cfg(target_arch = "wasm32")]

mod glyphs;
mod labels;
mod painter;
mod tool;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

use astral_paint::renderer::{Backdrop, Renderer};
use js_sys::Function;
use wasm_bindgen::prelude::*;
use web_sys::{HtmlCanvasElement, ImageBitmap};

use crate::glyphs::GlyphAtlas;
use crate::labels::LabelAtlas;
use crate::painter::Painter;
use crate::tool::{Page, SendFunction};

struct Picture {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

pub(crate) struct Shared {
    pub renderer: Renderer,
    pub instance: wgpu::Instance,
    pub page: Page,
    pub glyphs: RefCell<GlyphAtlas>,
    pub labels: RefCell<LabelAtlas>,
    pub backdrop: RefCell<Backdrop>,
    pictures: RefCell<HashMap<String, Picture>>,
    moving: RefCell<HashSet<String>>,
}

impl Shared {
    pub fn has_picture(&self, source: &str) -> bool {
        self.pictures.borrow().contains_key(source)
    }

    pub fn is_moving(&self, source: &str) -> bool {
        self.moving.borrow().contains(source)
    }
}

pub(crate) fn upload(
    queue: &wgpu::Queue,
    source: wgpu::ExternalImageSource,
    top: u32,
    texture: &wgpu::Texture,
    height: u32,
) {
    let origin = wgpu::Origin3d { x: 0, y: top, z: 0 };

    queue.copy_external_image_to_texture(
        &wgpu::CopyExternalImageSourceInfo {
            source,
            origin: wgpu::Origin2d { x: 0, y: top },
            flip_y: false,
        },
        wgpu::CopyExternalImageDestInfo {
            texture,
            mip_level: 0,
            origin,
            aspect: wgpu::TextureAspect::All,
            color_space: wgpu::PredefinedColorSpace::Srgb,
            premultiplied_alpha: true,
        },
        wgpu::Extent3d {
            width: texture.width(),
            height,
            depth_or_array_layers: 1,
        },
    );
}

#[wasm_bindgen]
pub struct Gpu(Rc<Shared>);

#[wasm_bindgen]
impl Gpu {
    pub async fn open(
        tool: Function,
        source: Function,
        failed: Function,
        lost: Function,
    ) -> Option<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions::default())
            .await
            .ok()?;
        let failed = SendFunction::new(failed);
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|error| failed.call(&error.to_string()))
            .ok()?;
        let lost = SendFunction::new(lost);
        let reported = failed.clone();

        device.on_uncaptured_error(Arc::new(move |error: wgpu::Error| {
            reported.call(&error.to_string());
        }));
        device.set_device_lost_callback(move |_, reason| lost.call(&reason));

        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let renderer = Renderer::new(device, queue, tool::preferred_format());

        if let Some(rejected) = scope.pop().await {
            failed.call(&rejected.to_string());

            return None;
        }

        Some(Self(Rc::new(Shared {
            glyphs: RefCell::new(GlyphAtlas::new(&renderer)),
            labels: RefCell::new(LabelAtlas::default()),
            backdrop: RefCell::default(),
            pictures: RefCell::default(),
            moving: RefCell::default(),
            page: Page::new(tool, source),
            instance,
            renderer,
        })))
    }

    pub fn painter(&self, canvas: HtmlCanvasElement) -> Option<Painter> {
        Painter::new(Rc::clone(&self.0), canvas)
    }

    pub fn has_picture(&self, source: &str) -> bool {
        self.0.has_picture(source)
    }

    pub fn picture(&self, source: String, bitmap: ImageBitmap) {
        let renderer = &self.0.renderer;
        let (width, height) = (bitmap.width(), bitmap.height());
        let mut pictures = self.0.pictures.borrow_mut();
        let picture = pictures.entry(source).or_insert_with(|| {
            let texture = renderer.shrinking_texture(width, height);

            Picture {
                group: renderer.picture_group(&texture),
                texture,
            }
        });

        if (picture.texture.width(), picture.texture.height()) == (width, height) {
            upload(
                &renderer.queue,
                wgpu::ExternalImageSource::ImageBitmap(bitmap),
                0,
                &picture.texture,
                height,
            );
            renderer.shrink(&picture.texture);
        }
    }

    pub fn forget(&self, source: &str) {
        self.0.moving.borrow_mut().remove(source);

        if let Some(picture) = self.0.pictures.borrow_mut().remove(source) {
            picture.texture.destroy();
        }
    }

    pub fn moves(&self, source: String) {
        self.0.moving.borrow_mut().insert(source);
    }

    pub fn clear_text(&self) {
        self.0.glyphs.borrow_mut().clear();
        self.0.labels.borrow_mut().clear();
    }
}

use std::ffi::{CStr, c_void};

use ash::khr::{android_surface, surface, swapchain};
use ash::prelude::VkResult;
use ash::{Device, Entry, Instance, vk};

const CORNERS: &CStr = c"vs_main";
const POINTS: &CStr = c"fs_main";
const NUMBERS_BYTES: u64 = 96;
const FEWEST_IMAGES: u32 = 2;
const NEVER: u64 = u64::MAX;
const LONGEST_WAIT_NS: u64 = 1_000_000_000;

/// The pictures of a window of one size, and what draws into them.
#[derive(Default)]
struct Pictures {
    size: vk::Extent2D,
    chain: vk::SwapchainKHR,
    views: Vec<vk::ImageView>,
    frames: Vec<vk::Framebuffer>,
    drawn: Vec<vk::Semaphore>,
}

/// What a shader needs whatever the size of its window is.
#[derive(Default)]
struct Program {
    pass: vk::RenderPass,
    numbers_layout: vk::DescriptorSetLayout,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    pool: vk::DescriptorPool,
    numbers: vk::DescriptorSet,
    buffer: vk::Buffer,
    memory: vk::DeviceMemory,
}

#[derive(Default)]
struct Turn {
    pool: vk::CommandPool,
    commands: vk::CommandBuffer,
    ready: vk::Semaphore,
    done: vk::Fence,
}

struct Screen {
    _entry: Entry,
    instance: Instance,
    surfaces: surface::Instance,
    surface: vk::SurfaceKHR,
}

impl Drop for Screen {
    fn drop(&mut self) {
        unsafe {
            self.surfaces.destroy_surface(self.surface, None);
            self.instance.destroy_instance(None);
        }
    }
}

struct Chip {
    physical: vk::PhysicalDevice,
    family: u32,
}

/// A window a shader is drawn into with Vulkan.
pub struct Canvas {
    device: Device,
    queue: vk::Queue,
    swapchains: swapchain::Device,
    chip: Chip,
    format: vk::SurfaceFormatKHR,
    program: Program,
    turn: Turn,
    pictures: Pictures,
    screen: Screen,
}

fn said(doing: &'static str) -> impl Fn(vk::Result) -> String {
    move |error| format!("Failed to {doing}: {error}")
}

fn open_screen(window: *mut c_void) -> Result<Screen, String> {
    let entry = unsafe { Entry::load() }.map_err(|error| error.to_string())?;
    let version = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_1);
    let extensions = [surface::NAME.as_ptr(), android_surface::NAME.as_ptr()];
    let wanted = vk::InstanceCreateInfo::default()
        .application_info(&version)
        .enabled_extension_names(&extensions);
    let instance = unsafe { entry.create_instance(&wanted, None) }.map_err(said("start Vulkan"))?;

    let mut screen = Screen {
        surfaces: surface::Instance::new(&entry, &instance),
        surface: vk::SurfaceKHR::null(),
        instance,
        _entry: entry,
    };

    let windows = android_surface::Instance::new(&screen._entry, &screen.instance);
    let shown = vk::AndroidSurfaceCreateInfoKHR::default().window(window.cast());
    screen.surface =
        unsafe { windows.create_android_surface(&shown, None) }.map_err(said("open the window"))?;

    Ok(screen)
}

fn family_of(screen: &Screen, physical: vk::PhysicalDevice) -> Option<u32> {
    let families = unsafe {
        screen
            .instance
            .get_physical_device_queue_family_properties(physical)
    };

    (0..).zip(families).find_map(|(index, family)| {
        let shows = unsafe {
            screen
                .surfaces
                .get_physical_device_surface_support(physical, index, screen.surface)
        };

        (family.queue_flags.contains(vk::QueueFlags::GRAPHICS) && shows == Ok(true))
            .then_some(index)
    })
}

fn choose_chip(screen: &Screen) -> Result<Chip, String> {
    let found = unsafe { screen.instance.enumerate_physical_devices() }
        .map_err(said("list the graphics chips"))?;

    found
        .into_iter()
        .filter(|physical| {
            let facts = unsafe { screen.instance.get_physical_device_properties(*physical) };

            facts.api_version >= vk::API_VERSION_1_1
                && facts.device_type != vk::PhysicalDeviceType::CPU
        })
        .find_map(|physical| family_of(screen, physical).map(|family| Chip { physical, family }))
        .ok_or_else(|| "no graphics chip has Vulkan 1.1 for this window".to_owned())
}

fn choose_format(screen: &Screen, chip: &Chip) -> Result<vk::SurfaceFormatKHR, String> {
    let formats = unsafe {
        screen
            .surfaces
            .get_physical_device_surface_formats(chip.physical, screen.surface)
    }
    .map_err(said("read the window's formats"))?;

    formats
        .into_iter()
        .find(|entry| entry.format == vk::Format::R8G8B8A8_UNORM)
        .ok_or_else(|| "the window takes no RGBA picture".to_owned())
}

fn open_device(screen: &Screen, chip: &Chip) -> Result<Device, String> {
    let priorities = [1.0];
    let queues = [vk::DeviceQueueCreateInfo::default()
        .queue_family_index(chip.family)
        .queue_priorities(&priorities)];
    let extensions = [swapchain::NAME.as_ptr()];
    let wanted = vk::DeviceCreateInfo::default()
        .queue_create_infos(&queues)
        .enabled_extension_names(&extensions);

    unsafe { screen.instance.create_device(chip.physical, &wanted, None) }
        .map_err(said("open the graphics chip"))
}

impl Canvas {
    /// Prepares a window for a SPIR-V program, or says why Vulkan can't draw it.
    pub fn new(window: *mut c_void, program: &[u32]) -> Result<Self, String> {
        let screen = open_screen(window)?;
        let chip = choose_chip(&screen)?;
        let format = choose_format(&screen, &chip)?;
        let device = open_device(&screen, &chip)?;

        let mut canvas = Self {
            queue: unsafe { device.get_device_queue(chip.family, 0) },
            swapchains: swapchain::Device::new(&screen.instance, &device),
            device,
            chip,
            format,
            program: Program::default(),
            turn: Turn::default(),
            pictures: Pictures::default(),
            screen,
        };

        canvas.prepare_turn().map_err(said("prepare drawing"))?;
        canvas.prepare_pass().map_err(said("prepare the picture"))?;
        canvas.prepare_numbers()?;
        canvas
            .prepare_pipeline(program)
            .map_err(said("compile the shader"))?;
        canvas.fit()?;

        Ok(canvas)
    }

    fn prepare_turn(&mut self) -> VkResult<()> {
        let pool = vk::CommandPoolCreateInfo::default()
            .flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER)
            .queue_family_index(self.chip.family);
        let started = vk::FenceCreateInfo::default().flags(vk::FenceCreateFlags::SIGNALED);

        unsafe {
            self.turn.pool = self.device.create_command_pool(&pool, None)?;
            let wanted = vk::CommandBufferAllocateInfo::default()
                .command_pool(self.turn.pool)
                .command_buffer_count(1);
            self.turn.commands = self.device.allocate_command_buffers(&wanted)?[0];
            self.turn.ready = self
                .device
                .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?;
            self.turn.done = self.device.create_fence(&started, None)?;
        }

        Ok(())
    }

    fn prepare_pass(&mut self) -> VkResult<()> {
        let pictures = [vk::AttachmentDescription::default()
            .format(self.format.format)
            .samples(vk::SampleCountFlags::TYPE_1)
            .load_op(vk::AttachmentLoadOp::DONT_CARE)
            .store_op(vk::AttachmentStoreOp::STORE)
            .stencil_load_op(vk::AttachmentLoadOp::DONT_CARE)
            .stencil_store_op(vk::AttachmentStoreOp::DONT_CARE)
            .initial_layout(vk::ImageLayout::UNDEFINED)
            .final_layout(vk::ImageLayout::PRESENT_SRC_KHR)];
        let drawn = [
            vk::AttachmentReference::default().layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
        ];
        let steps = [vk::SubpassDescription::default()
            .pipeline_bind_point(vk::PipelineBindPoint::GRAPHICS)
            .color_attachments(&drawn)];
        let waits = [vk::SubpassDependency::default()
            .src_subpass(vk::SUBPASS_EXTERNAL)
            .src_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_stage_mask(vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)];
        let pass = vk::RenderPassCreateInfo::default()
            .attachments(&pictures)
            .subpasses(&steps)
            .dependencies(&waits);

        self.program.pass = unsafe { self.device.create_render_pass(&pass, None) }?;

        Ok(())
    }

    fn memory_for(&self, needs: &vk::MemoryRequirements) -> Option<u32> {
        let kinds = unsafe {
            self.screen
                .instance
                .get_physical_device_memory_properties(self.chip.physical)
        };

        let wanted = vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT;

        (0..)
            .zip(kinds.memory_types_as_slice())
            .find(|(index, kind)| {
                needs.memory_type_bits & (1 << index) != 0 && kind.property_flags.contains(wanted)
            })
            .map(|(index, _)| index)
    }

    fn prepare_numbers(&mut self) -> Result<(), String> {
        let failed = said("make room for the shader's numbers");
        let wanted = vk::BufferCreateInfo::default()
            .size(NUMBERS_BYTES)
            .usage(vk::BufferUsageFlags::UNIFORM_BUFFER);
        let buffer = unsafe { self.device.create_buffer(&wanted, None) }.map_err(&failed)?;
        self.program.buffer = buffer;

        let needs = unsafe { self.device.get_buffer_memory_requirements(buffer) };
        let kind = self
            .memory_for(&needs)
            .ok_or("no memory is shared with the graphics chip")?;
        let room = vk::MemoryAllocateInfo::default()
            .allocation_size(needs.size)
            .memory_type_index(kind);

        unsafe {
            self.program.memory = self.device.allocate_memory(&room, None).map_err(&failed)?;
            self.device
                .bind_buffer_memory(buffer, self.program.memory, 0)
                .map_err(&failed)?;
        }

        self.point_to_numbers().map_err(failed)
    }

    fn point_to_numbers(&mut self) -> VkResult<()> {
        let slots = [vk::DescriptorSetLayoutBinding::default()
            .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
            .descriptor_count(1)
            .stage_flags(vk::ShaderStageFlags::FRAGMENT | vk::ShaderStageFlags::VERTEX)];
        let layout = vk::DescriptorSetLayoutCreateInfo::default().bindings(&slots);
        let sizes = [vk::DescriptorPoolSize::default()
            .ty(vk::DescriptorType::UNIFORM_BUFFER)
            .descriptor_count(1)];
        let pool = vk::DescriptorPoolCreateInfo::default()
            .max_sets(1)
            .pool_sizes(&sizes);

        unsafe {
            self.program.numbers_layout =
                self.device.create_descriptor_set_layout(&layout, None)?;
            self.program.pool = self.device.create_descriptor_pool(&pool, None)?;
            let layouts = [self.program.numbers_layout];
            let wanted = vk::DescriptorSetAllocateInfo::default()
                .descriptor_pool(self.program.pool)
                .set_layouts(&layouts);
            self.program.numbers = self.device.allocate_descriptor_sets(&wanted)?[0];
            let held = [vk::DescriptorBufferInfo::default()
                .buffer(self.program.buffer)
                .range(NUMBERS_BYTES)];
            let write = vk::WriteDescriptorSet::default()
                .dst_set(self.program.numbers)
                .descriptor_type(vk::DescriptorType::UNIFORM_BUFFER)
                .buffer_info(&held);
            self.device.update_descriptor_sets(&[write], &[]);
        }

        Ok(())
    }

    fn prepare_pipeline(&mut self, program: &[u32]) -> VkResult<()> {
        let layouts = [self.program.numbers_layout];
        let layout = vk::PipelineLayoutCreateInfo::default().set_layouts(&layouts);
        let code = vk::ShaderModuleCreateInfo::default().code(program);

        unsafe {
            self.program.layout = self.device.create_pipeline_layout(&layout, None)?;
            let module = self.device.create_shader_module(&code, None)?;
            let made = self.pipeline_of(module);
            self.device.destroy_shader_module(module, None);
            self.program.pipeline = made?;
        }

        Ok(())
    }

    fn pipeline_of(&self, module: vk::ShaderModule) -> VkResult<vk::Pipeline> {
        let stage = |stage, name| {
            vk::PipelineShaderStageCreateInfo::default()
                .stage(stage)
                .module(module)
                .name(name)
        };

        let stages = [
            stage(vk::ShaderStageFlags::VERTEX, CORNERS),
            stage(vk::ShaderStageFlags::FRAGMENT, POINTS),
        ];
        let corners = vk::PipelineVertexInputStateCreateInfo::default();
        let shape = vk::PipelineInputAssemblyStateCreateInfo::default()
            .topology(vk::PrimitiveTopology::TRIANGLE_LIST);
        let area = vk::PipelineViewportStateCreateInfo::default()
            .viewport_count(1)
            .scissor_count(1);
        let filling = vk::PipelineRasterizationStateCreateInfo::default().line_width(1.0);
        let samples = vk::PipelineMultisampleStateCreateInfo::default()
            .rasterization_samples(vk::SampleCountFlags::TYPE_1);
        let colors = [vk::PipelineColorBlendAttachmentState::default()
            .color_write_mask(vk::ColorComponentFlags::RGBA)];
        let blending = vk::PipelineColorBlendStateCreateInfo::default().attachments(&colors);
        let changing = [vk::DynamicState::VIEWPORT, vk::DynamicState::SCISSOR];
        let dynamic = vk::PipelineDynamicStateCreateInfo::default().dynamic_states(&changing);
        let wanted = vk::GraphicsPipelineCreateInfo::default()
            .stages(&stages)
            .vertex_input_state(&corners)
            .input_assembly_state(&shape)
            .viewport_state(&area)
            .rasterization_state(&filling)
            .multisample_state(&samples)
            .color_blend_state(&blending)
            .dynamic_state(&dynamic)
            .layout(self.program.layout)
            .render_pass(self.program.pass);

        unsafe {
            self.device
                .create_graphics_pipelines(vk::PipelineCache::null(), &[wanted], None)
        }
        .map(|made| made[0])
        .map_err(|(_, error)| error)
    }

    fn facts(&self) -> VkResult<vk::SurfaceCapabilitiesKHR> {
        unsafe {
            self.screen
                .surfaces
                .get_physical_device_surface_capabilities(self.chip.physical, self.screen.surface)
        }
    }

    /// Makes pictures of the window's present size.
    fn fit(&mut self) -> Result<(), String> {
        let facts = self.facts().map_err(said("measure the window"))?;
        let blend = [
            vk::CompositeAlphaFlagsKHR::PRE_MULTIPLIED,
            vk::CompositeAlphaFlagsKHR::INHERIT,
        ]
        .into_iter()
        .find(|flag| facts.supported_composite_alpha.contains(*flag))
        .ok_or("the window can't be see-through")?;

        let most = if facts.max_image_count == 0 {
            u32::MAX
        } else {
            facts.max_image_count
        };

        let turned = if facts
            .supported_transforms
            .contains(vk::SurfaceTransformFlagsKHR::IDENTITY)
        {
            vk::SurfaceTransformFlagsKHR::IDENTITY
        } else {
            facts.current_transform
        };

        let old = std::mem::take(&mut self.pictures);
        let wanted = vk::SwapchainCreateInfoKHR::default()
            .surface(self.screen.surface)
            .min_image_count(FEWEST_IMAGES.max(facts.min_image_count).min(most))
            .image_format(self.format.format)
            .image_color_space(self.format.color_space)
            .image_extent(facts.current_extent)
            .image_array_layers(1)
            .image_usage(vk::ImageUsageFlags::COLOR_ATTACHMENT)
            .image_sharing_mode(vk::SharingMode::EXCLUSIVE)
            .pre_transform(turned)
            .composite_alpha(blend)
            .present_mode(vk::PresentModeKHR::FIFO)
            .clipped(true)
            .old_swapchain(old.chain);
        let made = unsafe { self.swapchains.create_swapchain(&wanted, None) };
        self.forget(&old);
        self.pictures.chain = made.map_err(said("make pictures for the window"))?;
        self.pictures.size = facts.current_extent;

        self.frame_pictures()
            .map_err(said("frame the window's pictures"))
    }

    fn frame_pictures(&mut self) -> VkResult<()> {
        let images = unsafe { self.swapchains.get_swapchain_images(self.pictures.chain) }?;

        for image in images {
            let whole = vk::ImageSubresourceRange::default()
                .aspect_mask(vk::ImageAspectFlags::COLOR)
                .level_count(1)
                .layer_count(1);
            let view = vk::ImageViewCreateInfo::default()
                .image(image)
                .view_type(vk::ImageViewType::TYPE_2D)
                .format(self.format.format)
                .subresource_range(whole);

            unsafe {
                let view = self.device.create_image_view(&view, None)?;
                self.pictures.views.push(view);
                let views = [view];
                let frame = vk::FramebufferCreateInfo::default()
                    .render_pass(self.program.pass)
                    .attachments(&views)
                    .width(self.pictures.size.width)
                    .height(self.pictures.size.height)
                    .layers(1);
                self.pictures
                    .frames
                    .push(self.device.create_framebuffer(&frame, None)?);
                self.pictures.drawn.push(
                    self.device
                        .create_semaphore(&vk::SemaphoreCreateInfo::default(), None)?,
                );
            }
        }

        Ok(())
    }

    fn forget(&self, pictures: &Pictures) {
        unsafe {
            let _ = self.device.device_wait_idle();

            for frame in &pictures.frames {
                self.device.destroy_framebuffer(*frame, None);
            }

            for view in &pictures.views {
                self.device.destroy_image_view(*view, None);
            }

            for semaphore in &pictures.drawn {
                self.device.destroy_semaphore(*semaphore, None);
            }

            self.swapchains.destroy_swapchain(pictures.chain, None);
        }
    }

    fn write_numbers(&self, inputs: &[f32]) -> VkResult<()> {
        let bytes = size_of_val(inputs).min(NUMBERS_BYTES as usize);

        unsafe {
            let room = self.device.map_memory(
                self.program.memory,
                0,
                NUMBERS_BYTES,
                vk::MemoryMapFlags::empty(),
            )?;
            std::ptr::copy_nonoverlapping(inputs.as_ptr().cast::<u8>(), room.cast(), bytes);
            self.device.unmap_memory(self.program.memory);
        }

        Ok(())
    }

    fn record(&self, frame: vk::Framebuffer) -> VkResult<()> {
        let commands = self.turn.commands;
        let size = self.pictures.size;
        let area = vk::Rect2D::default().extent(size);
        let once = vk::CommandBufferBeginInfo::default()
            .flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT);
        let pass = vk::RenderPassBeginInfo::default()
            .render_pass(self.program.pass)
            .framebuffer(frame)
            .render_area(area);
        let shown = vk::Viewport::default()
            .width(size.width as f32)
            .height(size.height as f32)
            .max_depth(1.0);

        unsafe {
            self.device.begin_command_buffer(commands, &once)?;
            self.device
                .cmd_begin_render_pass(commands, &pass, vk::SubpassContents::INLINE);
            self.device.cmd_bind_pipeline(
                commands,
                vk::PipelineBindPoint::GRAPHICS,
                self.program.pipeline,
            );
            self.device.cmd_bind_descriptor_sets(
                commands,
                vk::PipelineBindPoint::GRAPHICS,
                self.program.layout,
                0,
                &[self.program.numbers],
                &[],
            );
            self.device.cmd_set_viewport(commands, 0, &[shown]);
            self.device.cmd_set_scissor(commands, 0, &[area]);
            self.device.cmd_draw(commands, 3, 1, 0, 0);
            self.device.cmd_end_render_pass(commands);
            self.device.end_command_buffer(commands)
        }
    }

    fn show(&self, inputs: &[f32]) -> VkResult<()> {
        let done = [self.turn.done];
        let ready = [self.turn.ready];
        let commands = [self.turn.commands];
        let stages = [vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT];
        let chains = [self.pictures.chain];

        unsafe {
            self.device.wait_for_fences(&done, true, LONGEST_WAIT_NS)?;
            let (index, _) = self.swapchains.acquire_next_image(
                self.pictures.chain,
                NEVER,
                self.turn.ready,
                vk::Fence::null(),
            )?;
            let place = index as usize;
            let drawn = [self.pictures.drawn[place]];
            self.write_numbers(inputs)?;
            self.record(self.pictures.frames[place])?;
            self.device.reset_fences(&done)?;
            let work = vk::SubmitInfo::default()
                .wait_semaphores(&ready)
                .wait_dst_stage_mask(&stages)
                .command_buffers(&commands)
                .signal_semaphores(&drawn);
            self.device
                .queue_submit(self.queue, &[work], self.turn.done)?;
            let indices = [index];
            let picture = vk::PresentInfoKHR::default()
                .wait_semaphores(&drawn)
                .swapchains(&chains)
                .image_indices(&indices);
            self.swapchains.queue_present(self.queue, &picture)?;
        }

        Ok(())
    }

    /// Draws one picture; `false` once the window is gone.
    pub fn draw(&mut self, inputs: &[f32]) -> bool {
        let Ok(facts) = self.facts() else {
            return false;
        };

        if facts.current_extent != self.pictures.size && self.fit().is_err() {
            return false;
        }

        match self.show(inputs) {
            Err(vk::Result::ERROR_OUT_OF_DATE_KHR) => self.fit().is_ok(),
            shown => shown.is_ok(),
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        let pictures = std::mem::take(&mut self.pictures);
        self.forget(&pictures);

        unsafe {
            self.device.destroy_pipeline(self.program.pipeline, None);
            self.device
                .destroy_pipeline_layout(self.program.layout, None);
            self.device.destroy_descriptor_pool(self.program.pool, None);
            self.device
                .destroy_descriptor_set_layout(self.program.numbers_layout, None);
            self.device.destroy_buffer(self.program.buffer, None);
            self.device.free_memory(self.program.memory, None);
            self.device.destroy_render_pass(self.program.pass, None);
            self.device.destroy_fence(self.turn.done, None);
            self.device.destroy_semaphore(self.turn.ready, None);
            self.device.destroy_command_pool(self.turn.pool, None);
            self.device.destroy_device(None);
        }
    }
}

//! Our own Vulkan device, handed to FFmpeg, with only the two queues used: one graphics +
//! compute and one encode (each queue costs ~2.9 MB on this card; FFmpeg's own device opens
//! 14, and a second encode queue froze 4 of 12 runs, 2026-11-10). The screen's and the
//! pointer's buffers are imported by dma-buf, and one compute pass (`shader/nv12.comp`)
//! paints both into FFmpeg's NV12 picture. Its objects live as long as the program.

use crate::enc::{Picture, Target};
use crate::kms::Plane;
use ash::vk::Handle as _;
use ash::{ext, khr, vk};
use drm::buffer::DrmFourcc;
use ffmpeg_sys_next as ff;
use std::ffi::{CStr, c_char};
use std::fs::File;
use std::os::fd::IntoRawFd;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// What FFmpeg's encoder and our pass need (the list proven in the 2026-11-10 spike).
const EXTENSIONS: [&CStr; 10] = [
    khr::push_descriptor::NAME,
    ext::physical_device_drm::NAME,
    khr::external_memory_fd::NAME,
    ext::external_memory_dma_buf::NAME,
    ext::image_drm_format_modifier::NAME,
    khr::external_semaphore_fd::NAME,
    khr::video_queue::NAME,
    khr::video_encode_queue::NAME,
    khr::video_encode_h265::NAME,
    khr::video_maintenance1::NAME,
];
/// Imported buffers kept: niri's two screen buffers, the pointer's, and room for niri
/// handing new ones (it did, 24 in 20 s once).
const KEEP: usize = 8;
const SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/nv12.spv"));
const COLOR: vk::ImageSubresourceRange = vk::ImageSubresourceRange { aspect_mask: vk::ImageAspectFlags::COLOR, base_mip_level: 0, level_count: 1, base_array_layer: 0, layer_count: 1 };

struct Import {
    ino: u64,
    image: vk::Image,
    memory: vk::DeviceMemory,
    view: vk::ImageView,
    width: u32,
    height: u32,
    /// Used once already: its layout is ours (GENERAL), not undefined.
    acquired: bool,
    used: u64,
}

pub struct Gpu {
    /// Our device as FFmpeg holds it, for `enc::Encoder::new`.
    pub ffmpeg: *mut ff::AVBufferRef,
    _entry: ash::Entry,
    device: ash::Device,
    gfx: u32,
    queue: vk::Queue,
    memory_fd: khr::external_memory_fd::Device,
    push: khr::push_descriptor::Device,
    layout: vk::PipelineLayout,
    pipeline: vk::Pipeline,
    sampler: vk::Sampler,
    cmd: vk::CommandBuffer,
    fence: vk::Fence,
    imports: Vec<Import>,
    uses: u64,
    /// The R8 (Y) and R8G8 (CbCr) views of each pool picture FFmpeg has handed us.
    planes: Vec<(vk::Image, vk::ImageView, vk::ImageView)>,
}

fn vk_err(what: &str) -> impl Fn(vk::Result) -> String + '_ {
    move |e| format!("{what}: {e}")
}

impl Gpu {
    /// The device on `card` (the card driving the screen).
    pub fn new(card: &Path) -> Result<Gpu, String> {
        let rdev = std::fs::metadata(card).map_err(|e| format!("{}: {e}", card.display()))?.rdev();
        let (major, minor) = (libc::major(rdev) as i64, libc::minor(rdev) as i64);
        // SAFETY: loads the system's libvulkan, as FFmpeg would.
        let entry = unsafe { ash::Entry::load() }.map_err(|e| format!("libvulkan: {e}"))?;
        let app = vk::ApplicationInfo::default().api_version(vk::API_VERSION_1_3);
        // SAFETY: a plain instance; every Vulkan call below uses handles made here.
        unsafe {
            let instance = entry.create_instance(&vk::InstanceCreateInfo::default().application_info(&app), None).map_err(vk_err("Vulkan instance"))?;
            let pd = instance
                .enumerate_physical_devices()
                .map_err(vk_err("Vulkan devices"))?
                .into_iter()
                .find(|&pd| {
                    let mut drm = vk::PhysicalDeviceDrmPropertiesEXT::default();
                    instance.get_physical_device_properties2(pd, &mut vk::PhysicalDeviceProperties2::default().push_next(&mut drm));
                    drm.has_primary == vk::TRUE && (drm.primary_major, drm.primary_minor) == (major, minor)
                })
                .ok_or_else(|| format!("no Vulkan device for {}", card.display()))?;
            let families = instance.get_physical_device_queue_family_properties(pd);
            let find = |want: vk::QueueFlags| families.iter().position(|f| f.queue_flags.contains(want)).map(|i| i as u32);
            let gfx = find(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE).ok_or("no graphics queue")?;
            let enc = find(vk::QueueFlags::VIDEO_ENCODE_KHR).ok_or("no video encode queue")?;
            let have = instance.enumerate_device_extension_properties(pd).map_err(vk_err("device extensions"))?;
            if let Some(missing) = EXTENSIONS.iter().find(|n| !have.iter().any(|h| h.extension_name_as_c_str() == Ok(**n))) {
                return Err(format!("the driver lacks {}", missing.to_string_lossy()));
            }
            // FFmpeg keeps the feature chain (`device_features`) and the extension list for the
            // device's life, which is the program's: both are leaked on purpose.
            let names: &'static [*const c_char] = Box::leak(Vec::from(EXTENSIONS.map(CStr::as_ptr)).into_boxed_slice());
            let features = Box::leak(Box::new(
                vk::PhysicalDeviceFeatures2::default()
                    .push_next(Box::leak(Box::<vk::PhysicalDeviceVulkan11Features>::default()))
                    .push_next(Box::leak(Box::<vk::PhysicalDeviceVulkan12Features>::default()))
                    .push_next(Box::leak(Box::<vk::PhysicalDeviceVulkan13Features>::default()))
                    .push_next(Box::leak(Box::<vk::PhysicalDeviceVideoMaintenance1FeaturesKHR>::default())),
            ));
            instance.get_physical_device_features2(pd, features);
            let one = [1.0f32];
            let queues = [vk::DeviceQueueCreateInfo::default().queue_family_index(gfx).queue_priorities(&one), vk::DeviceQueueCreateInfo::default().queue_family_index(enc).queue_priorities(&one)];
            let mut info = vk::DeviceCreateInfo::default().queue_create_infos(&queues).enabled_extension_names(names);
            info.p_next = (&raw const *features).cast();
            let device = instance.create_device(pd, &info, None).map_err(vk_err("Vulkan device"))?;

            let ffmpeg = ff::av_hwdevice_ctx_alloc(ff::AVHWDeviceType::AV_HWDEVICE_TYPE_VULKAN);
            if ffmpeg.is_null() {
                return Err("av_hwdevice_ctx_alloc failed".into());
            }
            let hw = &mut *(*(*ffmpeg).data.cast::<ff::AVHWDeviceContext>()).hwctx.cast::<ff::AVVulkanDeviceContext>();
            // "system" is "C" on this platform, and a dispatchable handle is a pointer.
            hw.get_proc_addr = Some(std::mem::transmute::<vk::PFN_vkGetInstanceProcAddr, unsafe extern "C" fn(ff::VkInstance, *const c_char) -> ff::PFN_vkVoidFunction>(entry.static_fn().get_instance_proc_addr));
            hw.inst = instance.handle().as_raw() as ff::VkInstance;
            hw.phys_dev = pd.as_raw() as ff::VkPhysicalDevice;
            hw.act_dev = device.handle().as_raw() as ff::VkDevice;
            const _: () = assert!(size_of::<vk::PhysicalDeviceFeatures2>() == size_of::<ff::VkPhysicalDeviceFeatures2>());
            std::ptr::copy_nonoverlapping((&raw const *features).cast::<u8>(), (&raw mut hw.device_features).cast::<u8>(), size_of::<vk::PhysicalDeviceFeatures2>());
            hw.enabled_dev_extensions = names.as_ptr();
            hw.nb_enabled_dev_extensions = names.len() as i32;
            let g = vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE | vk::QueueFlags::TRANSFER;
            hw.qf[0] = ff::AVVulkanDeviceQueueFamily { idx: gfx as i32, num: 1, flags: g.as_raw(), video_caps: 0 };
            hw.qf[1] = ff::AVVulkanDeviceQueueFamily { idx: enc as i32, num: 1, flags: vk::QueueFlags::VIDEO_ENCODE_KHR.as_raw(), video_caps: vk::VideoCodecOperationFlagsKHR::ENCODE_H265.as_raw() as i32 };
            hw.nb_qf = 2;
            let e = ff::av_hwdevice_ctx_init(ffmpeg);
            if e < 0 {
                return Err(format!("FFmpeg on our device: {}", crate::enc::av_err(e)));
            }

            let code = ash::util::read_spv(&mut std::io::Cursor::new(SHADER)).map_err(|e| format!("shader: {e}"))?;
            let module = device.create_shader_module(&vk::ShaderModuleCreateInfo::default().code(&code), None).map_err(vk_err("shader"))?;
            let binding = |b: u32, t: vk::DescriptorType| vk::DescriptorSetLayoutBinding::default().binding(b).descriptor_type(t).descriptor_count(1).stage_flags(vk::ShaderStageFlags::COMPUTE);
            let sampled = vk::DescriptorType::COMBINED_IMAGE_SAMPLER;
            let storage = vk::DescriptorType::STORAGE_IMAGE;
            let bindings = [binding(0, sampled), binding(1, sampled), binding(2, storage), binding(3, storage)];
            let set = device.create_descriptor_set_layout(&vk::DescriptorSetLayoutCreateInfo::default().flags(vk::DescriptorSetLayoutCreateFlags::PUSH_DESCRIPTOR_KHR).bindings(&bindings), None).map_err(vk_err("set layout"))?;
            let ranges = [vk::PushConstantRange { stage_flags: vk::ShaderStageFlags::COMPUTE, offset: 0, size: 24 }];
            let layout = device.create_pipeline_layout(&vk::PipelineLayoutCreateInfo::default().set_layouts(&[set]).push_constant_ranges(&ranges), None).map_err(vk_err("pipeline layout"))?;
            let stage = vk::PipelineShaderStageCreateInfo::default().stage(vk::ShaderStageFlags::COMPUTE).module(module).name(c"main");
            let pipeline = device.create_compute_pipelines(vk::PipelineCache::null(), &[vk::ComputePipelineCreateInfo::default().stage(stage).layout(layout)], None).map_err(|(_, e)| format!("pipeline: {e}"))?[0];
            device.destroy_shader_module(module, None);
            let clamp = vk::SamplerAddressMode::CLAMP_TO_EDGE;
            let sampler = device.create_sampler(&vk::SamplerCreateInfo::default().address_mode_u(clamp).address_mode_v(clamp).address_mode_w(clamp), None).map_err(vk_err("sampler"))?;
            let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER).queue_family_index(gfx), None).map_err(vk_err("command pool"))?;
            let cmd = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1)).map_err(vk_err("command buffer"))?[0];
            let fence = device.create_fence(&vk::FenceCreateInfo::default(), None).map_err(vk_err("fence"))?;
            Ok(Gpu {
                ffmpeg,
                memory_fd: khr::external_memory_fd::Device::new(&instance, &device),
                push: khr::push_descriptor::Device::new(&instance, &device),
                queue: device.get_device_queue(gfx, 0),
                _entry: entry,
                device,
                gfx,
                layout,
                pipeline,
                sampler,
                cmd,
                fence,
                imports: Vec::new(),
                uses: 0,
                planes: Vec::new(),
            })
        }
    }

    /// Makes `plane`'s buffer readable by the pass, or finds it imported already (kept by its
    /// dma-buf inode: niri reuses two screen buffers). Returns the inode, the buffer's key;
    /// none for a format the pass cannot read (the caller says so and keeps its last picture).
    pub fn import(&mut self, plane: Plane) -> Result<Option<u64>, String> {
        let file = File::from(plane.fd);
        let ino = file.metadata().map_err(|e| format!("dma-buf: {e}"))?.ino();
        self.uses += 1;
        if let Some(known) = self.imports.iter_mut().find(|m| m.ino == ino) {
            known.used = self.uses;
            return Ok(Some(ino));
        }
        let format = match DrmFourcc::try_from(plane.format) {
            Ok(DrmFourcc::Xrgb8888 | DrmFourcc::Argb8888) => vk::Format::B8G8R8A8_UNORM,
            Ok(DrmFourcc::Xbgr8888 | DrmFourcc::Abgr8888) => vk::Format::R8G8B8A8_UNORM,
            Ok(DrmFourcc::Xrgb2101010 | DrmFourcc::Argb2101010) => vk::Format::A2R10G10B10_UNORM_PACK32,
            Ok(DrmFourcc::Xbgr2101010 | DrmFourcc::Abgr2101010) => vk::Format::A2B10G10R10_UNORM_PACK32,
            // A full-screen program's own buffer, shown straight by niri: mpv's is this
            // (2026-11-24, the 4.4 soak), and the replay ended on it.
            Ok(DrmFourcc::Xbgr16161616f | DrmFourcc::Abgr16161616f) => vk::Format::R16G16B16A16_SFLOAT,
            _ => return Ok(None),
        };
        if self.imports.len() == KEEP
            && let Some(old) = self.imports.iter().enumerate().min_by_key(|(_, m)| m.used).map(|(i, _)| i)
        {
            let m = self.imports.swap_remove(old);
            // SAFETY: every pass waits for its fence, so nothing uses the buffer now.
            unsafe {
                self.device.destroy_image_view(m.view, None);
                self.device.destroy_image(m.image, None);
                self.device.free_memory(m.memory, None);
            }
        }
        let d = &self.device;
        let layouts = [vk::SubresourceLayout { offset: plane.offset as u64, row_pitch: plane.pitch as u64, ..Default::default() }];
        let mut modifier = vk::ImageDrmFormatModifierExplicitCreateInfoEXT::default().drm_format_modifier(plane.modifier).plane_layouts(&layouts);
        let mut external = vk::ExternalMemoryImageCreateInfo::default().handle_types(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT);
        let info = vk::ImageCreateInfo::default()
            .push_next(&mut modifier)
            .push_next(&mut external)
            .image_type(vk::ImageType::TYPE_2D)
            .format(format)
            .extent(vk::Extent3D { width: plane.width, height: plane.height, depth: 1 })
            .mip_levels(1)
            .array_layers(1)
            .samples(vk::SampleCountFlags::TYPE_1)
            .tiling(vk::ImageTiling::DRM_FORMAT_MODIFIER_EXT)
            .usage(vk::ImageUsageFlags::SAMPLED);
        // SAFETY: the image, its memory and view are made from live handles; the memory import
        // takes the fd only when it succeeds (else `file` shuts it).
        unsafe {
            let image = d.create_image(&info, None).map_err(vk_err("import image"))?;
            let undo = |e: String| {
                d.destroy_image(image, None);
                e
            };
            let mut fd_props = vk::MemoryFdPropertiesKHR::default();
            self.memory_fd.get_memory_fd_properties(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT, std::os::fd::AsRawFd::as_raw_fd(&file), &mut fd_props).map_err(vk_err("dma-buf memory")).map_err(undo)?;
            let req = d.get_image_memory_requirements(image);
            let bits = req.memory_type_bits & fd_props.memory_type_bits;
            let mut import = vk::ImportMemoryFdInfoKHR::default().handle_type(vk::ExternalMemoryHandleTypeFlags::DMA_BUF_EXT).fd(std::os::fd::AsRawFd::as_raw_fd(&file));
            let mut dedicated = vk::MemoryDedicatedAllocateInfo::default().image(image);
            let alloc = vk::MemoryAllocateInfo::default().push_next(&mut import).push_next(&mut dedicated).allocation_size(req.size).memory_type_index(bits.trailing_zeros());
            let memory = d.allocate_memory(&alloc, None).map_err(vk_err("import memory")).map_err(undo)?;
            let _ = file.into_raw_fd();
            d.bind_image_memory(image, memory, 0).map_err(vk_err("bind import"))?;
            let view = d.create_image_view(&vk::ImageViewCreateInfo::default().image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(COLOR), None).map_err(vk_err("import view"))?;
            self.imports.push(Import { ino, image, memory, view, width: plane.width, height: plane.height, acquired: false, used: self.uses });
        }
        Ok(Some(ino))
    }

    /// Paints the screen (import `screen`) and the pointer (import, corner) into `pic`, the
    /// screen's size, and waits until the card is done.
    pub fn paint(&mut self, pic: &mut Picture, screen: u64, pointer: Option<(u64, i32, i32)>) -> Result<(), String> {
        let keys = [Some(screen), pointer.map(|p| p.0)];
        let find = |ino: u64| self.imports.iter().position(|m| m.ino == ino).ok_or("an import went missing");
        let s = find(screen)?;
        let p = pointer.map(|(ino, x, y)| find(ino).map(|i| (i, x, y))).transpose()?;
        let (y_view, uv_view) = self.views(pic.image())?;
        self.uses += 1;
        let (gfx, cmd, d) = (self.gfx, self.cmd, &self.device);
        let sources: Vec<&Import> = [Some(s), p.map(|p| p.0)].into_iter().flatten().map(|i| &self.imports[i]).collect();
        let (screen, (w, h)) = (&self.imports[s], (self.imports[s].width, self.imports[s].height));
        let pointer = p.map(|(i, x, y)| (&self.imports[i], x, y));
        pic.submit(|t: &Target| {
            // SAFETY: recording into our one command buffer, idle since the last fence; every
            // handle is live (imports, FFmpeg's picture and its views).
            unsafe {
                d.reset_command_buffer(cmd, vk::CommandBufferResetFlags::empty()).map_err(vk_err("reset"))?;
                d.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT)).map_err(vk_err("begin"))?;
                // Take the buffers from niri (the first use has no layout yet) and the picture
                // from FFmpeg; its old contents are thrown away, every pixel is written.
                let mut take: Vec<vk::ImageMemoryBarrier2> = sources
                    .iter()
                    .map(|m| {
                        vk::ImageMemoryBarrier2::default()
                            .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                            .dst_access_mask(vk::AccessFlags2::SHADER_SAMPLED_READ)
                            .old_layout(if m.acquired { vk::ImageLayout::GENERAL } else { vk::ImageLayout::UNDEFINED })
                            .new_layout(vk::ImageLayout::GENERAL)
                            .src_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
                            .dst_queue_family_index(gfx)
                            .image(m.image)
                            .subresource_range(COLOR)
                    })
                    .collect();
                let to = if t.queue_family == vk::QUEUE_FAMILY_IGNORED { vk::QUEUE_FAMILY_IGNORED } else { gfx };
                take.push(
                    vk::ImageMemoryBarrier2::default()
                        .src_stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)
                        .src_access_mask(t.access)
                        .dst_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                        .dst_access_mask(vk::AccessFlags2::SHADER_STORAGE_WRITE)
                        .old_layout(vk::ImageLayout::UNDEFINED)
                        .new_layout(vk::ImageLayout::GENERAL)
                        .src_queue_family_index(t.queue_family)
                        .dst_queue_family_index(to)
                        .image(t.image)
                        .subresource_range(COLOR),
                );
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&take));
                d.cmd_bind_pipeline(cmd, vk::PipelineBindPoint::COMPUTE, self.pipeline);
                let general = vk::ImageLayout::GENERAL;
                let images = [
                    vk::DescriptorImageInfo { sampler: self.sampler, image_view: screen.view, image_layout: general },
                    vk::DescriptorImageInfo { sampler: self.sampler, image_view: pointer.map_or(screen.view, |p| p.0.view), image_layout: general },
                    vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: y_view, image_layout: general },
                    vk::DescriptorImageInfo { sampler: vk::Sampler::null(), image_view: uv_view, image_layout: general },
                ];
                let writes: Vec<vk::WriteDescriptorSet> = images
                    .iter()
                    .enumerate()
                    .map(|(i, img)| {
                        let kind = if i < 2 { vk::DescriptorType::COMBINED_IMAGE_SAMPLER } else { vk::DescriptorType::STORAGE_IMAGE };
                        vk::WriteDescriptorSet::default().dst_binding(i as u32).descriptor_type(kind).image_info(std::slice::from_ref(img))
                    })
                    .collect();
                self.push.cmd_push_descriptor_set(cmd, vk::PipelineBindPoint::COMPUTE, self.layout, 0, &writes);
                let (px, py, pw, ph) = pointer.map_or((0, 0, 0, 0), |(m, x, y)| (x, y, m.width as i32, m.height as i32));
                let mut constants = [0u8; 24];
                for (i, v) in [w as i32, h as i32, px, py, pw, ph].into_iter().enumerate() {
                    constants[i * 4..i * 4 + 4].copy_from_slice(&v.to_ne_bytes());
                }
                d.cmd_push_constants(cmd, self.layout, vk::ShaderStageFlags::COMPUTE, 0, &constants);
                // One invocation paints a 2x2 block; the shader's groups are 16 x 8.
                d.cmd_dispatch(cmd, (w / 2).div_ceil(16), (h / 2).div_ceil(8), 1);
                // Hand niri's buffers back.
                let give: Vec<vk::ImageMemoryBarrier2> = sources
                    .iter()
                    .map(|m| {
                        vk::ImageMemoryBarrier2::default()
                            .src_stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)
                            .old_layout(general)
                            .new_layout(general)
                            .src_queue_family_index(gfx)
                            .dst_queue_family_index(vk::QUEUE_FAMILY_EXTERNAL)
                            .image(m.image)
                            .subresource_range(COLOR)
                    })
                    .collect();
                d.cmd_pipeline_barrier2(cmd, &vk::DependencyInfo::default().image_memory_barriers(&give));
                d.end_command_buffer(cmd).map_err(vk_err("end"))?;
                let wait = [vk::SemaphoreSubmitInfo::default().semaphore(t.semaphore).value(t.value).stage_mask(vk::PipelineStageFlags2::ALL_COMMANDS)];
                let signal = [vk::SemaphoreSubmitInfo::default().semaphore(t.semaphore).value(t.value + 1).stage_mask(vk::PipelineStageFlags2::COMPUTE_SHADER)];
                let cmds = [vk::CommandBufferSubmitInfo::default().command_buffer(cmd)];
                let submit = vk::SubmitInfo2::default().wait_semaphore_infos(&wait).command_buffer_infos(&cmds).signal_semaphore_infos(&signal);
                // FFmpeg submits on this queue too (its pool readies new pictures): its lock.
                let dev = (*self.ffmpeg).data.cast::<ff::AVHWDeviceContext>();
                let hw = (*dev).hwctx.cast::<ff::AVVulkanDeviceContext>();
                if let Some(lock) = (*hw).lock_queue {
                    lock(dev, gfx, 0);
                }
                let sent = d.queue_submit2(self.queue, &[submit], self.fence);
                if let Some(unlock) = (*hw).unlock_queue {
                    unlock(dev, gfx, 0);
                }
                sent.map_err(vk_err("submit"))
            }
        })?;
        // SAFETY: our fence, just submitted.
        unsafe {
            d.wait_for_fences(&[self.fence], true, 1_000_000_000).map_err(vk_err("colour pass"))?;
            d.reset_fences(&[self.fence]).map_err(vk_err("fence"))?;
        }
        for m in &mut self.imports {
            if keys.contains(&Some(m.ino)) {
                m.acquired = true;
                m.used = self.uses;
            }
        }
        Ok(())
    }

    /// The Y and CbCr storage views of pool picture `image` (FFmpeg's pool images already
    /// allow them: usage 0x400f, MUTABLE_FORMAT + EXTENDED_USAGE, measured 2026-11-11).
    fn views(&mut self, image: vk::Image) -> Result<(vk::ImageView, vk::ImageView), String> {
        if let Some(&(_, y, uv)) = self.planes.iter().find(|p| p.0 == image) {
            return Ok((y, uv));
        }
        let view = |format: vk::Format, aspect: vk::ImageAspectFlags| {
            let mut usage = vk::ImageViewUsageCreateInfo::default().usage(vk::ImageUsageFlags::STORAGE);
            let info = vk::ImageViewCreateInfo::default().push_next(&mut usage).image(image).view_type(vk::ImageViewType::TYPE_2D).format(format).subresource_range(vk::ImageSubresourceRange { aspect_mask: aspect, ..COLOR });
            // SAFETY: a view of FFmpeg's live pool image.
            unsafe { self.device.create_image_view(&info, None) }.map_err(vk_err("picture view"))
        };
        let (y, uv) = (view(vk::Format::R8_UNORM, vk::ImageAspectFlags::PLANE_0)?, view(vk::Format::R8G8_UNORM, vk::ImageAspectFlags::PLANE_1)?);
        self.planes.push((image, y, uv));
        Ok((y, uv))
    }
}

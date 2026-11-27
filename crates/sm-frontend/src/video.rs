//! wgpu video output: 256×H texture, nearest sampler and integer scaling
//! with letterboxing (crisp pixels, no distortion).

use std::sync::Arc;

use snes_ppu::{Frame, MAX_EXTRA, WIDTH};
use winit::window::Window;

pub struct Video {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    uv_scale: wgpu::Buffer,
    texture: wgpu::Texture,
    staging: Vec<u8>,
    width: u32,
    height: u32,
}

impl Video {
    pub async fn new(window: Arc<Window>) -> Result<Self, String> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(window.clone())));
        let surface = instance.create_surface(window.clone()).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            })
            .await
            .map_err(|e| e.to_string())?;
        log::info!("GPU: {:?}", adapter.get_info());
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("sm"),
                required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;

        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("incompatible surface")?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        // Texture at maximum size (widescreen + overscan); only the used part is sampled.
        let (tex_w, tex_h) = ((WIDTH + 2 * MAX_EXTRA) as u32, snes_ppu::MAX_HEIGHT as u32);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snes-frame"),
            size: wgpu::Extent3d { width: tex_w, height: tex_h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Bgra8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("blit"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(config.format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uv_scale = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uv-scale"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: uv_scale.as_entire_binding() },
            ],
        });
        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            bind_group,
            uv_scale,
            texture,
            staging: Vec::with_capacity((tex_w * tex_h * 4) as usize),
            width: WIDTH as u32,
            height: 224,
        })
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w > 0 && h > 0 {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
    }

    pub fn upload(&mut self, frame: &Frame) {
        self.width = frame.width() as u32;
        self.height = frame.height() as u32;
        let scale = [
            self.width as f32 / (WIDTH + 2 * MAX_EXTRA) as f32,
            self.height as f32 / snes_ppu::MAX_HEIGHT as f32,
            0.0f32,
            0.0,
        ];
        self.queue.write_buffer(&self.uv_scale, 0, bytemuck::cast_slice(&scale));
        self.staging.clear();
        self.staging.extend(frame.as_bytes());
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &self.staging,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.width * 4), rows_per_image: None },
            wgpu::Extent3d { width: self.width, height: self.height, depth_or_array_layers: 1 },
        );
    }

    /// Largest integer scale that fits the window, centered (8:7 pixel aspect).
    fn viewport(&self) -> (f32, f32, f32, f32) {
        let (w, h) = (self.config.width as f32, self.config.height as f32);
        let (sw, sh) = (self.width as f32, self.height as f32);
        let scale = (w / sw).min(h / sh).floor().max(1.0);
        let (vw, vh) = (sw * scale, sh * scale);
        (((w - vw) / 2.0).floor(), ((h - vh) / 2.0).floor(), vw, vh)
    }

    pub fn present(&mut self) {
        use wgpu::CurrentSurfaceTexture as C;
        let out = match self.surface.get_current_texture() {
            C::Success(t) => t,
            C::Suboptimal(t) => {
                self.surface.configure(&self.device, &self.config);
                t
            }
            C::Outdated | C::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return, // timeout / hidden window: skip the frame
        };
        let view = out.texture.create_view(&Default::default());
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("blit"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            let (x, y, w, h) = self.viewport();
            pass.set_viewport(x, y, w, h, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
        self.queue.submit([enc.finish()]);
        self.queue.present(out);
    }
}

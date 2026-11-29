// Draws a frame's draw list (drawing/painter.rs) with Direct3D 12, over
// whatever the frame has already, like the program's 3D view: the
// interface's quads, in order, in one instanced draw of a 4-vertex strip, and
// then the pointer, one quad with a shader of its own, in a second, through
// the frame's sRGB view, so that it blends in linear light. The font's glyphs
// are in a texture of one row, and the pointer's sprite is in another, which
// both go to the GPU once, and the frame's quads go into an upload buffer. No
// sampler reads the textures: the pixel shaders load their pixels by their
// integer coordinates, so nothing is filtered by the GPU.

use graphics::{DescriptorHeap, Frame, Gpu, TARGET_FORMAT, TARGET_SRGB_FORMAT, UploadBuffer, bytecode, create_texture, transition};
use windows_api_raw::*;
use windows_core::Result;

use crate::drawing::geometry::Point;
use crate::drawing::painter::{DrawList, Quad};
use crate::drawing::text::Fonts;
use crate::widgets::pointer::PointerSprite;

const VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsVertex.cso"));
const PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsPixel.cso"));
const POINTER_VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PointerVertex.cso"));
const POINTER_PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PointerPixel.cso"));

// Where the textures' views are in the descriptor heap.
const ATLAS_VIEW: usize = 0;
const SPRITE_VIEW: usize = 1;

pub struct Renderer {
    // For the interface's quads, through the view that stores colors as they
    // are.
    root_signature: ID3D12RootSignature,
    pipeline: ID3D12PipelineState,
    // For the pointer, through the view that encodes linear colors.
    pointer_root_signature: ID3D12RootSignature,
    pointer_pipeline: ID3D12PipelineState,
    // Kept for the descriptors of them, which the heap has.
    _atlas: ID3D12Resource,
    _sprite: ID3D12Resource,
    descriptors: DescriptorHeap,
    glyph_width: u32,
    // The pointer's sprite's width and height.
    sprite_size: (u32, u32),
    upload: Option<UploadBuffer>,
}

impl Renderer {
    // Makes the pipelines, and copies the font's glyphs and the pointer's
    // sprite to the GPU, and waits for the copies.
    pub fn new(gpu: &mut Gpu, fonts: &Fonts, pointer: &PointerSprite) -> Result<Self> {
        let font = fonts.font();
        unsafe {
            let device = gpu.device.clone();
            let (root_signature, pipeline) = make_pipeline(&device, VERTEX_SHADER, PIXEL_SHADER, TARGET_FORMAT)?;
            let (pointer_root_signature, pointer_pipeline) = make_pipeline(&device, POINTER_VERTEX_SHADER, POINTER_PIXEL_SHADER, TARGET_SRGB_FORMAT)?;
            let descriptors = DescriptorHeap::new(&device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 2, true)?;

            let (width, height, pixels) = font.atlas();
            let atlas = shader_texture(gpu, DXGI_FORMAT_R8_UNORM, (width, height), 1, &pixels, descriptors.cpu(ATLAS_VIEW))?;
            // Its view reads its colors in linear light.
            let sprite_size = pointer.size();
            let sprite = shader_texture(gpu, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB, sprite_size, 4, &pointer.texels(), descriptors.cpu(SPRITE_VIEW))?;

            Ok(Self {
                root_signature,
                pipeline,
                pointer_root_signature,
                pointer_pipeline,
                _atlas: atlas,
                _sprite: sprite,
                descriptors,
                glyph_width: font.glyph_width,
                sprite_size,
                upload: None,
            })
        }
    }

    // Records the list into the frame, over what it has: the interface's
    // quads, then the pointer. The GPU must be done with the last frame that
    // this renderer drew, whose quads the upload buffer has, which the main
    // loop's pacing and Offscreen::finish make sure of.
    pub fn draw(&mut self, gpu: &Gpu, frame: &Frame, list: &DrawList) -> Result<()> {
        unsafe {
            frame.list.SetDescriptorHeaps(&[Some(self.descriptors.heap.clone())]);
            frame.list.IASetPrimitiveTopology(D3D12_PRIMITIVE_TOPOLOGY(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP));
        }
        self.draw_quads(gpu, frame, list.quads())?;
        if let Some(at) = list.pointer() {
            self.draw_pointer(frame, at);
        }
        Ok(())
    }

    fn draw_quads(&mut self, gpu: &Gpu, frame: &Frame, quads: &[Quad]) -> Result<()> {
        if quads.is_empty() {
            return Ok(());
        }
        let bytes = size_of_val(quads);
        if self.upload.as_ref().is_none_or(|upload| upload.size < bytes) {
            // Twice as big, so that more text doesn't make a new buffer
            // every frame.
            self.upload = Some(unsafe { UploadBuffer::new(&gpu.device, (bytes * 2).max(64 * 1024))? });
        }
        let upload = self.upload.as_ref().unwrap();
        upload.write(0, quads);
        unsafe {
            let commands = &frame.list;
            frame.bind(false, None);
            commands.SetGraphicsRootSignature(&self.root_signature);
            commands.SetPipelineState(&self.pipeline);
            let constants = [(frame.width as f32).to_bits(), (frame.height as f32).to_bits(), self.glyph_width];
            commands.SetGraphicsRoot32BitConstants(0, constants.len() as u32, constants.as_ptr() as *const core::ffi::c_void, 0);
            commands.SetGraphicsRootShaderResourceView(1, upload.gpu_address(0));
            commands.SetGraphicsRootDescriptorTable(2, self.descriptors.gpu(ATLAS_VIEW));
            commands.DrawInstanced(4, quads.len() as u32, 0, 0);
        }
        Ok(())
    }

    // Draws the pointer with its sprite's top left corner at the point.
    fn draw_pointer(&self, frame: &Frame, at: Point) {
        let (left, top) = (at.x.floor(), at.y.floor());
        let (width, height) = self.sprite_size;
        // As Pointer.hlsl's constants.
        let constants = [
            (frame.width as f32).to_bits(),
            (frame.height as f32).to_bits(),
            left as i32 as u32,
            top as i32 as u32,
            (at.x - left).to_bits(),
            (at.y - top).to_bits(),
            width,
            height,
        ];
        unsafe {
            let commands = &frame.list;
            frame.bind(true, None);
            commands.SetGraphicsRootSignature(&self.pointer_root_signature);
            commands.SetPipelineState(&self.pointer_pipeline);
            commands.SetGraphicsRoot32BitConstants(0, constants.len() as u32, constants.as_ptr() as *const core::ffi::c_void, 0);
            commands.SetGraphicsRootDescriptorTable(1, self.descriptors.gpu(SPRITE_VIEW));
            commands.DrawInstanced(4, 1, 0, 0);
        }
    }
}

// A pipeline that draws triangles with the shaders, and their root signature,
// into a target of the format, over what it has, with premultiplied alpha.
unsafe fn make_pipeline(device: &ID3D12Device, vertex_shader: &[u8], pixel_shader: &[u8], format: DXGI_FORMAT) -> Result<(ID3D12RootSignature, ID3D12PipelineState)> {
    unsafe {
        let root_signature: ID3D12RootSignature = device.CreateRootSignature(0, vertex_shader)?;
        let blend = D3D12_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D12_BLEND_ONE,
            DestBlend: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D12_BLEND_OP_ADD,
            SrcBlendAlpha: D3D12_BLEND_ONE,
            DestBlendAlpha: D3D12_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D12_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D12_COLOR_WRITE_ENABLE_ALL as u8,
            ..Default::default()
        };
        let mut description = D3D12_GRAPHICS_PIPELINE_STATE_DESC {
            pRootSignature: std::mem::transmute_copy(&root_signature),
            VS: bytecode(vertex_shader),
            PS: bytecode(pixel_shader),
            BlendState: D3D12_BLEND_DESC {
                RenderTarget: [blend; 8],
                ..Default::default()
            },
            SampleMask: u32::MAX,
            RasterizerState: D3D12_RASTERIZER_DESC {
                FillMode: D3D12_FILL_MODE_SOLID,
                CullMode: D3D12_CULL_MODE_NONE,
                DepthClipEnable: true.into(),
                ..Default::default()
            },
            PrimitiveTopologyType: D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,
            NumRenderTargets: 1,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            ..Default::default()
        };
        description.RTVFormats[0] = format;
        let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&description)?;
        Ok((root_signature, pipeline))
    }
}

// A texture of the pixels, rows of `width` pixels of `pixel_bytes` each, for
// pixel shaders to read, with its view made at `view`. Copies them to the GPU,
// and waits for the copy.
unsafe fn shader_texture(gpu: &mut Gpu, format: DXGI_FORMAT, (width, height): (u32, u32), pixel_bytes: u32, pixels: &[u8], view: D3D12_CPU_DESCRIPTOR_HANDLE) -> Result<ID3D12Resource> {
    unsafe {
        let device = gpu.device.clone();
        let texture = create_texture(&device, width, height, format, D3D12_RESOURCE_FLAG_NONE, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, None, 1)?;
        upload_texture(gpu, &texture, format, (width, height), pixel_bytes, pixels)?;
        let description = D3D12_SHADER_RESOURCE_VIEW_DESC {
            Format: format,
            ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
            Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING as u32,
            Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                Texture2D: D3D12_TEX2D_SRV {
                    MipLevels: 1,
                    ..Default::default()
                },
            },
        };
        device.CreateShaderResourceView(&texture, Some(&description), view);
        Ok(texture)
    }
}

// Copies the pixels into the texture, through an upload buffer, and waits for
// the copy, after which the buffer can go.
unsafe fn upload_texture(gpu: &mut Gpu, texture: &ID3D12Resource, format: DXGI_FORMAT, (width, height): (u32, u32), pixel_bytes: u32, pixels: &[u8]) -> Result<()> {
    let row = (width * pixel_bytes) as usize;
    let pitch = row.next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
    let mut upload = unsafe { UploadBuffer::new(&gpu.device, pitch * height as usize)? };
    let bytes = upload.bytes_mut();
    for (index, source) in pixels.chunks(row).enumerate() {
        bytes[index * pitch..index * pitch + source.len()].copy_from_slice(source);
    }
    gpu.run(|commands| unsafe {
        commands.ResourceBarrier(&[transition(texture, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&upload.resource),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: format,
                        Width: width,
                        Height: height,
                        Depth: 1,
                        RowPitch: pitch as u32,
                    },
                },
            },
        };
        let destination = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        commands.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
        commands.ResourceBarrier(&[transition(texture, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
    })
}

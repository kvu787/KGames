// Draws a frame's quads (drawing/painter.rs) with Direct3D 12, over whatever
// the frame has already, like the program's 3D view: the interface's, in
// order, in one instanced draw of a 4-vertex strip, and then the pointer's in a
// second, through the frame's sRGB view, so that they blend in linear light.
// The font's glyphs are in a texture of one row, which goes to the GPU once,
// and the frame's quads go into an upload buffer. No sampler reads the
// texture: the pixel shader loads each glyph's pixels by their integer
// coordinates, so nothing is filtered.

use graphics::{DescriptorHeap, Frame, Gpu, TARGET_FORMAT, TARGET_SRGB_FORMAT, UploadBuffer, bytecode, create_texture, transition};
use windows_api_raw::*;
use windows_core::Result;

use crate::drawing::painter::{DrawList, Quad};
use crate::drawing::text::Fonts;

const VERTEX_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsVertex.cso"));
const PIXEL_SHADER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/PixelsPixel.cso"));

pub struct Renderer {
    root_signature: ID3D12RootSignature,
    // For the interface's quads, through the view that stores colors as they
    // are.
    pipeline: ID3D12PipelineState,
    // For the pointer's, through the view that encodes linear colors.
    pointer_pipeline: ID3D12PipelineState,
    // Kept for the descriptor of it, which the heap has.
    _atlas: ID3D12Resource,
    descriptors: DescriptorHeap,
    glyph_width: u32,
    upload: Option<UploadBuffer>,
    // The frame's quads, in order.
    quads: Vec<Quad>,
}

impl Renderer {
    // Makes the pipeline, and copies the font's glyphs to the GPU, and waits
    // for the copy.
    pub fn new(gpu: &mut Gpu, fonts: &Fonts) -> Result<Self> {
        let font = fonts.font();
        unsafe {
            let device = gpu.device.clone();
            let root_signature: ID3D12RootSignature = device.CreateRootSignature(0, VERTEX_SHADER)?;
            // Premultiplied alpha.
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
                VS: bytecode(VERTEX_SHADER),
                PS: bytecode(PIXEL_SHADER),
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
            description.RTVFormats[0] = TARGET_FORMAT;
            let pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&description)?;
            description.RTVFormats[0] = TARGET_SRGB_FORMAT;
            let pointer_pipeline: ID3D12PipelineState = device.CreateGraphicsPipelineState(&description)?;

            let (width, height, pixels) = font.atlas();
            let atlas = create_texture(
                &device,
                width,
                height,
                DXGI_FORMAT_R8_UNORM,
                D3D12_RESOURCE_FLAG_NONE,
                D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                None,
                1,
            )?;
            upload_atlas(gpu, &atlas, width, height, &pixels)?;
            let descriptors = DescriptorHeap::new(&device, D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1, true)?;
            let view = D3D12_SHADER_RESOURCE_VIEW_DESC {
                Format: DXGI_FORMAT_R8_UNORM,
                ViewDimension: D3D12_SRV_DIMENSION_TEXTURE2D,
                Shader4ComponentMapping: D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING as u32,
                Anonymous: D3D12_SHADER_RESOURCE_VIEW_DESC_0 {
                    Texture2D: D3D12_TEX2D_SRV {
                        MipLevels: 1,
                        ..Default::default()
                    },
                },
            };
            device.CreateShaderResourceView(&atlas, Some(&view), descriptors.cpu(0));
            Ok(Self {
                root_signature,
                pipeline,
                pointer_pipeline,
                _atlas: atlas,
                descriptors,
                glyph_width: font.glyph_width,
                upload: None,
                quads: Vec::new(),
            })
        }
    }

    // Records the list's quads into the frame, over what it has: the
    // interface's, then the pointer's. The GPU must be done with the last
    // frame that this renderer drew, whose quads the upload buffer has, which
    // the main loop's pacing and Offscreen::finish make sure of.
    pub fn draw(&mut self, gpu: &Gpu, frame: &Frame, list: &DrawList) -> Result<()> {
        self.quads.clear();
        self.quads.extend(list.quads());
        let count = self.quads.len() as u32;
        if count == 0 {
            return Ok(());
        }
        let bytes = size_of_val(self.quads.as_slice());
        if self.upload.as_ref().is_none_or(|upload| upload.size < bytes) {
            // Twice as big, so that more text doesn't make a new buffer
            // every frame.
            self.upload = Some(unsafe { UploadBuffer::new(&gpu.device, (bytes * 2).max(64 * 1024))? });
        }
        let upload = self.upload.as_ref().unwrap();
        upload.write(0, &self.quads);
        // The pointer's are the last ones.
        let pointer = list.pointer_quads().len() as u32;
        let interface = count - pointer;
        unsafe {
            let commands = &frame.list;
            commands.SetGraphicsRootSignature(&self.root_signature);
            commands.SetDescriptorHeaps(&[Some(self.descriptors.heap.clone())]);
            commands.SetGraphicsRootDescriptorTable(2, self.descriptors.gpu(0));
            commands.IASetPrimitiveTopology(D3D12_PRIMITIVE_TOPOLOGY(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP));
            for (srgb, pipeline, first, count) in [(false, &self.pipeline, 0, interface), (true, &self.pointer_pipeline, interface, pointer)] {
                if count == 0 {
                    continue;
                }
                frame.bind(srgb, None);
                commands.SetPipelineState(pipeline);
                let constants = [(frame.width as f32).to_bits(), (frame.height as f32).to_bits(), self.glyph_width, u32::from(srgb)];
                commands.SetGraphicsRoot32BitConstants(0, 4, constants.as_ptr() as *const core::ffi::c_void, 0);
                // From the draw's first quad, as its instances count from 0.
                commands.SetGraphicsRootShaderResourceView(1, upload.gpu_address(first as usize * size_of::<Quad>()));
                commands.DrawInstanced(4, count, 0, 0);
            }
        }
        Ok(())
    }
}

// Copies the atlas's pixels into its texture, through an upload buffer, and
// waits for the copy, after which the buffer can go.
unsafe fn upload_atlas(gpu: &mut Gpu, atlas: &ID3D12Resource, width: u32, height: u32, pixels: &[u8]) -> Result<()> {
    let pitch = (width as usize).next_multiple_of(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT as usize);
    let mut upload = unsafe { UploadBuffer::new(&gpu.device, pitch * height as usize)? };
    let bytes = upload.bytes_mut();
    for (row, source) in pixels.chunks(width as usize).enumerate() {
        bytes[row * pitch..row * pitch + source.len()].copy_from_slice(source);
    }
    gpu.run(|commands| unsafe {
        commands.ResourceBarrier(&[transition(atlas, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)]);
        let source = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&upload.resource),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                        Format: DXGI_FORMAT_R8_UNORM,
                        Width: width,
                        Height: height,
                        Depth: 1,
                        RowPitch: pitch as u32,
                    },
                },
            },
        };
        let destination = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(atlas),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        commands.CopyTextureRegion(&destination, 0, 0, 0, &source, None);
        commands.ResourceBarrier(&[transition(atlas, D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)]);
    })
}

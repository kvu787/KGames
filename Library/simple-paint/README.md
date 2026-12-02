# SimplePaint shader

SimplePaint is the shader that KGames' programs color 3D models with. It makes it easy to color
3D models in a way that looks good from any angle: it's an opaque, orthographic-only surface
shader, without lights, that paints a surface from its normal relative to the camera. A model
that isn't painted with it is drawn with `Shaders/Unlit.hlsl`, beside it, which
[Usage.md](Usage.md#unlit-models) describes: each triangle in its material's color, and nothing
else.

[Specification.md](Specification.md) defines the mathematics, supported inputs, GPU layout,
and verification criteria. The Rust/HLSL sources implement that contract, and
[Test/simple-paint](../../Test/simple-paint) verifies it. Keep the specification, implementation,
and tests aligned when changing the shader. [Usage.md](Usage.md) explains the controls and
integration, and [MeshModeler](../../Program/mesh-modeler/README.md) edits materials live on the
meshes that it paints.

## Compile a material

```rust
use simple_paint::{Material, Parameters};

let parameters = Parameters {
    base_color_srgb: [0.107, 0.223, 0.578],
    brightness: 0.5,
    shift: 0.6,
    rotation_degrees: 45.0,
    dark_point: 0.05,
    light_point: 0.95,
};
let material = Material::compile(&parameters)?;
let gpu = *material.constants(); // Copy before material is dropped.
```

All values must be finite. With `m = 1/1024` and `M = 1-m`, RGB and Brightness accept [m,M],
Shift and Dark Point accept [0,M], Light Point accepts [m,1], and Rotation accepts [0,360)
degrees. Invalid inputs return an `Error`; no values are clamped or wrapped. Reversed and equal
tone endpoints are valid. Base RGB is sRGB; the shader output is linear RGB. The base color
appears at tone `1-Brightness`. `validate_parameters` checks the material domain without
computing GPU constants. SimplePaint has no JSON dependency or application settings.

## Compile and bind the shaders

`Shaders/SimplePaint.hlsl` contains complete `VSMain` and `PSMain` entry points. A host
compiles them in its `build.rs`, with its own material count, from the folder that this crate
names in `DEP_SIMPLE_PAINT_SHADERS`. [Usage.md](Usage.md#use-from-a-rust-package) shows how.

- `b0`: `orthographic::ObjectTransforms`, 96 bytes, built with `make_projection` and
  `build_object_transforms`.
- `b1`: a tightly packed array of `GpuMaterial`, 80 bytes per material. Align each buffer's
  start to 256 bytes and round CBV allocation sizes up to 256 bytes; do not add padding between
  array elements.
- The root signature is embedded in the vertex stage: root CBVs at `b0` and `b1`.
- Vertex input: POSITION (`float3`, offset 0), NORMAL (`float3`, offset 12), MATERIAL (`uint`,
  offset 24); stride 28 bytes, as `simple_paint::Vertex`. Every triangle has one material
  index, in range.
- Use orthographic projection, with +X right, +Y up, and +Z toward the camera. Rotation 0
  shifts right, 90 up. Normals interpolate with `noperspective centroid`; the material index
  uses `nointerpolation`.
- Output is opaque linear RGB. Encode to sRGB exactly once for display, such as through
  a frame's `srgb_view` from Library/graphics. No lights, textures, or samplers are
  required.

`direct3d12::Pipeline` creates the adapter's pipeline for a render target, and
`direct3d12::Mesh` validates a mesh, copies it into the GPU's own memory once with
`Gpu::run`, and draws it with its constant buffers. The copy waits for the GPU, so make
meshes at setup. Both work with `Shaders/Unlit.hlsl` too, which takes the same vertices and
binds `b0` and `b1` the same way, with an array of `direct3d12::UnlitColor` at `b1`. Unlike
SimplePaint's, its colors are sRGB, and it draws into a view that stores them as they are, as
[Usage.md](Usage.md#unlit-models) shows.

## Validate geometry and transforms

Call `validate_mesh` before upload, or let `direct3d12::Mesh::new` call it. Positions must be
finite with component magnitudes <= 1e6; normal lengths must be in [0.5,2]. Indices must
describe a nonempty triangle list, with one valid material per triangle. Every triangle normal
must project at least 0.125 onto the normalized sum of its three normals, ensuring
interpolation never reaches zero. Validation fails instead of repairing a mesh.

The transform helper accepts finite orthographic dimensions in [1e-4,1e6],
`0 <= near < far <= 1e6`, and a depth span >= 1e-4. Object/view transforms must be affine,
bounded, and use uniform scale in [1/1024,1024]. Perspective, shear, singular scale, and
nonuniform scale are rejected. Back-facing and exact silhouette normals select Dark Point;
there is no positive facing cutoff.

## Files

| File                            | Purpose                                                    |
| ------------------------------- | ---------------------------------------------------------- |
| `src/material.rs`               | Parameters, validation, coefficients, GPU ABI              |
| `src/geometry.rs`               | Host-independent mesh validation, and the adapter's vertex |
| `src/orthographic.rs`           | Validated transforms for the adapter's vertex stage        |
| `src/direct3d12.rs`             | The shaders' pipelines, and meshes in GPU memory           |
| `Shaders/SimplePaintCore.hlsli` | Reusable paint math without bindings                       |
| `Shaders/SimplePaint.hlsl`      | Configurable DX12 VS/PS adapter, with its root signature   |
| `Shaders/Unlit.hlsl`            | The unlit shader, for the models that aren't painted       |
| `build.rs`                      | Tells dependents' build scripts where the shaders are      |

The facing-lobe and anchored color-curve mathematical construction is credited to Kevin Vu.

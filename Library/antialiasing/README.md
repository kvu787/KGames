# Antialiasing

Draws pixel art anywhere between the screen's pixels, antialiased, with Direct3D 12, into
[Library/graphics](../graphics/README.md)' frames. [Library/gui-2](../gui-2/README.md) draws its
pointer with it, in GameInput's cursor mode.

## A sprite

```rust
use antialiasing::AntialiasedSprite;

// 2 x 2 pixels, a row at a time from the top: white and transparent, then black and white.
let white = Some([255, 255, 255]);
let sprite = AntialiasedSprite::new(&mut gpu, 2, 2, &[white, None, Some([0, 0, 0]), white])?;
// In a frame, after what it draws over:
sprite.draw(&frame, 100.25, 40.5);
```

A sprite is pixel art:

- Each of its pixels is as big as a pixel of the screen.
- Each is opaque, in its own color, in sRGB, or transparent.
- `draw` puts its top left corner at a point in the frame's pixels, anywhere between them: nothing
  snaps it to them.

`AntialiasedSprite::new` makes the pipeline, copies the pixels to the GPU, once, and waits for the
copy. `draw` records one draw call into the frame, over what it has already. It sets the frame's
descriptor heap to the sprite's own, so whatever draws after it in the frame sets its own again.

## How it's antialiased

Each pixel of the screen shows the sprite's pixels that lie on it, each by how much of it they
cover, over what's there, all of it added up in linear light, so that the sprite is as bright
wherever it is. On a whole pixel, those are the sprite's own pixels, and between pixels, its edges
are spread over two.

A pixel shader works that out, [Shaders/Sprite.hlsl](Shaders/Sprite.hlsl), in one quad: the
screen's pixels that the sprite lies across, a column and a row more than it has. The view of the
sprite's texture reads its colors in linear light, and its transparent pixels are all zeros, so the
sum is the pixel's color, premultiplied, with how much of it is covered as its alpha. The frame's
sRGB view blends that over what's there in linear light.

The shader weighs each of the sprite's pixels by how much of the screen's pixel it covers itself,
exactly, in 32-bit floats, rather than with the GPU's bilinear filter, whose weights have about 8
bits, and differ between GPUs. So only the GPU's blending into the frame rounds in between, by how
much depending on the GPU. An NVIDIA GeForce RTX 5090's is up to about 1.4/256 off in linear light,
which is a step or so of the 255 in bright colors, like a white pixel that covers most of one over
white, drawn 254 instead of 255, and up to about 7 steps in the darkest colors, where each step is
the least light, like a sliver of a white pixel over black, drawn black. WARP's is about 0.03/256
off.

## Tests

[Test/antialiasing](../../Test/antialiasing/tests/sprite.rs) draws a made-up sprite of black, white,
grays, colors and transparent pixels offscreen, over a background whose colors change from pixel to
pixel. On whole pixels, each of the frame's pixels under it is the sprite's own, exactly. At 19
places between pixels, and partly off the frame, each is checked against how much of each of the
sprite's pixels lies on it, added up in f64: on the GPU, to within 2/256 in linear light, and on
WARP, whose blending is precise, to within 1/1024, which checks the shader's weights. Weights of 8
bits, like the GPU's bilinear filter's, fail that.

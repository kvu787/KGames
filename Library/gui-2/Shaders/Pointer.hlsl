// Draws the pointer, cursor.aseprite's pixel art, with its top left corner
// anywhere between the screen's pixels, so it alone is antialiased. Each of
// the sprite's pixels is as big as one of the screen's, so each of the
// screen's pixels shows up to four of the sprite's, each by how much of it
// they cover, which is what the GPU's bilinear filter gives, read where the
// screen's pixel's center is on the sprite, to the filter's precision. The one
// quad is the screen's pixels that the sprite lies across, a column and a row
// more than it has, from the one that the pointer is in, and outside the
// sprite, the sampler reads transparent black, so its edges are antialiased
// too.
//
// The texture's view decodes the sprite's colors to linear light, before the
// filter, and its transparent pixels are all zeros, so what the filter gives
// is the color, premultiplied, with how much of the pixel is covered as its
// alpha. The frame's view that it draws through takes linear colors, and so
// blends it over what's there in linear light.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=6, b0)," \
    "DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL)," \
    "StaticSampler(s0, filter=FILTER_MIN_MAG_MIP_LINEAR," \
    " addressU=TEXTURE_ADDRESS_BORDER, addressV=TEXTURE_ADDRESS_BORDER," \
    " borderColor=STATIC_BORDER_COLOR_TRANSPARENT_BLACK, visibility=SHADER_VISIBILITY_PIXEL)"

cbuffer Pointer : register(b0) {
    // The target's size in pixels.
    float2 targetSize;
    // Where the sprite's top left corner is, in the target's pixels.
    float2 at;
    // The sprite's size in its pixels.
    int2 spriteSize;
};

// The sprite's pixels.
Texture2D<float4> sprite : register(t0);
SamplerState bilinear : register(s0);

[RootSignature(ROOT_SIGNATURE)]
float4 VSMain(uint vertex : SV_VertexID) : SV_Position {
    // A strip of 4: top left, top right, bottom left, bottom right.
    float2 position = floor(at) + float2(vertex & 1, vertex >> 1) * float2(spriteSize + 1);
    return float4(position.x / targetSize.x * 2.0 - 1.0, 1.0 - position.y / targetSize.y * 2.0, 0.0, 1.0);
}

float4 PSMain(float4 position : SV_Position) : SV_Target {
    // Where this pixel's center is on the sprite, in its pixels, whose centers
    // are at .5.
    float2 onSprite = position.xy - at;
    return sprite.SampleLevel(bilinear, onSprite / float2(spriteSize), 0);
}

// Draws the pointer, cursor.aseprite's pixel art, with its top left corner
// anywhere between the screen's pixels, so it alone is antialiased. Each of
// the sprite's pixels is as big as one of the screen's, so each of the
// screen's pixels shows up to four of the sprite's, each by how much of it
// they cover. The one quad is the screen's pixels that the sprite lies across,
// a column and a row more than it has, from the one that the pointer is in.
//
// It blends the pointer over what's there itself, exactly, instead of with
// the GPU's blending, which may round in between: the renderer copies the
// frame's pixels under the quad to `under` first, and the shader writes each
// pixel whole, through the frame's view that stores colors as they are. Both
// textures' views read their sRGB bytes as they are too, so that the shader
// decodes them to linear light, adds the sprite's pixels up there by their
// shares, and the rest of what's under them, and encodes the sum to the
// nearest of the frame's 8 bits, all in 32-bit floats. The sprite's
// transparent pixels are all zeros, and so is a Load from outside it, like a
// transparent pixel.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=8, b0)," \
    "DescriptorTable(SRV(t0, numDescriptors=2), visibility=SHADER_VISIBILITY_PIXEL)"

cbuffer Pointer : register(b0) {
    // The target's size in pixels.
    float2 targetSize;
    // The screen's pixel that the pointer is in.
    int2 corner;
    // How far into that pixel the pointer is, from 0 to 1.
    float2 into;
    // The sprite's size in its pixels.
    int2 spriteSize;
};

// The sprite's pixels, sRGB.
Texture2D<float4> sprite : register(t0);
// The frame's pixels under the quad, sRGB, before the pointer, with the top
// left one at `corner`.
Texture2D<float4> under : register(t1);

// sRGB to linear light, and back.
float3 decode(float3 encoded) {
    return select(encoded <= 0.04045, encoded / 12.92, pow((encoded + 0.055) / 1.055, 2.4));
}

float3 encode(float3 light) {
    light = saturate(light);
    return select(light <= 0.0031308, light * 12.92, 1.055 * pow(light, 1.0 / 2.4) - 0.055);
}

[RootSignature(ROOT_SIGNATURE)]
float4 VSMain(uint vertex : SV_VertexID) : SV_Position {
    // A strip of 4: top left, top right, bottom left, bottom right.
    float2 position = float2(corner) + float2(vertex & 1, vertex >> 1) * float2(spriteSize + 1);
    return float4(position.x / targetSize.x * 2.0 - 1.0, 1.0 - position.y / targetSize.y * 2.0, 0.0, 1.0);
}

float4 PSMain(float4 position : SV_Position) : SV_Target {
    // The sprite's pixel that starts in this one of the screen's. Its center
    // is at .5.
    int2 own = int2(position.xy) - corner;
    float4 below = under.Load(int3(own, 0));
    // That pixel covers this one from `into` on, across and down, and the
    // ones to its left and above it cover the rest.
    float4 pixels[4] = {
        sprite.Load(int3(own - int2(1, 1), 0)),
        sprite.Load(int3(own - int2(0, 1), 0)),
        sprite.Load(int3(own - int2(1, 0), 0)),
        sprite.Load(int3(own, 0)),
    };
    float shares[4] = {
        into.x * into.y,
        (1.0 - into.x) * into.y,
        into.x * (1.0 - into.y),
        (1.0 - into.x) * (1.0 - into.y),
    };
    float3 color = 0.0;
    float covered = 0.0;
    [unroll]
    for (int index = 0; index < 4; index++) {
        color += decode(pixels[index].rgb) * shares[index];
        covered += pixels[index].a * shares[index];
    }
    if (covered == 0.0) {
        return below;
    }
    color += decode(below.rgb) * (1.0 - covered);
    return float4(round(encode(color) * 255.0) / 255.0, covered + below.a * (1.0 - covered));
}

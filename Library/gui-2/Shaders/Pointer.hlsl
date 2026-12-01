// Draws the pointer, cursor.aseprite's pixel art, with its top left corner
// anywhere between the screen's pixels, so it alone is antialiased. Each of
// the sprite's pixels is as big as one of the screen's, so each of the
// screen's pixels shows up to four of the sprite's, each by how much of it
// they cover. The one quad is the screen's pixels that the sprite lies across,
// a column and a row more than it has, from the one that the pointer is in.
//
// The texture's view reads the sprite's colors in linear light, and its
// transparent pixels are all zeros, so the sum of the four by their shares is
// the pixel's color, premultiplied, with how much of it is covered as its
// alpha. A Load from outside the texture gives zeros too, like a transparent
// pixel. The frame's view that it draws through takes linear colors, and so
// blends it over what's there in linear light.

#define ROOT_SIGNATURE \
    "RootConstants(num32BitConstants=8, b0)," \
    "DescriptorTable(SRV(t0), visibility=SHADER_VISIBILITY_PIXEL)"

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

// The sprite's pixels.
Texture2D<float4> sprite : register(t0);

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
    // It covers this pixel from `into` on, across and down, and the ones to
    // its left and above it cover the rest.
    return sprite.Load(int3(own - int2(1, 1), 0)) * (into.x * into.y)
        + sprite.Load(int3(own - int2(0, 1), 0)) * ((1.0 - into.x) * into.y)
        + sprite.Load(int3(own - int2(1, 0), 0)) * (into.x * (1.0 - into.y))
        + sprite.Load(int3(own, 0)) * ((1.0 - into.x) * (1.0 - into.y));
}

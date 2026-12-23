// One instance is one part of the window that has something: the same pixels
// of the card's texture are put over the picture. They are premultiplied.

cbuffer Frame : register(b0) {
    float2 target_size; // in pixels
    float2 unused;
};

Texture2D<float4> card : register(t0);

float4 vs_main(float4 area : AREA, uint id : SV_VertexID) : SV_Position {
    float2 corner = float2(id & 1, id >> 1);
    float2 at = area.xy + corner * area.zw;
    return float4(at.x / target_size.x * 2.0 - 1.0,
                  1.0 - at.y / target_size.y * 2.0,
                  0.0, 1.0);
}

float4 ps_main(float4 position : SV_Position) : SV_Target {
    return card.Load(int3(position.xy, 0));
}

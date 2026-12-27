struct Params {
    viewport: vec4<f32>, // output dimensions, premultiplied alpha, reserved
    source_region: vec4<f32>,
    original_region: vec4<f32>,
    destination: vec4<f32>,
    clip: vec4<f32>,
    corners: vec4<f32>,
    outer: vec4<f32>, // rounded ancestor; ignored when it has no radii
    outer_corners: vec4<f32>,
    effect: vec4<f32>, // sigma at half resolution, pass, opacity, saturation
}
var<uniform> blur_params: Params;
var t_blur: texture_2d<f32>;
var t_original: texture_2d<f32>;
var s_blur: sampler;
struct Varying {
    @builtin(position) position:vec4<f32>,
    @location(0) uv:vec2<f32>,
    @location(1) pixel:vec2<f32>,
}
@vertex fn vs_blur(@builtin(vertex_index) index:u32)->Varying {
    let uv=vec2<f32>(f32(index&1u),f32((index>>1u)&1u));
    let pixel=blur_params.destination.xy+uv*blur_params.destination.zw;
    var out:Varying;
    out.position=vec4<f32>(pixel/blur_params.viewport.xy*vec2<f32>(2.0,-2.0)+vec2<f32>(-1.0,1.0),0.0,1.0);
    out.uv=uv;out.pixel=pixel;return out;
}
fn sample_region(pixel:vec2<f32>)->vec4<f32>{
    let region=blur_params.source_region;
    let bounded=clamp(pixel,region.xy+vec2<f32>(0.5),region.xy+region.zw-vec2<f32>(0.5));
    return textureSampleLevel(t_blur,s_blur,bounded/vec2<f32>(textureDimensions(t_blur)),0.0);
}
// Corners in order: top left, top right, bottom right, bottom left.
fn rounded_coverage(pixel:vec2<f32>,rect:vec4<f32>,corners:vec4<f32>)->f32{
    let local=pixel-(rect.xy+rect.zw*0.5);
    var radius=corners.x;
    if local.x>=0.0 {radius=select(corners.y,corners.z,local.y>=0.0);}
    else if local.y>=0.0 {radius=corners.w;}
    let q=abs(local)-rect.zw*0.5+vec2<f32>(radius);
    let distance=length(max(q,vec2<f32>(0.0)))+min(max(q.x,q.y),0.0)-radius;
    return clamp(0.5-distance,0.0,1.0);
}
@fragment fn fs_blur(input:Varying)->@location(0) vec4<f32> {
    let mode=blur_params.effect.y;
    let pixel=blur_params.source_region.xy+input.uv*blur_params.source_region.zw;
    if mode<1.5 {
        let sigma=max(blur_params.effect.x,0.25);
        let ideal=ceil(3.0*sigma);
        let reach=i32(min(ideal,32.0));
        let stride=max(1.0,ideal/f32(reach));
        var sum=vec4<f32>(0.0);var total=0.0;
        for(var tap=-32;tap<=32;tap+=1){
            if abs(tap)<=reach {
                let weight=exp(-0.5*f32(tap*tap)*stride*stride/(sigma*sigma));
                // First pass samples the full-resolution backdrop; second samples half size.
                let offset=select(vec2<f32>(f32(tap)*stride*2.0,0.0),vec2<f32>(0.0,f32(tap)*stride),mode>0.5);
                sum+=sample_region(pixel+offset)*weight;total+=weight;
            }
        }
        return sum/total;
    }
    var color=sample_region(pixel);
    if mode>2.5{return color;} // exact offscreen-to-swapchain presentation
    var coverage=rounded_coverage(input.pixel,blur_params.destination,blur_params.corners);
    if any(blur_params.outer_corners!=vec4<f32>(0.0)) {
        coverage*=rounded_coverage(input.pixel,blur_params.outer,blur_params.outer_corners);
    }
    let clip=blur_params.clip;
    if input.pixel.x<clip.x||input.pixel.y<clip.y||input.pixel.x>clip.x+clip.z||input.pixel.y>clip.y+clip.w {discard;}
    let luma=dot(color.rgb,vec3<f32>(0.213,0.715,0.072));
    color=vec4<f32>(mix(vec3<f32>(luma),color.rgb,blur_params.effect.w),color.a);
    let opacity=coverage*blur_params.effect.z;
    // Replace by coverage, not by the filtered pixel's alpha. Ordinary alpha
    // blending would accumulate transparency (0.5 becoming 0.75 every repaint).
    let original_pixel=clamp(input.pixel-blur_params.original_region.xy,vec2<f32>(0.5),blur_params.original_region.zw-vec2<f32>(0.5));
    let original=textureSampleLevel(t_original,s_blur,original_pixel/vec2<f32>(textureDimensions(t_original)),0.0);
    return mix(original,color,opacity);
}

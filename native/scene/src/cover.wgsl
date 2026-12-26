struct Params {
 viewport: vec2f,
 tilt: vec2f,
 corner_radius: f32,
 scale: f32,
 hover: f32,
 perspective_z: f32,
 accent: vec3f,
 border_texels: f32,
 card_width: f32,
 ui_scale: f32,
 platform_id: u32,
 overlay: u32,
}
@group(0) @binding(0) var<uniform> p: Params;
@group(0) @binding(1) var art: texture_2d<f32>;
@group(0) @binding(2) var linear_sampler: sampler;
@group(0) @binding(3) var badge_atlas: texture_2d<f32>;
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
 let points = array<vec2f, 3>(vec2f(-1., -1.), vec2f(3., -1.), vec2f(-1., 3.));
 return vec4f(points[i], 0., 1.);
}
fn round_rect(point: vec2f, half_size: vec2f, radius: f32) -> f32 {
 let q = abs(point) - half_size + vec2f(radius);
 return length(max(q, vec2f(0.))) + min(max(q.x, q.y), 0.) - radius;
}
fn badge_pixel(row: u32, texel: vec2f) -> vec4f {
 let point = vec2f(.5 + texel.x, f32(row) * 96. + .5 + texel.y);
 return textureSampleLevel(badge_atlas, linear_sampler, point / vec2f(textureDimensions(badge_atlas)), 0.);
}
fn control_icon(row: u32, point: vec2f, size: f32) -> f32 {
 let uv = point / size + .5;
 if any(uv < vec2f(0.)) || any(uv > vec2f(1.)) { return 0.; }
 return badge_pixel(row, uv * 95.).a;
}
@fragment fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
 // Base card size before 1.04x hover scale; 0.12 bleed margin on all 4 sides.
 let base_size = p.viewport / 1.24;
 let extent = base_size * p.scale;
 let sx = sin(-p.tilt.y);
 let cx = cos(-p.tilt.y);
 let sy = sin(p.tilt.x);
 let cy = cos(p.tilt.x);
 let axis_x = vec3f(cy, 0., -sy);
 let axis_y = vec3f(sy * sx, cx, cy * sx);
 let normal = cross(axis_x, axis_y);
 let origin = vec3f(0., 0., p.perspective_z);
 let direction = vec3f(pos.xy - p.viewport * .5, -p.perspective_z);
 let t = -dot(origin, normal) / dot(direction, normal);
 let hit = origin + t * direction;
 let local_pt = vec2f(dot(hit, axis_x), dot(hit, axis_y));
 let uv = local_pt / extent + .5;
 let outer_radius = p.corner_radius * p.scale;
 let distance = round_rect(local_pt, extent * .5, outer_radius);
 let aa = max(fwidth(distance), .65);
 let coverage = 1. - smoothstep(-aa * .5, aa * .5, distance);
 let color = textureSampleLevel(art, linear_sampler, clamp(uv, vec2f(.001), vec2f(.999)), 0.);
 var card_srgb = pow(max(color.rgb, vec3f(0.)), vec3f(1. / 2.2));

 // Paint the controls in the same perspective as the cover.
 let s = max(p.ui_scale, .5);
 let card_size = vec2f(p.card_width, p.card_width * base_size.y / base_size.x) / s;
 let px_pt = uv * card_size;
 let px_aa = max(fwidth(px_pt.x), .55);
 let launcher = p.overlay & 255u;
 if launcher != 0u {
  let pill = px_pt - vec2f(8., card_size.y - 28.);
  if all(pill >= vec2f(0.)) && all(pill < vec2f(120., 20.)) {
   let badge = badge_pixel(launcher - 1u, pill * 4.);
   card_srgb = card_srgb * (1. - badge.a) + badge.rgb;
  }
 }
 let play_visible = (p.overlay & 1024u) != 0u;
 if p.platform_id != 0u && !play_visible {
  let offset = px_pt - (card_size - vec2f(20.));
  let distance = round_rect(offset, vec2f(12.), 4.);
  let badge = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let border = badge * smoothstep(-1. - px_aa * .5, -1. + px_aa * .5, distance);
  card_srgb = mix(card_srgb, vec3f(.039, .047, .071), .70 * badge);
  card_srgb = mix(card_srgb, vec3f(.706, .725, .761), .25 * border);
  let icon = control_icon(select(9u, 10u, p.platform_id == 2u), offset, select(16., 19., p.platform_id == 2u));
  card_srgb = mix(card_srgb, vec3f(.643, .663, .698), .80 * icon);
 }
 if (p.overlay & 256u) != 0u {
  let offset = px_pt - vec2f(card_size.x - 24., 24.);
  let circle = 1. - smoothstep(-px_aa * .5, px_aa * .5, length(offset) - 16.);
  let favorite = (p.overlay & 512u) != 0u;
  let color = select(vec3f(1.), vec3f(1., .3608, .5412), favorite);
  card_srgb = mix(card_srgb, vec3f(0.), .50 * circle);
  card_srgb = mix(card_srgb, color, control_icon(select(11u, 12u, favorite), offset, 18.5));
 }
 if play_visible {
  let offset = px_pt - (card_size - vec2f(27.));
  let distance = length(offset) - 19.;
  let circle = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let running = (p.overlay & 2048u) != 0u;
  let stopping = (p.overlay & 4096u) != 0u;
  let visibility = select(1., .68, stopping);
  let background = select(vec3f(.1216, .8275, .6039), vec3f(.9373, .2667, .2667), running);
  let foreground = select(vec3f(.0157, .0745, .051), vec3f(1.), running);
  let glow = max(distance, 0.);
  card_srgb = mix(card_srgb, background, .40 * visibility * exp(-.022 * glow * glow));
  card_srgb = mix(card_srgb, background, circle * visibility);
  card_srgb = mix(card_srgb, foreground, control_icon(select(13u, 14u, running), offset, 18.) * visibility);
 }

 let pointer = clamp(p.tilt / .104719755 * .5 + .5, vec2f(0.), vec2f(1.));
 // The three reflection layers follow modern.css .glare, including its
 // 115-degree projection and the original stops around --glare-sheen.
 let angle = 2.00712864;
 let diagonal = .5 + dot(uv - .5, vec2f(extent.x * sin(angle), -extent.y * cos(angle))) / (extent.x * abs(sin(angle)) + extent.y * abs(cos(angle)));
 let sheen = 1.20 - dot(pointer, vec2f(.7, .3)) * 1.4;
 let distance_to_sheen = diagonal - sheen;
 var band = 0.;
 if distance_to_sheen >= -.32 && distance_to_sheen < -.18 { band = mix(0., .05, (distance_to_sheen + .32) / .14); }
 else if distance_to_sheen < -.05 && distance_to_sheen >= -.18 { band = mix(.05, .20, (distance_to_sheen + .18) / .13); }
 else if distance_to_sheen < 0. && distance_to_sheen >= -.05 { band = mix(.20, .30, (distance_to_sheen + .05) / .05); }
 else if distance_to_sheen < .05 && distance_to_sheen >= 0. { band = mix(.30, .16, distance_to_sheen / .05); }
 else if distance_to_sheen < .18 && distance_to_sheen >= .05 { band = mix(.16, .04, (distance_to_sheen - .05) / .13); }
 else if distance_to_sheen <= .32 && distance_to_sheen >= .18 { band = mix(.04, 0., (distance_to_sheen - .18) / .14); }
 let radial_distance = length((uv - pointer) / vec2f(.85, .65));
 let highlight = select(mix(.04, 0., clamp((radial_distance - .45) / .30, 0., 1.)), mix(.14, .04, radial_distance / .45), radial_distance < .45);
 let edge = .12 * (1. - clamp(uv.y / .16, 0., 1.));
 let glare = (band + highlight * (1. - band) + edge * (1. - highlight) * (1. - band)) * p.hover;
 card_srgb = mix(card_srgb, vec3f(1.), glare);
 // Inner glass rim (inset 0 1px 0 rgba(255,255,255,.4), inset 0 0 0 1px rgba(255,255,255,.1))
 // and 1px outer border (rgba(var(--accent-rgb), 0.7)) along the tilted contour.
 let bw = max(p.border_texels * p.scale, 1.05);
 let rim_band = smoothstep(-2. * bw - aa * .5, -2. * bw + aa * .5, distance) * (1. - smoothstep(-bw - aa * .5, -bw + aa * .5, distance));
 let top_rim = 1. - smoothstep(0., .06, uv.y);
 card_srgb = mix(card_srgb, vec3f(1.), rim_band * mix(.10, .40, top_rim) * p.hover);
 let border_mask = smoothstep(-bw - aa * .5, -bw + aa * .5, distance);
 let border_rgb = mix(vec3f(1.), p.accent, p.hover);
 let border_alpha = mix(.10, .70, p.hover) * border_mask;
 card_srgb = mix(card_srgb, border_rgb, border_alpha);
 // Outer shadow (0 22px 44px rgba(0,0,0,.55)) and accent glow (0 0 26px rgba(var(--accent-rgb),.28)).
 let edge_dist = min(min(pos.x, p.viewport.x - pos.x), min(pos.y, p.viewport.y - pos.y));
 let edge_fade = smoothstep(0., 8., edge_dist);
 let px_scale = max(p.border_texels, .5);
 let d_px = max(distance, 0.) / px_scale;
 let glow_alpha = .28 * p.hover * exp(-.016 * d_px * d_px) * edge_fade;
 let shadow_offset = mix(4., 8., p.hover) * px_scale;
 let shadow_d = max(round_rect(local_pt - vec2f(0., shadow_offset), extent * .5, outer_radius), 0.) / px_scale;
 let shadow_alpha = mix(.22, .45, p.hover) * exp(-.012 * shadow_d * shadow_d) * edge_fade;
 let outer_alpha = glow_alpha + shadow_alpha * (1. - glow_alpha);
 let outer_srgb = (p.accent * glow_alpha) / max(outer_alpha, .0001);
 let final_alpha = coverage + outer_alpha * (1. - coverage);
 let final_srgb = (card_srgb * coverage + outer_srgb * outer_alpha * (1. - coverage)) / max(final_alpha, .0001);
 let lit = pow(clamp(final_srgb, vec3f(0.), vec3f(1.)), vec3f(2.2));
 return vec4f(lit, final_alpha);
}

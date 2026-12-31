struct Params {
 viewport: vec2f,
 tilt: vec2f,
 // Top left, top right, bottom right, bottom left.
 corner_radii: vec4f,
 scale: f32,
 hover: f32,
 perspective_z: f32,
 border_texels: f32,
 accent: vec3f,
 card_width: f32,
 ui_scale: f32,
 platform_id: u32,
 overlay: u32,
 finish: u32,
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
fn card_distance(point: vec2f, half_size: vec2f) -> f32 {
 let right = point.x > 0.;
 let radii = p.corner_radii * p.scale;
 let radius = select(select(radii.x, radii.y, right), select(radii.w, radii.z, right), point.y > 0.);
 return round_rect(point, half_size, radius);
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
 let distance = card_distance(local_pt, extent * .5);
 let aa = max(fwidth(distance), .65);
 let coverage = 1. - smoothstep(-aa * .5, aa * .5, distance);
 let color = textureSampleLevel(art, linear_sampler, clamp(uv, vec2f(.001), vec2f(.999)), 0.);
 var card_srgb = pow(max(color.rgb, vec3f(0.)), vec3f(1. / 2.2));

 // Paint the controls in the same perspective as the cover.
 let neon = p.finish == 1u;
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
  let distance = round_rect(offset, vec2f(12.), select(4., 5., neon));
  let badge = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let border = badge * smoothstep(-1. - px_aa * .5, -1. + px_aa * .5, distance);
  card_srgb = mix(card_srgb, select(vec3f(.039, .047, .071), vec3f(.047, .039, .114), neon), select(.70, .88, neon) * badge);
  card_srgb = mix(card_srgb, select(vec3f(.706, .725, .761), vec3f(.612, .514, .780), neon), select(.25, .30, neon) * border);
  let icon = control_icon(select(9u, 10u, p.platform_id == 2u), offset, select(16., 19., p.platform_id == 2u));
  card_srgb = mix(card_srgb, vec3f(.643, .663, .698), .80 * icon);
 }
 if (p.overlay & 256u) != 0u {
  let offset = px_pt - vec2f(card_size.x - 24., 24.);
  let distance = round_rect(offset, vec2f(16.), select(16., 8., neon));
  let shape = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let favorite = (p.overlay & 512u) != 0u;
  let color = select(select(vec3f(1.), vec3f(1., .3608, .5412), favorite), vec3f(1., .6745, .8549), neon);
  card_srgb = mix(card_srgb, select(vec3f(0.), vec3f(.098, .051, .137), neon), select(.50, .88, neon) * shape);
  if neon {
   let border = shape * smoothstep(-1. - px_aa * .5, -1. + px_aa * .5, distance);
   card_srgb = mix(card_srgb, vec3f(1., .502, .784), .40 * border);
  }
  card_srgb = mix(card_srgb, color, control_icon(select(11u, 12u, favorite), offset, 18.5));
 }
 let running = (p.overlay & 2048u) != 0u;
 if play_visible && neon && !running {
  // The same key as `play_key` of the interface.
  let offset = px_pt - (card_size - vec2f(27.));
  let distance = round_rect(offset, vec2f(19.), 9.);
  let key = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let side = 1. - smoothstep(-px_aa * .5, px_aa * .5, round_rect(offset - vec2f(0., 3.), vec2f(19.), 9.));
  let glow = max(distance, 0.);
  // 145 degrees, from the upper left.
  let along = clamp(.5 + dot(offset, vec2f(.5736, .8192)) / (38. * (.5736 + .8192)), 0., 1.);
  let light = key * (1. - smoothstep(.5, 1.5, offset.y + 19.)) * step(abs(offset.x), 14.5);
  card_srgb = mix(card_srgb, vec3f(.290, .792, .890), .24 * exp(-.028 * glow * glow));
  card_srgb = mix(card_srgb, vec3f(.090, .263, .357), side);
  card_srgb = mix(card_srgb, mix(vec3f(.651, .957, .945), vec3f(.337, .784, .902), along), key);
  card_srgb = mix(card_srgb, vec3f(1.), .65 * light);
  card_srgb = mix(card_srgb, vec3f(.067, .075, .161), control_icon(13u, offset, 18.));
 } else if play_visible {
  let offset = px_pt - (card_size - vec2f(27.));
  let distance = length(offset) - 19.;
  let circle = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let stopping = (p.overlay & 4096u) != 0u;
  let visibility = select(1., .68, stopping);
  let background = select(vec3f(.1216, .8275, .6039), vec3f(.9373, .2667, .2667), running);
  let foreground = select(vec3f(.0157, .0745, .051), vec3f(1.), running);
  let glow = max(distance, 0.);
  card_srgb = mix(card_srgb, background, .40 * visibility * exp(-.022 * glow * glow));
  card_srgb = mix(card_srgb, background, circle * visibility);
  card_srgb = mix(card_srgb, foreground, control_icon(select(13u, 14u, running), offset, 18.) * visibility);
 }

 if (p.overlay & 8192u) != 0u {
  // At `CoverOverlay::MODS`, like `key` of the interface.
  let offset = px_pt - (card_size - vec2f(27., 75.));
  let distance = round_rect(offset, vec2f(19.), select(19., 9., neon));
  let shape = 1. - smoothstep(-px_aa * .5, px_aa * .5, distance);
  let visibility = select(.5, 1., (p.overlay & 16384u) != 0u);
  let pointed = (p.overlay & 32768u) != 0u;
  let background = mix(p.accent, vec3f(1.), select(0., .22, pointed));
  let light = dot(background, vec3f(.299, .587, .114)) > .7;
  let glow = max(distance, 0.);
  card_srgb = mix(card_srgb, background, select(.40, .60, pointed) * visibility * exp(-.022 * glow * glow));
  card_srgb = mix(card_srgb, background, shape * visibility);
  card_srgb = mix(card_srgb, select(vec3f(1.), vec3f(.039, .055, .094), light), control_icon(16u, offset, 20.) * visibility);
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
 var border = mix(vec4f(1., 1., 1., .10), vec4f(p.accent, .70), p.hover);
 var glow_rgb = p.accent;
 var glow_strength = .28;
 if neon {
  // Pink above, cyan below and violet at the sides, as `neon::frame`.
  let meet = p.corner_radii.y * p.scale * .5;
  let above = local_pt.y + extent.y * .5 < meet;
  let below = extent.y * .5 - local_pt.y < meet;
  let pink = vec4f(1., .502, .784, 1.);
  let cyan = vec4f(.498, .898, .929, 1.);
  border = mix(vec4f(.737, .494, .953, .30), pink, p.hover);
  if above { border = mix(vec4f(pink.rgb, .50), pink, p.hover); }
  if below { border = mix(vec4f(cyan.rgb, .35), cyan, p.hover); }
  glow_rgb = vec3f(.745, .298, .859);
  glow_strength = .21;
 }
 card_srgb = mix(card_srgb, border.rgb, border.a * border_mask);
 // Outer shadow (0 22px 44px rgba(0,0,0,.55)) and accent glow (0 0 26px rgba(var(--accent-rgb),.28)).
 let edge_dist = min(min(pos.x, p.viewport.x - pos.x), min(pos.y, p.viewport.y - pos.y));
 let edge_fade = smoothstep(0., 8., edge_dist);
 let px_scale = max(p.border_texels, .5);
 let d_px = max(distance, 0.) / px_scale;
 let glow_alpha = glow_strength * p.hover * exp(-.016 * d_px * d_px) * edge_fade;
 let shadow_offset = mix(4., 8., p.hover) * px_scale;
 let shadow_d = max(card_distance(local_pt - vec2f(0., shadow_offset), extent * .5), 0.) / px_scale;
 let shadow_alpha = mix(.22, .45, p.hover) * exp(-.012 * shadow_d * shadow_d) * edge_fade;
 let outer_alpha = glow_alpha + shadow_alpha * (1. - glow_alpha);
 let outer_srgb = (glow_rgb * glow_alpha) / max(outer_alpha, .0001);
 let final_alpha = coverage + outer_alpha * (1. - coverage);
 let final_srgb = (card_srgb * coverage + outer_srgb * outer_alpha * (1. - coverage)) / max(final_alpha, .0001);
 let lit = pow(clamp(final_srgb, vec3f(0.), vec3f(1.)), vec3f(2.2));
 return vec4f(lit, final_alpha);
}

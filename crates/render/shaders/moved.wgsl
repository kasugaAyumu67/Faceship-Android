// With an upscaler on, a picture between two upscaled ones: the last upscaled picture moved to
// where things are now, by the motion vectors this picture was drawn with.
//
// Pictures come several times as often as the screen shows them, and an upscaler takes as long
// for each as drawing the whole scene at the window's own size. So it is run as often as the
// screen needs, and the pictures in between are made here, which takes a fraction of the time
// (see `Upscale::plan` in `upscale.rs`).
//
// What was not in sight in the last picture is taken from this one: where something else was drawn
// there, nearer or further off, as that picture's depth says. (Told by its colour alone, the rim of
// what had moved away was left behind beside it, an outline of every post and wing.) What has
// changed since (light, particles) is brought back to the colours drawn here, where it is further
// from them than detail explains.

struct Moved {
    // The size of the window's picture, and of the one drawn (in the corner of its images).
    shown: vec2<f32>,
    drawn: vec2<f32>,
    // How far past the colours drawn round a pixel the last picture's may lie at the least.
    detail: f32,
    // How far the camera sees, from and to: what the depths are of.
    near: f32,
    far: f32,
}

var<immediate> moved: Moved;

@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var motion: texture_2d<f32>;
@group(0) @binding(3) var last: texture_2d<f32>;
@group(0) @binding(4) var smp: sampler;
@group(0) @binding(5) var mask: texture_2d<f32>;
@group(0) @binding(6) var last_depth: texture_depth_2d;

// Over this, the mask says that a thing was not where its motion says, as it is new or has jumped
// (`JUMPED_REACTIVE` in the uber shader): what the last picture has there is something else. (The
// interface's mask is under it: that stays where it is, and the last picture has it in full.)
const JUMPED: f32 = 0.925;

@vertex
fn vs_moved(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
}

// How far past the colours drawn round a pixel the last picture's may lie: the upscaler finds
// detail between the pixels drawn, which is no ghost. This much of how far apart they are, and
// `moved.detail` besides.
const DETAIL_SHARE: f32 = 0.25;

// How much nearer or further off (a part of it) what the last picture shows may be and still be
// the same thing, besides how much the surface's own slant makes it. (At 4% and no more, a foot
// or a hand near the ground was taken for the ground, and left a faint second one on it.)
const SAME_DEPTH: f32 = 0.012;

// How far in front of the camera depth `d` is.
fn distance_of(d: f32) -> f32 {
    return moved.near * moved.far / max(moved.far - d * (moved.far - moved.near), 1e-6);
}

// The last picture at `at` (in its pixels), through a Catmull-Rom filter, which keeps it sharp
// where a plain average of four pixels would blur it: nine pixels' worth in five samples.
fn last_at(at: vec2<f32>) -> vec3<f32> {
    let middle = floor(at - 0.5) + 0.5;
    let f = at - middle;
    let texel = 1.0 / moved.shown;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let before = (middle - 1.0) * texel;
    let here = (middle + w2 / w12) * texel;
    let after = (middle + 2.0) * texel;
    let sides = vec4<f32>(w12.x * w0.y, w0.x * w12.y, w3.x * w12.y, w12.x * w3.y);
    let centre = w12.x * w12.y;
    var sum = textureSampleLevel(last, smp, here, 0.0).rgb * centre;
    sum += textureSampleLevel(last, smp, vec2<f32>(here.x, before.y), 0.0).rgb * sides.x;
    sum += textureSampleLevel(last, smp, vec2<f32>(before.x, here.y), 0.0).rgb * sides.y;
    sum += textureSampleLevel(last, smp, vec2<f32>(after.x, here.y), 0.0).rgb * sides.z;
    sum += textureSampleLevel(last, smp, vec2<f32>(here.x, after.y), 0.0).rgb * sides.w;
    return sum / (centre + sides.x + sides.y + sides.z + sides.w);
}

@fragment
fn fs_moved(@builtin(position) position: vec4<f32>) -> @location(0) vec4<f32> {
    let at = position.xy;
    // The nine drawn pixels round it: their colours (at the edge of a thing, those of both sides:
    // held between those of one side, the smooth edge the upscaler gave it was cut back into steps),
    // and the movement of the nearest surface, so that the edge of a thing goes with the thing.
    let scale = moved.drawn / moved.shown;
    let end = vec2<i32>(moved.drawn) - 1;
    let middle = vec2<i32>(floor(at * scale));
    var low = vec3<f32>(1e9);
    var high = vec3<f32>(-1e9);
    var nearest = 2.0;
    var mover = middle;
    for (var i = 0; i < 9; i++) {
        let p = clamp(middle + vec2<i32>(i % 3 - 1, i / 3 - 1), vec2<i32>(0), end);
        let c = textureLoad(picture, p, 0).rgb;
        low = min(low, c);
        high = max(high, c);
        let d = textureLoad(depth, p, 0);
        if (d < nearest) {
            nearest = d;
            mover = p;
        }
    }
    let came = textureLoad(motion, mover, 0).xy / scale;
    let was = at + came;
    // What the last picture shows there, the nearest of the nine too, and of eight a pixel further
    // out: what is just beside a thing there has some of its colour. And the nearest as wide here.
    let there = vec2<i32>(floor(was * scale));
    var nearest_then = 2.0;
    var nearest_wide = nearest;
    for (var i = 0; i < 18; i++) {
        let d = vec2<i32>(i % 3 - 1, (i % 9) / 3 - 1) * select(1, 2, i >= 9);
        nearest_then = min(nearest_then, textureLoad(last_depth, clamp(there + d, vec2<i32>(0), end), 0));
        if (i >= 9) {
            nearest_wide = min(nearest_wide, textureLoad(depth, clamp(middle + d, vec2<i32>(0), end), 0));
        }
    }
    let now = distance_of(nearest);
    let then = distance_of(nearest_then);
    // (How much further the surface is a pixel on, each way the less of both sides.)
    var slant = 0.0;
    for (var i = 0; i < 2; i++) {
        let d = select(vec2<i32>(0, 1), vec2<i32>(1, 0), i == 0);
        let before = distance_of(textureLoad(depth, clamp(mover - d, vec2<i32>(0), end), 0));
        let after = distance_of(textureLoad(depth, clamp(mover + d, vec2<i32>(0), end), 0));
        slant += min(abs(before - now), abs(after - now));
    }
    // It was another thing. (Where this one stands still, what was there has to have moved off as
    // well: beside the edge of a thing that stands still too, all is as it was, and the last
    // picture's smooth edge stays.)
    let wide = distance_of(nearest_wide);
    let give = SAME_DEPTH * min(now, then) + 3.0 * min(slant, 0.1 * now);
    let another = abs(now - then) > give && (any(abs(came) > vec2<f32>(0.5)) || abs(wide - then) > SAME_DEPTH * min(wide, then) + 3.0 * min(slant, 0.1 * now));
    // From outside the picture, or a thing the last one does not have: there is only this one, as
    // it is drawn.
    if (any(was < vec2<f32>(0.0)) || any(was > moved.shown) || another || textureLoad(mask, mover, 0).x > JUMPED) {
        let uv = clamp(at * scale, vec2<f32>(0.5), moved.drawn - 0.5) / vec2<f32>(textureDimensions(picture));
        return vec4<f32>(textureSampleLevel(picture, smp, uv, 0.0).rgb, 1.0);
    }
    var color: vec3<f32>;
    if (all(abs(came) < vec2<f32>(0.02))) {
        color = textureLoad(last, vec2<i32>(at), 0).rgb;
    } else {
        color = last_at(was);
    }
    let room = (high - low) * DETAIL_SHARE + moved.detail;
    return vec4<f32>(clamp(color, low - room, high + room), 1.0);
}

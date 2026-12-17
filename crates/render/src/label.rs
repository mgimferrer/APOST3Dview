//! CPU-side text layout for 3D labels: walks a string's glyphs, accumulates
//! advance widths, and centers the result — producing per-glyph billboard
//! quad instances anchored to a single world-space point.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

use crate::glyphs::GlyphAtlas;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GlyphInstance {
    pub label_anchor: [f32; 3],
    /// 1.0: not a glyph but a straight line (a leader from a value to its
    /// atom), drawn solid: `uv_min` is then its direction along the
    /// camera's (right, up), `half_size` its half length and the half
    /// width of its quad, `edge_bias` the ink's half width and
    /// `halo_width` the outline's, both in world units (see `line_instance`).
    pub line: f32,
    /// This glyph's center, in world units, relative to `label_anchor`
    /// along the camera's (right, up) basis.
    pub local_offset: [f32; 2],
    pub half_size: [f32; 2],
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub color: [f32; 3],
    /// Where in the glyph's signed distance field (0..1, 0.5 = the true
    /// glyph edge) the shader draws its threshold. Lower values count more
    /// of the field as "inside," growing the stroke uniformly — the SDF
    /// way to fake a bolder weight with one crisp sample per pixel,
    /// instead of the old trick of stamping several offset copies (which
    /// visibly pixelated once labels could be zoomed in this close: each
    /// copy's edge lands on a different sub-pixel, and their overlap adds
    /// dithering noise rather than a clean thicker stroke).
    pub edge_bias: f32,
    /// A colored outline around the glyph, so text stays readable over
    /// atoms or surfaces of any color: its color, and its width in the
    /// same distance-field units as `edge_bias` (0 = no outline).
    pub halo_color: [f32; 3],
    pub halo_width: f32,
    /// 1.0: drawn over everything instead of depth-tested (value labels).
    /// Not a shader input; `ViewportResources::update_labels` sorts on it.
    pub on_top: f32,
}

/// Outline drawn around a label's glyphs (see `GlyphInstance::halo_width`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halo {
    pub color: [f32; 3],
    pub width: f32,
}

impl Halo {
    pub const NONE: Halo = Halo { color: [1.0, 1.0, 1.0], width: 0.0 };
}

/// The world-space size `layout_label` gives `text` at
/// `world_size_per_raster_px`: its width, and one line's height (the em),
/// for placing labels so they don't overlap.
pub fn label_extent(atlas: &GlyphAtlas, text: &str, world_size_per_raster_px: f32) -> (f32, f32) {
    let advance: f32 = text.chars().map(|ch| atlas.get(ch).advance).sum();
    (advance * world_size_per_raster_px, crate::glyphs::GLYPH_RASTER_PX * world_size_per_raster_px)
}

/// Lays out `text` centered on `anchor`, both horizontally and vertically
/// (vertical centering uses a reference digit's cap height, so ordinary
/// labels sit squarely on their anchor rather than floating above it
/// baseline-style). `world_size_per_raster_px`
/// converts the atlas's fixed rasterization pixels into world units —
/// callers fold both the desired on-screen font size and the current
/// per-pixel world scale (which depends on distance from the camera, for
/// perspective-correct constant apparent size) into this one factor.
/// `edge_bias` sets the stroke weight — see `GlyphInstance::edge_bias`.
pub fn layout_label(
    atlas: &GlyphAtlas,
    text: &str,
    anchor: Vec3,
    world_size_per_raster_px: f32,
    color: [f32; 3],
    edge_bias: f32,
    halo: Halo,
) -> Vec<GlyphInstance> {
    let chars: Vec<char> = text.chars().collect();
    let total_advance: f32 = chars.iter().map(|&ch| atlas.get(ch).advance).sum::<f32>() * world_size_per_raster_px;

    let mut cursor_x = -total_advance * 0.5;
    let baseline_y = -atlas.cap_height_center * world_size_per_raster_px;
    let mut instances = Vec::with_capacity(chars.len());
    for ch in chars {
        let info = atlas.get(ch);
        let glyph_w = info.width * world_size_per_raster_px;
        let glyph_h = info.height * world_size_per_raster_px;
        let offset_x = cursor_x + info.bearing_x * world_size_per_raster_px + glyph_w * 0.5;
        let offset_y = baseline_y + info.bearing_y * world_size_per_raster_px + glyph_h * 0.5;

        if glyph_w > 0.0 && glyph_h > 0.0 {
            instances.push(GlyphInstance {
                label_anchor: anchor.to_array(),
                line: 0.0,
                local_offset: [offset_x, offset_y],
                half_size: [glyph_w * 0.5, glyph_h * 0.5],
                uv_min: info.uv_min,
                uv_max: info.uv_max,
                color,
                edge_bias,
                halo_color: halo.color,
                halo_width: halo.width,
                on_top: 0.0,
            });
        }

        cursor_x += info.advance * world_size_per_raster_px;
    }
    instances
}

/// A straight line from `from` to `to` (world offsets from `anchor` along
/// the camera's right and up), `half_width` thick each side, with an
/// outline `halo_width` wide in `halo_color`; `world_per_px` sizes the
/// edge smoothing. Drawn with the labels (a leader from a value to its
/// atom).
#[allow(clippy::too_many_arguments)]
pub fn line_instance(anchor: Vec3, from: [f32; 2], to: [f32; 2], half_width: f32, color: [f32; 3], halo: Halo, halo_width: f32, world_per_px: f32) -> GlyphInstance {
    let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
    let length = (dx * dx + dy * dy).sqrt().max(1e-6);
    GlyphInstance {
        label_anchor: anchor.to_array(),
        line: 1.0,
        local_offset: [(from[0] + to[0]) * 0.5, (from[1] + to[1]) * 0.5],
        half_size: [length * 0.5, half_width + halo_width + 1.5 * world_per_px],
        uv_min: [dx / length, dy / length],
        uv_max: [0.0, 0.0],
        color,
        edge_bias: half_width,
        halo_color: halo.color,
        halo_width,
        on_top: 1.0,
    }
}

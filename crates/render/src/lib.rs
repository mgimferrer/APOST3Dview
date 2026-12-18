//! wgpu renderer and WGSL shaders. Owns the orbit camera, material/lighting
//! uniforms, and the atom/bond raymarched-impostor rendering pipeline.

pub mod ao;
pub mod camera;
pub mod colormap;
pub mod consts;
pub mod dof;
pub mod export;
pub mod drawing;
mod figure;
pub mod glyphs;
pub mod instances;
pub mod isosurface_mesh;
pub mod label;
pub mod material;
pub mod mesh;
pub mod picking;
mod shaders;
pub mod style;
pub mod turntable;
pub mod uniforms;
pub mod viewport;

pub use ao::{AoSettings, AO_KERNEL_SIZE, AO_LIVE_SAMPLE_COUNT};
pub use camera::OrbitCamera;
pub use colormap::{draw_legend, format_signed, legend_box, ColorScale, Half, Legend};
pub use consts::{DEPTH_BUFFER_BITS, DEPTH_FORMAT, MSAA_SAMPLES};
pub use dof::DofSettings;
pub use export::{downsample_rgba, readback_to_rgba, ExportSettings};
pub use drawing::{Align, Drawing, Shape};
pub use figure::{caption_runs, ARIMO_REGULAR, compose_figure, figure_size, panel_letter, Figure, FigureLayout};
pub use glyphs::{glyph_scale_for_font_size, glyph_scale_for_world_size, GlyphAtlas};
pub use instances::{build_atom_instances, build_bond_instances, build_path_instances, AtomInstance, BondInstance, BondVisualStyle, HIGHLIGHT_COLOR};
pub use isosurface_mesh::{push_isosurface_vertices, IsosurfaceMaterial, IsosurfaceVertex};
pub use label::{label_extent, layout_label, line_instance, GlyphInstance, Halo};
pub use material::Material;
pub use picking::{atom_visible_fraction, is_atom_visible, pick_atom, pick_bond, ray_from_ndc};
pub use style::{DrawnSizes, MoleculeStyle, MoleculeStyleSettings, MultipleBonds};
pub use turntable::{render_turntable_gif, GifWriter, TurntableSettings};
pub use uniforms::SceneUniforms;
pub use viewport::{EnvelopeRange, ViewportCallback, ViewportResources};

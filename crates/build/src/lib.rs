//! Editing molecular geometries, for the Build window of APOST-3Dview:
//! which atoms move when a distance, angle or dihedral is set (`sides`),
//! the edits themselves (`internal`), and changes to the atoms (`atoms`).
//! No UI and no GPU, so every edit is tested here on its own.
//!
//! Positions are angstrom, as in `apost3dview_core::Molecule`. They are
//! stored as `f32`, but every edit is computed in `f64` and rounded once at
//! the end, so setting a value gives it to the precision of the storage.

pub mod atoms;
pub mod clean;
pub mod depiction;
pub mod place;
pub mod internal;
pub mod library;
pub mod metal;
pub mod rebuild;
pub mod sides;
pub mod symmetry;

pub use atoms::{change_element, delete_atoms, delete_bonds, Deleted};
pub use depiction::{depiction, section, Binding, DepictedAtom, Depiction, GROUP_SECTIONS, LIGAND_SECTIONS, PI_SECTION};
pub use clean::{clean, guess_bond_orders, is_metal, CleanOptions, Cleaned, KeptSymmetry};
pub use internal::{
    angle_degrees, center, dihedral_degrees, distance, rotate_about_bond, set_angle, set_dihedral, set_distance, transform_atoms, translate, EditError, Moves,
};
pub use library::{group_from_xyz, group_to_xyz, library, parse_library, write_library, LibraryEntry, Tab};
pub use place::{
    add_hydrogens, bond_length, change_element_adjusting, element_fragment, element_fragment_with, fix_hydrogens, free_direction, group_from_selection, join, join_ends, known_orders, place, set_bond_order, set_bond_orders, add_bond,
    takes_order, usual_valence, Attachment, Fragment, FragmentKind, KnownOrders, Placement, Site, View,
};
pub use metal::{ligand_options, metal_donor_length, metal_shapes, Coordination, LigandChoice, LigandOptions, MetalShape, ShapeFit};
pub use rebuild::rebuild;
pub use sides::{moving_atoms, Graph, Which};
pub use symmetry::{analyze, analyze_further, standard_frame, standard_orientation, Analysis, Candidate, Element, FIND_TOLERANCE, PROGRAM_TOLERANCE, WIDER_TOLERANCES};

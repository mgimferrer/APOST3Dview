//! Distance/angle/dihedral geometry — pure math over a `Molecule`'s
//! positions, no rendering or UI concerns.

use crate::molecule::Molecule;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasurementKind {
    Distance(usize, usize),
    Angle(usize, usize, usize),
    Dihedral(usize, usize, usize, usize),
}

impl MeasurementKind {
    /// Builds the right kind from an ordered pick list — 2 atoms for a
    /// distance, 3 for an angle (vertex = the 2nd pick), 4 for a dihedral.
    pub fn from_picks(picks: &[usize]) -> Option<Self> {
        match picks {
            [a, b] => Some(Self::Distance(*a, *b)),
            [a, b, c] => Some(Self::Angle(*a, *b, *c)),
            [a, b, c, d] => Some(Self::Dihedral(*a, *b, *c, *d)),
            _ => None,
        }
    }

    /// Whether `other` measures the same thing: the same atoms in the same
    /// order or read backwards (O1-H2 is H2-O1; an angle or a dihedral read
    /// from its other end is the same angle or dihedral).
    pub fn same_as(&self, other: &Self) -> bool {
        let (mine, theirs) = (self.atoms(), other.atoms());
        mine == theirs || mine.iter().rev().eq(theirs.iter())
    }

    /// "distance", "angle" or "dihedral".
    pub fn noun(&self) -> &'static str {
        match self {
            Self::Distance(..) => "distance",
            Self::Angle(..) => "angle",
            Self::Dihedral(..) => "dihedral",
        }
    }

    /// Atom pairs to draw a dashed line along — one segment for a
    /// distance, two for an angle's arms, three for a dihedral's path.
    pub fn segments(&self) -> Vec<(usize, usize)> {
        match *self {
            MeasurementKind::Distance(a, b) => vec![(a, b)],
            MeasurementKind::Angle(a, b, c) => vec![(a, b), (b, c)],
            MeasurementKind::Dihedral(a, b, c, d) => vec![(a, b), (b, c), (c, d)],
        }
    }

    pub fn atoms(&self) -> Vec<usize> {
        match *self {
            MeasurementKind::Distance(a, b) => vec![a, b],
            MeasurementKind::Angle(a, b, c) => vec![a, b, c],
            MeasurementKind::Dihedral(a, b, c, d) => vec![a, b, c, d],
        }
    }
}

/// Distance in angstrom, or angle/dihedral in degrees.
/// The arc that shows which angle or dihedral a measurement is: points
/// along it, its center and the point in its middle (where the value goes).
#[derive(Debug, Clone)]
pub struct MeasurementArc {
    pub points: Vec<glam::Vec3>,
    pub center: glam::Vec3,
    pub middle: glam::Vec3,
    /// The arc's two ends (a dihedral's spokes go from the center to them).
    pub ends: [glam::Vec3; 2],
}

/// An angle's arc, `radius` from its middle atom, between its two bonds;
/// a dihedral's, `radius` from the middle of its central bond, in the plane
/// across that bond, from the first bond's direction to the last's (both
/// seen along the central bond). None for a distance, or when the angle is
/// too small to draw (or a dihedral's outer bond lies along the central one).
pub fn measurement_arc(molecule: &Molecule, kind: MeasurementKind, radius: f32) -> Option<MeasurementArc> {
    use glam::Vec3;
    let p = |i: usize| molecule.positions[i];
    let (center, u, w) = match kind {
        MeasurementKind::Distance(..) => return None,
        MeasurementKind::Angle(a, v, b) => (p(v), (p(a) - p(v)).try_normalize()?, (p(b) - p(v)).try_normalize()?),
        MeasurementKind::Dihedral(a, b, c, d) => {
            let axis = (p(c) - p(b)).try_normalize()?;
            let across = |v: Vec3| (v - axis * v.dot(axis)).try_normalize();
            ((p(b) + p(c)) / 2.0, across(p(a) - p(b))?, across(p(d) - p(c))?)
        }
    };
    let angle = u.dot(w).clamp(-1.0, 1.0).acos();
    if angle < 0.02 {
        // A dihedral of 0: both bonds point the same way across the central
        // bond, drawn as one spoke (no arc); an angle of 0 isn't drawn.
        let MeasurementKind::Dihedral(..) = kind else { return None };
        let end = center + u * radius;
        return Some(MeasurementArc { points: Vec::new(), center, middle: end, ends: [end, end] });
    }
    // The arc's plane: u and the part of w across u. At 180 degrees any
    // direction across u would do: a dihedral's turns about its central
    // bond; an angle's takes any.
    let across = (w - u * u.dot(w)).try_normalize().unwrap_or_else(|| match kind {
        MeasurementKind::Dihedral(_, b, c, _) => (p(c) - p(b)).normalize().cross(u),
        _ => u.any_orthonormal_vector(),
    });
    let steps = ((angle.to_degrees() / 2.0).ceil() as usize).max(8);
    let at = |t: f32| center + (u * (t * angle).cos() + across * (t * angle).sin()) * radius;
    let points: Vec<Vec3> = (0..=steps).map(|i| at(i as f32 / steps as f32)).collect();
    Some(MeasurementArc { center, middle: at(0.5), ends: [at(0.0), at(1.0)], points })
}

pub fn measure(molecule: &Molecule, kind: MeasurementKind) -> f32 {
    match kind {
        MeasurementKind::Distance(a, b) => molecule.positions[a].distance(molecule.positions[b]),
        MeasurementKind::Angle(a, b, c) => {
            let v1 = (molecule.positions[a] - molecule.positions[b]).normalize_or_zero();
            let v2 = (molecule.positions[c] - molecule.positions[b]).normalize_or_zero();
            v1.dot(v2).clamp(-1.0, 1.0).acos().to_degrees()
        }
        MeasurementKind::Dihedral(a, b, c, d) => {
            // atan2 form (stable near 0 and 180 degrees) with the IUPAC
            // sign: positive when, looking from b to c, the bond a-b turns
            // clockwise to cover c-d (as Gaussian, ORCA and Chemcraft).
            // Computed in f64, as the Build window's edits.
            let p = |i: usize| molecule.positions[i].as_dvec3();
            let b1 = p(b) - p(a);
            let b2 = p(c) - p(b);
            let b3 = p(d) - p(c);
            let y = b2.length() * b1.dot(b2.cross(b3));
            let x = b1.cross(b2).dot(b2.cross(b3));
            y.atan2(x).to_degrees() as f32
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;

    fn molecule(positions: &[Vec3]) -> Molecule {
        Molecule::from_atoms(vec![6; positions.len()], positions.to_vec())
    }

    #[test]
    fn an_angle_s_arc_runs_between_its_bonds_at_the_radius() {
        let m = molecule(&[Vec3::new(1.0, 0.0, 0.0), Vec3::ZERO, Vec3::new(0.0, 2.0, 0.0)]);
        let arc = measurement_arc(&m, MeasurementKind::Angle(0, 1, 2), 0.5).unwrap();
        assert!(arc.ends[0].distance(Vec3::new(0.5, 0.0, 0.0)) < 1e-5 && arc.ends[1].distance(Vec3::new(0.0, 0.5, 0.0)) < 1e-5);
        assert!(arc.points.iter().all(|p| (p.length() - 0.5).abs() < 1e-5 && p.z.abs() < 1e-6));
        let half = 0.5 / 2f32.sqrt();
        assert!(arc.middle.distance(Vec3::new(half, half, 0.0)) < 1e-5, "{:?}", arc.middle);
        assert!(measurement_arc(&m, MeasurementKind::Distance(0, 1), 0.5).is_none());
    }

    #[test]
    fn a_dihedral_s_arc_turns_about_its_central_bond() {
        // 90 degrees about the z axis: the first bond along x, the last along y.
        let m = molecule(&[Vec3::new(1.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -0.75), Vec3::new(0.0, 0.0, 0.75), Vec3::new(0.0, 1.0, 1.0)]);
        let arc = measurement_arc(&m, MeasurementKind::Dihedral(0, 1, 2, 3), 0.4).unwrap();
        assert!(arc.center.length() < 1e-6);
        assert!(arc.ends[0].distance(Vec3::new(0.4, 0.0, 0.0)) < 1e-5 && arc.ends[1].distance(Vec3::new(0.0, 0.4, 0.0)) < 1e-5);
        assert!(arc.points.iter().all(|p| p.z.abs() < 1e-6));
        // 0 degrees: no arc, one spoke.
        let flat = molecule(&[Vec3::new(1.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -0.75), Vec3::new(0.0, 0.0, 0.75), Vec3::new(1.0, 0.0, 1.0)]);
        let arc = measurement_arc(&flat, MeasurementKind::Dihedral(0, 1, 2, 3), 0.4).unwrap();
        assert!(arc.points.is_empty() && arc.ends[0].distance(Vec3::new(0.4, 0.0, 0.0)) < 1e-5);
        // 180 degrees: a half circle, turning about the bond.
        let anti = molecule(&[Vec3::new(1.0, 0.0, -1.0), Vec3::new(0.0, 0.0, -0.75), Vec3::new(0.0, 0.0, 0.75), Vec3::new(-1.0, 0.0, 1.0)]);
        let arc = measurement_arc(&anti, MeasurementKind::Dihedral(0, 1, 2, 3), 0.4).unwrap();
        assert!(arc.points.iter().all(|p| p.z.abs() < 1e-6) && arc.middle.y.abs() > 0.39);
    }

    #[test]
    fn distance_matches_known_3_4_5_triangle() {
        let m = molecule(&[Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.0, 4.0, 0.0)]);
        assert!((measure(&m, MeasurementKind::Distance(0, 1)) - 5.0).abs() < 1e-4);
    }

    #[test]
    fn angle_matches_known_right_angle() {
        let m = molecule(&[Vec3::new(1.0, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 1.0, 0.0)]);
        assert!((measure(&m, MeasurementKind::Angle(0, 1, 2)) - 90.0).abs() < 1e-3);
    }

    #[test]
    fn dihedral_matches_known_trans_and_cis_arrangements() {
        let trans = molecule(&[
            Vec3::new(-1.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, -1.0, 0.0),
        ]);
        let angle = measure(&trans, MeasurementKind::Dihedral(0, 1, 2, 3)).abs();
        assert!((angle - 180.0).abs() < 1e-3, "expected ~180, got {angle}");

        let cis = molecule(&[
            Vec3::new(-1.0, 1.0, 0.0),
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
        ]);
        let angle = measure(&cis, MeasurementKind::Dihedral(0, 1, 2, 3)).abs();
        assert!(angle < 1e-3, "expected ~0, got {angle}");
    }

    #[test]
    fn dihedral_sign_follows_iupac() {
        // a up (+y), b at the origin, c along +z, d at -x: seen from b
        // toward c, +x lies left of +y, so d at -x is a clockwise quarter
        // turn from a: +90. With d at +x: -90.
        let clockwise = molecule(&[Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::new(-1.0, 0.0, 1.0)]);
        let angle = measure(&clockwise, MeasurementKind::Dihedral(0, 1, 2, 3));
        assert!((angle - 90.0).abs() < 1e-4, "expected +90, got {angle}");
        let counter = molecule(&[Vec3::new(0.0, 1.0, 0.0), Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), Vec3::new(1.0, 0.0, 1.0)]);
        let angle = measure(&counter, MeasurementKind::Dihedral(0, 1, 2, 3));
        assert!((angle + 90.0).abs() < 1e-4, "expected -90, got {angle}");
    }
}

#[cfg(test)]
mod same_tests {
    use super::MeasurementKind::*;

    #[test]
    fn a_measurement_read_backwards_is_the_same() {
        assert!(Distance(1, 2).same_as(&Distance(2, 1)));
        assert!(Angle(1, 2, 3).same_as(&Angle(3, 2, 1)));
        assert!(!Angle(1, 2, 3).same_as(&Angle(2, 1, 3)));
        assert!(Dihedral(1, 2, 3, 4).same_as(&Dihedral(4, 3, 2, 1)));
        assert!(!Dihedral(1, 2, 3, 4).same_as(&Dihedral(1, 3, 2, 4)));
        assert!(!Distance(1, 2).same_as(&Angle(1, 2, 3)));
    }
}

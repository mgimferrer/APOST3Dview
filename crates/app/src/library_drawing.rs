//! The drawings of the Build window's library: an entry's skeletal 2D
//! structure (`apost3dview_build::depiction`) painted with egui, as a tile
//! in the library panel or large in its card.
//!
//! Atoms other than carbon are labeled (with their hydrogens: NH₂, OH), a
//! carbon only at the end of a triple bond or when it binds; aromatic rings
//! get a circle. Where a ligand binds is blue: a halo on each donor atom, a
//! filled face on an η ring or double bond. The metal is a grey M with an
//! arrow from each neutral (L) donor, a line from each anionic (X) one, and
//! a dashed line from the centre of each η group; a group's open bond ends
//! in a wavy line.
//!
//! Area: Build (see `areas.rs`).

use std::collections::HashSet;

use apost3dview_build::Depiction;
use apost3dview_core::{element_data, BondOrder};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, Vec2};

use crate::windows::build::BUILD_BLUE;

/// The bonds' and carbon's ink.
const INK: Color32 = Color32::from_rgb(214, 217, 220);
/// The metal and its bonds.
const METAL_INK: Color32 = Color32::from_rgb(154, 160, 166);

/// An element's label color, lightened for the dark windows.
fn element_color(z: u32) -> Color32 {
    match z {
        7 => Color32::from_rgb(127, 156, 255),
        8 => Color32::from_rgb(255, 122, 110),
        16 => Color32::from_rgb(230, 200, 74),
        15 => Color32::from_rgb(255, 171, 82),
        9 | 17 => Color32::from_rgb(134, 210, 122),
        35 => Color32::from_rgb(200, 120, 100),
        53 => Color32::from_rgb(190, 120, 220),
        5 => Color32::from_rgb(240, 160, 160),
        14 => Color32::from_rgb(200, 180, 140),
        _ => INK,
    }
}

/// How large a drawing is made: the longest a bond may be, and the label
/// size, in points.
#[derive(Clone, Copy)]
pub(crate) struct DrawingSize {
    pub(crate) bond: f32,
    pub(crate) font: f32,
}

pub(crate) const TILE: DrawingSize = DrawingSize { bond: 21.0, font: 10.5 };
pub(crate) const CARD: DrawingSize = DrawingSize { bond: 36.0, font: 15.0 };

/// Paints `d` centred in `rect`.
pub(crate) fn paint(painter: &Painter, rect: Rect, d: &Depiction, size: DrawingSize) {
    let font = size.font;
    // Everything drawn, to fit: atoms, the metal, the open bond's end.
    let mut points: Vec<Vec2> = d.atoms.iter().map(|a| Vec2::new(a.at.x, a.at.y)).collect();
    if let Some(m) = d.metal {
        points.push(Vec2::new(m.x, m.y));
    }
    if let Some((_, end)) = d.open_bond {
        points.push(Vec2::new(end.x, end.y));
    }
    if points.is_empty() {
        return;
    }
    let (min, max) = points.iter().fold((Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)), |(lo, hi), p| (lo.min(*p), hi.max(*p)));
    let pad = font * 1.2;
    let span = (max - min).max(Vec2::splat(1e-3));
    let scale = size.bond.min((rect.width() - 2.0 * pad) / span.x).min((rect.height() - 2.0 * pad) / span.y).max(4.0);
    let middle = (min + max) / 2.0;
    let at = |p: Vec2| rect.center() + (p - middle) * scale;
    let atom_at = |k: usize| at(Vec2::new(d.atoms[k].at.x, d.atoms[k].at.y));
    let line_width = (scale * 0.055).max(1.0);
    let ink = Stroke::new(line_width, INK);

    // Which atoms carry a label.
    let n = d.atoms.len();
    let mut degree = vec![0usize; n];
    let mut in_triple = HashSet::new();
    for &(a, b, order) in &d.bonds {
        degree[a] += 1;
        degree[b] += 1;
        if order == Some(BondOrder::Triple) {
            in_triple.insert(a);
            in_triple.insert(b);
        }
    }
    let donor_atoms: HashSet<usize> = d.donors.iter().flatten().copied().collect();
    let labeled: Vec<bool> = (0..n)
        .map(|k| d.atoms[k].atomic_number != 6 || degree[k] == 0 || (degree[k] <= 1 && (in_triple.contains(&k) || donor_atoms.contains(&k))))
        .collect();
    let label_radius = font * 0.62;

    // Where it binds, under everything.
    let blue_fill = BUILD_BLUE.gamma_multiply(0.32);
    let blue_wide = BUILD_BLUE.gamma_multiply(0.55);
    for group in &d.donors {
        match group.as_slice() {
            [a] => {
                painter.circle(atom_at(*a), font * 0.85, blue_fill, Stroke::new(line_width, BUILD_BLUE));
            }
            [a, b] => {
                painter.line_segment([atom_at(*a), atom_at(*b)], Stroke::new(font * 0.9, blue_wide));
            }
            _ => {
                let ring = d.rings.iter().find(|r| r.len() == group.len() && r.iter().all(|x| group.contains(x)));
                match ring {
                    Some(ring) => {
                        let corners: Vec<Pos2> = ring.iter().map(|&k| atom_at(k)).collect();
                        painter.add(Shape::convex_polygon(corners, blue_fill, Stroke::new(font * 0.5, blue_wide)));
                    }
                    None => {
                        let chain = chain_order(group, &d.bonds);
                        painter.add(Shape::line(chain.iter().map(|&k| atom_at(k)).collect(), Stroke::new(font * 0.9, blue_wide)));
                    }
                }
            }
        }
    }

    // Bonds.
    let aromatic_bonds: HashSet<(usize, usize)> = d
        .aromatic_rings
        .iter()
        .flat_map(|&r| {
            let ring = &d.rings[r];
            (0..ring.len()).map(move |t| {
                let (a, b) = (ring[t], ring[(t + 1) % ring.len()]);
                (a.min(b), a.max(b))
            })
        })
        .collect();
    let cut = |k: usize| if labeled[k] { label_radius } else { 0.0 };
    for &(a, b, order) in &d.bonds {
        let (pa, pb) = (atom_at(a), atom_at(b));
        let dir = (pb - pa).normalized();
        let (p, q) = (pa + dir * cut(a), pb - dir * cut(b));
        painter.line_segment([p, q], ink);
        let normal = Vec2::new(-dir.y, dir.x);
        let offset = scale * 0.16;
        let ring_of = d.rings.iter().find(|r| {
            (0..r.len()).any(|t| {
                let (x, y) = (r[t], r[(t + 1) % r.len()]);
                (x, y) == (a, b) || (x, y) == (b, a)
            })
        });
        match order {
            Some(BondOrder::Double) | Some(BondOrder::Aromatic) if !(order == Some(BondOrder::Aromatic) && aromatic_bonds.contains(&(a.min(b), a.max(b)))) => {
                let dashed = order == Some(BondOrder::Aromatic);
                let (p2, q2) = match ring_of {
                    // Inside the ring, a little shorter.
                    Some(ring) => {
                        let centre = ring.iter().map(|&k| atom_at(k).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / ring.len() as f32;
                        let middle = (p.to_vec2() + q.to_vec2()) / 2.0;
                        let side = if (centre - middle).dot(normal) > 0.0 { 1.0 } else { -1.0 };
                        let shorten = (q - p).length() * 0.12;
                        (p + normal * offset * side + dir * shorten, q + normal * offset * side - dir * shorten)
                    }
                    None => (p + normal * offset, q + normal * offset),
                };
                if dashed {
                    painter.extend(Shape::dashed_line(&[p2, q2], ink, 2.5, 2.0));
                } else {
                    painter.line_segment([p2, q2], ink);
                }
            }
            Some(BondOrder::Triple) => {
                painter.line_segment([p + normal * offset, q + normal * offset], ink);
                painter.line_segment([p - normal * offset, q - normal * offset], ink);
            }
            _ => {}
        }
    }
    for &r in &d.aromatic_rings {
        let ring = &d.rings[r];
        let centre = ring.iter().map(|&k| atom_at(k).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / ring.len() as f32;
        let radius = ring.iter().map(|&k| (atom_at(k).to_vec2() - centre).length()).fold(f32::MAX, f32::min) * 0.58;
        painter.circle_stroke(centre.to_pos2(), radius, ink);
    }

    // The metal and how each donor binds, or the open bond.
    if let Some(m) = d.metal {
        let metal = at(Vec2::new(m.x, m.y));
        let metal_ink = Stroke::new(line_width, METAL_INK);
        for group in &d.donors {
            if let [a] = group.as_slice() {
                let from = atom_at(*a);
                let dir = (metal - from).normalized();
                let start = from + dir * if labeled[*a] { label_radius } else { font * 0.3 };
                let end = metal - dir * label_radius * 1.15;
                if d.x_donors.contains(a) {
                    painter.line_segment([start, end], metal_ink);
                } else {
                    let head = font * 0.42;
                    painter.line_segment([start, end - dir * 2.0], metal_ink);
                    let side = Vec2::new(-dir.y, dir.x) * head * 0.55;
                    painter.add(Shape::convex_polygon(vec![end, end - dir * head + side, end - dir * head - side], METAL_INK, Stroke::NONE));
                }
            } else {
                let centre = (group.iter().map(|&k| atom_at(k).to_vec2()).fold(Vec2::ZERO, |a, b| a + b) / group.len() as f32).to_pos2();
                let dir = (metal - centre).normalized();
                painter.extend(Shape::dashed_line(&[centre, metal - dir * label_radius * 1.15], metal_ink, 3.0, 2.5));
            }
        }
        painter.text(metal, Align2::CENTER_CENTER, "M", FontId::proportional(font), METAL_INK);
    } else if let Some((a, end)) = d.open_bond {
        let from = atom_at(a);
        let to = at(Vec2::new(end.x, end.y));
        let dir = (to - from).normalized();
        let start = from + dir * cut(a);
        let wave_at = start + (to - start) * 0.62;
        painter.line_segment([start, wave_at], ink);
        let normal = Vec2::new(-dir.y, dir.x);
        let wave: Vec<Pos2> = (0..=12)
            .map(|t| {
                let f = (t as f32 / 12.0 - 0.5) * 2.0;
                wave_at + normal * f * font * 0.75 + dir * (f * std::f32::consts::PI * 2.0).sin() * font * 0.18
            })
            .collect();
        painter.add(Shape::line(wave, ink));
    }

    // Labels: the element, its hydrogens on the side away from its bonds,
    // its charge.
    let main = FontId::proportional(font);
    let small = FontId::proportional(font * 0.72);
    for k in (0..n).filter(|&k| labeled[k]) {
        let atom = &d.atoms[k];
        let p = atom_at(k);
        let color = element_color(atom.atomic_number);
        let symbol = element_data(atom.atomic_number).symbol;
        let symbol_rect = painter.text(p, Align2::CENTER_CENTER, symbol, main.clone(), color);
        if atom.hydrogens > 0 {
            let neighbours = d.bonds.iter().filter_map(|&(a, b, _)| if a == k { Some(b) } else if b == k { Some(a) } else { None });
            let mut pull = 0.0;
            for b in neighbours {
                pull += atom_at(b).x - p.x;
            }
            if d.metal.is_some() && donor_atoms.contains(&k) {
                pull += d.metal.map(|m| at(Vec2::new(m.x, m.y)).x - p.x).unwrap_or(0.0);
            }
            let left = pull > 0.1;
            let count = if atom.hydrogens > 1 { atom.hydrogens.to_string() } else { String::new() };
            let h_width = painter.layout_no_wrap("H".into(), main.clone(), color).size().x;
            let count_width = if count.is_empty() { 0.0 } else { painter.layout_no_wrap(count.clone(), small.clone(), color).size().x };
            let x = if left { symbol_rect.left() - h_width - count_width } else { symbol_rect.right() };
            painter.text(Pos2::new(x, p.y), Align2::LEFT_CENTER, "H", main.clone(), color);
            if !count.is_empty() {
                painter.text(Pos2::new(x + h_width, p.y + font * 0.3), Align2::LEFT_CENTER, count, small.clone(), color);
            }
        }
    }
    for (k, atom) in d.atoms.iter().enumerate() {
        if atom.charge != 0 {
            let p = atom_at(k);
            let sign = if atom.charge < 0 { "\u{2212}" } else { "+" };
            let text = if atom.charge.abs() > 1 { format!("{}{sign}", atom.charge.abs()) } else { sign.to_string() };
            painter.text(p + Vec2::new(font * 0.5, -font * 0.45), Align2::LEFT_CENTER, text, small.clone(), element_color(atom.atomic_number));
        }
    }
}

/// An η chain's atoms in bond order (allyl, a diene).
fn chain_order(group: &[usize], bonds: &[(usize, usize, Option<BondOrder>)]) -> Vec<usize> {
    let in_group = |k: usize| group.contains(&k);
    let neighbours = |k: usize| bonds.iter().filter_map(move |&(a, b, _)| if a == k { Some(b) } else if b == k { Some(a) } else { None });
    let start = group.iter().copied().find(|&k| neighbours(k).filter(|&x| in_group(x)).count() <= 1).unwrap_or(group[0]);
    let mut order = vec![start];
    while order.len() < group.len() {
        let last = *order.last().unwrap();
        match neighbours(last).find(|&x| in_group(x) && !order.contains(&x)) {
            Some(next) => order.push(next),
            None => break,
        }
    }
    order
}

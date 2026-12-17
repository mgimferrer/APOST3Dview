# The electrostatic potential against Gaussian's

APOST-3Dview computes the molecular electrostatic potential exactly
(`crates/core/src/esp.rs`: the density as Hermite expansions of its
primitive pairs, McMurchie-Davidson, Boys function; compact groups of pairs
far from a point through their exact multipole moments). The test
`cargo test --release -p apost3dview-core --test esp_cubes` compares it with
Gaussian 16's `cubegen 8 potential=scf` on an 80-point grid per axis (every
third point, those more than 0.5 bohr from a nucleus). Run on valhalla,
2026-12-17 (`esp.sh`; also in
`/home/mgimferrer/CALCULS/2027-VISUALIZER-XX/wfx-validation/esp/`).

Here: the water triplet (UB3LYP/cc-pVTZ) and BiCl3 (B3LYP/def2-TZVPP, an
ECP: the nuclear charge is the file's, 23 for Bi, as Gaussian's). Kept local
for their size: closed-shell water, [Fe(CN)5NO]2- and the doublet
[Fe(CN)5NO]3- (`fixtures/esp/`).

A cube prints its origin and step to six decimals (bohr), so a grid point
here can sit 4e-5 bohr from Gaussian's: next to a nucleus, where the
potential changes fast, that alone is up to 1e-3 au. The test allows 2e-5 of
the value, 1e-6 au and the potential's gradient times 6e-5 bohr.

| Molecule | Largest difference | Beyond 2 bohr of the nuclei | Of the allowance |
|---|---|---|---|
| H2O | 5.4e-4 au | 3.6e-6 au | 0.51 |
| H2O triplet | 5.5e-4 au | 7.0e-6 au | 0.48 |
| BiCl3 (ECP) | 1.3e-4 au | 6.1e-6 au | 0.12 |
| [Fe(CN)5NO]2- | 3.7e-4 au | 4.1e-6 au | 0.21 |
| [Fe(CN)5NO]3- | 2.4e-4 au | 6.7e-6 au | 0.38 |

The multipole expansions give the same potential as every pair evaluated
exactly, within 1e-10 au (same test).

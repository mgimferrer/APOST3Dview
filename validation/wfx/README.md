# .wfx and .wfn files against the .fchk of the same calculation

APOST-3Dview reads the AIM wavefunction formats `.wfx` and `.wfn` (occupied
orbitals as uncontracted Cartesian primitives). These calculations write the
same wavefunction as `.wfx` or `.wfn` and as `.fchk`, and the test
`cargo test --release -p apost3dview-core --test aim_files` checks, at every
point of a 0.3-bohr grid, that the orbitals and the total and spin densities
from each `.wfx`/`.wfn` equal those from its `.fchk`. Run on valhalla,
2026-12-17 (inputs and outputs also in
`/home/mgimferrer/CALCULS/2027-VISUALIZER-XX/wfx-validation/`).

## gaussian/ (Gaussian 16 A.03)

One job per format, `<job>-wfx` (`output=wfx`) and `<job>-wfn` (`output=wfn`),
each with the `.fchk` of the same step (formchk). A first set with both
formats from two steps of one job was replaced: near-degenerate orbitals can
turn between the steps (the Cl 2p of BiCl3, at 10⁻⁵).

| Job | Method / basis | What it covers |
|---|---|---|
| H2O-ccpVTZ | B3LYP/cc-pVTZ | pure d and f |
| H2O-631Gstar | B3LYP/6-31G* | Cartesian d |
| H2O-T-ccpVTZ | UB3LYP/cc-pVTZ, triplet | open shell, spin density (in a .wfn, from the order of the orbitals) |
| H2O-MP2-ccpVTZ | MP2/cc-pVTZ, density=current | natural orbitals of the MP2 density |
| BiCl3-def2TZVPP | B3LYP/def2-TZVPP | ECP on Bi (the .wfx's core density, EDF, not added) |
| BiCl3-def2QZVPP | B3LYP/def2-QZVPP | g functions (Cartesian g primitives) and an ECP |

The two nitroprusside anions, [Fe(CN)5NO]2- (B3LYP/def2-TZVP, `NP`) and the
reduced doublet [Fe(CN)5NO]3- (UωB97X-D/def2-TZVP, `RNP`), are checked the
same way but kept out of the repository for their size (40 MB): local
`fixtures/wfx/`.

## orca/ (ORCA 6.1.1)

One calculation each, written as `.wfx` and `.wfn` by `orca_2aim` and as
`.fchk` by APOST-3D's `orca2fchk.py` (from the same `.gbw`): H2O B3LYP/cc-pVTZ,
the triplet (UKS B3LYP/cc-pVTZ), BiCl3 B3LYP/def2-TZVPP (ECP), and H2O
CASSCF(4,4)/def2-SVP. For the CASSCF, `orca_2aim` writes only the five
natural orbitals occupied by more than one electron (9.9854 of 10 electrons):
the file's density is compared with the `.fchk`'s natural orbitals it holds,
and APOST-3Dview says, when it opens such a file, that weakly occupied
orbitals are missing.

## apost3d/ (APOST-3D 5.0.2, TFVC)

APOST-3D run on the `.fchk` of `H2O-T-ccpVTZ-wfx` and `BiCl3-def2TZVPP-wfx`
(and locally of `NP-wfx`, `RNP-wfx`, with EOS). The test
`cargo test --release -p apost3dview-core --test aim_tfvc` computes the TFVC
atoms from the density of each `.wfx` alone (`tfvc_weights`, a port of
APOST-3D's `khi`) and finds APOST-3D's radius ratios to 2 × 10⁻¹⁶, and the
shares of the atoms (fragments) in the spin density integrate to APOST-3D's
spin populations (reduced nitroprusside: NO +1.1173, Fe −0.1707 against
−0.1704). Electron counts are checked only for atoms without a core (H, and
Bi, whose core the ECP replaced: 21.489 against 21.492): a 1s core is far
narrower than any grid step.

## Results

| Comparison | Largest difference, of the peak |
|---|---|
| Occupied orbitals (24 file pairs) | 2.3 × 10⁻⁶ (.wfn, eight digits); .wfx 1.2 × 10⁻⁷ |
| Total densities | 1.4 × 10⁻⁷ |
| Spin densities | 2.8 × 10⁻⁶ |
| TFVC radius ratios vs APOST-3D (4 molecules) | 2.2 × 10⁻¹⁶ |
| TFVC radius ratios from the .fchk density vs APOST-3D (68 reference results, 1616 pairs; `--test tfvc_ratios`) | 2.2 × 10⁻¹⁶ |

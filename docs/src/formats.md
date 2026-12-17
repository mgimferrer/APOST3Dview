# File formats and what is validated

## Files APOST-3Dview opens

| File | Written by | What APOST-3Dview reads |
|---|---|---|
| `.fchk` | Gaussian, Q-Chem, PySCF (through APOST-3D's `apost3d.py`) | The geometry, the basis set and the molecular orbitals (restricted, restricted open shell, unrestricted), and the density matrices stored in it, mean-field and correlated |
| `.molden` | PySCF, ORCA (`orca_2mkl -molden`) | The geometry, the basis set and the orbitals with their occupations |
| `.wfx`, `.wfn` | Gaussian (`output=wfx`, `output=wfn`), ORCA (`orca_2aim`), and the many programs that write these AIM formats | The geometry and the occupied orbitals (molecular or natural) with their occupations, as uncontracted primitives |
| `.cube` | Any program (Gaussian cube format) | The geometry and the grid of values (the first one, when a file holds several) |
| `.xyz` | Any program | The geometry, or several one after the other (a reaction path, an optimization; ORCA's `.allxyz` too), with the energies on their comment lines (see [Reaction paths and other frames](frames.md)) |
| `.apost.json` | APOST-3D | APOST-3D's results (see [APOST-3D results on the molecule](results.md)) |
| `.a3dview` | APOST-3Dview | A session (see [Sessions](sessions.md)) |

Basis functions up to g are supported, pure and Cartesian (Cartesian g only in `.wfx` and `.wfn` files), with or without effective core potentials (ECPs). With an ECP, densities are valence densities, as in the files themselves: the core density a `.wfx` may carry (its EDF section) is not added, so a density from a `.wfx` is the one the `.fchk` of the same calculation, and APOST-3D, give.

A `.wfx` or `.wfn` file holds only the occupied orbitals, so there is no LUMO to draw. A `.wfx` says which orbitals are alpha and which beta. A `.wfn` doesn't: when every occupation is at most 1 and the orbital energies start again from low values partway through the list (Gaussian and ORCA write the beta orbitals after the alpha ones), the orbitals from there on are taken as beta, which gives the spin density; otherwise the file is read as spin-summed, with no spin density. ORCA's `orca_2aim` writes only the natural orbitals of a correlated wavefunction occupied by more than one electron. Their density then lacks the weakly occupied ones, and APOST-3Dview says so when it opens such a file (a `.wfx` states how many electrons there are). ORCA's own conventions in `.molden` files (the normalization in the coefficients and the sign of some f and g functions) are recognized and undone.

APOST-3D's input files also end in `.inp`, like some Molden files; APOST-3Dview tells them apart and explains that an APOST-3D input can't be opened (open the job's `.fchk` or `.apost.json` instead).

## What is validated

The orbitals APOST-3Dview computes were compared, at every point of the grid, with the cube files the programs write themselves. The calculations and the cubes are in the [`validation` folder](https://github.com/mgimferrer/APOST3Dview/tree/main/validation) of the source repository, one folder per program with a README, and the comparisons run as tests on every change to the code.

| Program | File | What it covers | Largest difference (RMS, of the peak value) |
|---|---|---|---|
| Gaussian 16 (cubes from Chemcraft) | `.fchk` | s, p, Cartesian d, pure d, f and g, an ECP, an unrestricted triplet | 1.5 to 5.6 × 10⁻⁷ |
| Q-Chem 6.3 | `.fchk` | pure d, f and g, Cartesian d, an unrestricted triplet | 1.3 to 2.1 × 10⁻⁷ |
| PySCF 2.14 | `.molden` | s, p, Cartesian d, pure up to g, an unrestricted triplet | 2 to 5 × 10⁻⁶ (the cubes' five digits) |
| ORCA 6.1.1 | `.molden` | s, p, d, f, g, an unrestricted triplet, an ECP, CASSCF natural orbitals and density | at most 1.6 × 10⁻⁶ |

The electrostatic potential was compared with Gaussian 16's (`cubegen potential=scf`) at every third point of its cubes: water closed and open shell, BiCl3 with an ECP, and two nitroprusside anions. It agrees to the cubes' precision (their five digits and the six decimals of their grid's position), within 7 × 10⁻⁶ au more than 2 bohr from the nuclei.

`.wfx` and `.wfn` files were compared with the `.fchk` of the same calculation, at every point of a grid: Gaussian 16 writing each format in one job with its `.fchk`, and ORCA 6.1.1 writing both with `orca_2aim` next to the `.fchk` of APOST-3D's `orca2fchk.py`. The cases cover a closed shell, a triplet and a doublet transition-metal complex, Cartesian and pure d, f and g functions, Bi with an ECP, and the natural orbitals of an MP2 and a CASSCF density. Every occupied orbital agrees within 2.3 × 10⁻⁶ of its peak (the `.wfn` files' eight digits; a set of degenerate orbitals compared through their summed density), and every total and spin density within 3 × 10⁻⁶.

Densities were checked against the density matrices Gaussian writes itself, evaluated independently at every grid point (water at several basis sets, BiCl3 with an ECP and g functions, a triplet's total and spin densities): they agree to about 2 × 10⁻⁷ of the value. Correlated densities, through their natural orbitals, agree with their density matrices to 2 to 7 × 10⁻⁷ (CASSCF, CISD and FCI from PySCF, and Gaussian's MP2 density).

On the APOST-3D side, APOST-3Dview is tested on every change against APOST-3D's own reference results: every file loads, every value it lists can be read, and the input APOST-3Dview writes is read back as APOST-3D reads it. The atomic weights APOST-3Dview rebuilds from a results file agree with APOST-3D's own at 105 points per system to 10⁻¹⁵ (TFVC and Becke-rho atoms), and the EFOs it draws from them and APOST-3D's unweighted orbital file agree with APOST-3D's own cube files of the same EFOs at every point of 16 cubes, to the 5 digits the cube files are written with.

Point groups (Molecule window, Build window's Symmetry) were compared with pymatgen's on 29 structures at two tolerances, 0.01 and 0.1 Å: 18 molecules built with their ideal symmetry (from C1 to Ih, linear ones included) and 11 geometries from real calculations (the examples and the Gaussian validation files). All agree. Every ideal molecule is also shaken by up to 0.02 Å in the tests, and symmetrizing it gives its group back exactly.

These files open like any other, and are a quick way to try orbitals and densities.

# Orbitals and densities

APOST-3Dview draws molecular orbitals and densities straight from a `.fchk` (Gaussian, Q-Chem, PySCF) or `.molden` file (PySCF, ORCA): it evaluates the wavefunction on a grid itself, so no cube file has to be made first. It also shows `.cube` files written by any program. Everything drawn this way is a surface of the molecule, and all of them are listed together in the **Surfaces** window.

This chapter uses files from the `validation` folder of the [source repository](https://github.com/mgimferrer/APOST3Dview/tree/main/validation) and the H2O-CAS44 example.

## Generating orbitals

Open the `.fchk` or `.molden` file, then open the **Surfaces** window (or click **Orbitals...** in the **Molecule** window). Under **Generate orbitals and densities**, every molecular orbital is listed with its number, its energy in Hartree, its spin and whether it is occupied; the HOMO and LUMO are marked. For an unrestricted calculation there are two lists, alpha and beta.

<img class="window" src="images/surfaces-window.png" alt="The Surfaces window after generating the HOMO and LUMO of water">

1. Tick the orbitals you want (nothing is ticked when a file opens). **HOMO/LUMO** ticks the HOMO and LUMO (of both spins, for an unrestricted calculation); **Range:** with **Select range** ticks a range of orbitals; **Clear** unticks everything.
2. Choose the grid: **Low**, **Medium** (the default, a grid spacing of 0.28 Bohr, close to Chemcraft's) or **High**, or **Custom** with a spacing of your own. **Box padding (Bohr)** is how far the grid reaches beyond the outermost atoms: if an orbital's surface looks cut flat on one side, raise it.
3. Click **Generate 2 orbital(s)** (the button counts what is ticked).

The orbitals are added to the list of surfaces, named "HOMO", "LUMO", "MO 12", or "MO 12 (beta)" for an unrestricted calculation. Generating an orbital again replaces it and keeps how it was drawn.

![The HOMO of water](images/surfaces-homo.png)

## Densities

Above the list of orbitals, tick **Total density**, and for an open-shell calculation also **Spin density** (alpha minus beta), then click the generate button. The total density starts translucent around the molecule, the spin density with both signs. With another calculation of the same molecule open at the same geometry, **Change in density from** draws the difference of the two ([The change between two calculations](results/change.md)).

### The density of an atom or a fragment

With APOST-3D results of real-space atoms (TFVC, the default, or Becke) attached to the file, **Part:** below the density boxes draws a part of the molecule's density instead of the whole: a fragment of the results, or the atoms selected in the view. What is drawn is the part's share of the density, w(r)ρ(r), where w(r) is the sum of the weights of its atoms in APOST-3D's atomic definition (between 0 and 1 at each point, adding up to 1 over all atoms). Its volume integral is the part's electron population as APOST-3D reports it, and the parts of a molecule add up to its whole density. The same applies to the spin density: the share of each fragment shows where its unpaired electrons are, for instance on a metal and on a non-innocent ligand. The surface is named after its part, "Spin density of 7 NO (TFVC)", and sessions keep it. The weights come from the results file. Without APOST-3D results of real-space atoms (a wavefunction alone, from a `.fchk`, `.molden`, `.wfx` or `.wfn`, or results of Hilbert-space atoms such as Mulliken or Löwdin), **Part:** draws the share of the selected atoms with TFVC atoms that APOST-3Dview computes from the density itself, exactly as APOST-3D does: for every reference result of APOST-3D the two agree to the last digit. The surface's name then says "(TFVC)" too.


![The spin density of triplet water](images/surfaces-spin-density.png)

When the `.fchk` holds a correlated density matrix (Gaussian's MP2, CI or CC density, or the CASSCF, FCI, CISD or CCSD density written by APOST-3D's `apost3d.py` script for PySCF), the densities are those of the correlated wavefunction, evaluated through its natural orbitals. When the file holds both a mean-field and a correlated density, a **Density:** menu chooses between them (*SCF* or *MP2*, for example). The surface's name says which density it is: "Total density (MP2)".

### The electrostatic potential on a density surface

A total density of the whole molecule can show the molecular electrostatic potential (the potential that the nuclei and the electrons create around the molecule): red where it is negative, where an electron-rich site would attract a positive charge, blue where it is positive, and white at zero. To make one, with the `examples/electrostatic-potential/nitroaniline.fchk` example (4-nitroaniline, B3LYP/def2-TZVP) or any file of your own:

1. Open the file and click **Orbitals...** to open the Surfaces window.
2. Set **Box padding (Bohr)** to 7: potential maps are drawn on a density surface farther out than usual, and a box too small cuts it flat.
3. Tick **Total density** (with **Part:** at *Whole molecule*) and click **Generate 1 surface(s)**.
4. In the surface's settings, set **Isovalue:** to 0.002 (or 0.001, the other common choice; the default 0.05 lies much closer to the atoms).
5. Tick **Colored by the electrostatic potential**.

<img class="window" src="images/surfaces-potential-window.png" alt="The Surfaces window with the total density colored by the electrostatic potential">

The surface turns opaque, as potential maps usually are (**Translucent** turns it back, to see the atoms inside), and a legend gives the range. **Automatic** takes the range that covers 95% of the surface; untick it and set **Range ±** (in atomic units) to compare several molecules on one scale, or to bring out weak features. In 4-nitroaniline the amino group's side is positive and the nitro group's negative, the push and pull of the molecule:

![The density of 4-nitroaniline at 0.002, colored by the electrostatic potential](images/surfaces-potential.png)

The potential is computed exactly at every point, from the wavefunction's basis functions and the nuclei's charges, as quantum chemistry programs compute it; with a pseudopotential, the charge of the nucleus is reduced by its core electrons, as in the file. It agrees with Gaussian's own (`cubegen potential`) to the precision of its cube files. For a small molecule it takes a fraction of a second; for a large one (a hundred atoms) up to half a minute, in the background: the molecule can be turned meanwhile, the colors appear when ready, and an export waits for them. Sessions keep the coloring and its range.

## Natural orbitals

For a correlated density, the **Orbitals:** menu at the top of the **Surfaces** window also offers its natural orbitals, for example *Natural orbitals (CASSCF)*. They are listed by occupation, largest first, each with its occupation number. **Frontier** ticks the two either side of the gap (the last natural orbital with an occupation above 1 and the first below), **Fractional** ticks those between 0.02 and 1.98, **Clear** unticks them all.

<img class="window" src="images/surfaces-natural-orbitals.png" alt="The natural orbitals of the CASSCF(4,4) water example">

In a file like this (a correlated density stored by `apost3d.py`), the file's own orbitals are listed as *Orbitals of the file*: they aren't SCF orbitals, and the file stores no orbital energies for them.

## Cube files

Open a `.cube` file like any other file. When a structure with the same geometry is already open (its `.fchk`, or other cubes of the molecule), the cube becomes one more surface of it; otherwise it opens as a new structure. Cube files in Bohr and in Ångstrom are both read.

## Showing and editing surfaces

Below the generation part, the **Surfaces** window lists every surface of the structure, with its isovalue:

- Click a name to show that surface alone and edit it.
- Tick the boxes to show several together, for example the HOMO and the LUMO, or an orbital inside the total density. **Show all** and **Hide all** do it for every surface.
- The arrows move a surface up or down the list. **Sorted** puts the list in order and keeps it so as surfaces are added: densities first, then the orbitals by number (MO 9 before MO 10), the orbitals of each analysis, and cube files. Moving a surface by hand switches **Sorted** off, so an order you made is never changed for you.
- **×** removes a surface.

The settings of the surface selected, under its name:

- **Isovalue:** where the surface is drawn, and **Refinement:** 1x, 2x or 3x, which smooths a coarse grid by interpolating it. They take effect as soon as you stop typing or dragging.
- **Both signs (+/-)**: the positive and negative lobes, or the positive one only.
- **Translucent**, and the **opacity** slider: see the atoms and other surfaces through this one.
- **Positive:** and **Negative:** colors, and **Swap** to exchange them.
- **Apply to all surfaces** gives every surface of the structure these settings. **Default** goes back to the default isovalue, colors and opacity.

New orbitals and cubes always start at the default settings (an isovalue of 0.075), so a surface you tuned for one picture doesn't change the next ones. To make your settings the start for every new surface on purpose, click **Use for new surfaces**; while they differ from the defaults, the window says so, and **Reset** goes back.

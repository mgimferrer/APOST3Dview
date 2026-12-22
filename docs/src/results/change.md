# The change between two calculations

What happens to a molecule when it is oxidized, reduced or excited is a difference between two calculations. APOST-3Dview shows that difference directly: every value of one APOST-3D run minus the same value of another, on the molecule, in the tables and in figures, as it shows the values of one run.

<img src="../images/case-ferrocenium-change.png" alt="Ferrocenium minus ferrocene: the change in fragment spin populations, all on Fe, in fragment charges, mostly on the rings, and in the density">

Ferrocenium minus ferrocene, at the same geometry: the change in the spin populations (left), in the charges (center) and in the density (right, blue where electrons were gained, red where they were lost). The oxidation leaves its spin on Fe and most of the charge on the rings.

## Showing a change

1. Open the results of both calculations (two `.apost.json` files, together or one after the other). They must be the same molecule: the same elements, the same number of each.
2. In the Molecule window, click the calculation you are interested in, for example the oxidized form.
3. In the APOST-3D window, choose the other calculation in **Change from:**, for example the neutral form. The row is there whenever another open structure has results and the same atoms.

The values shown are now those of this calculation minus those of the other one. With nothing on the molecule yet, the change in the charges is shown. The Show menu lists the other changes: spin populations, bond orders, oxidation states, local spin, energies, on fragments and atoms and between them. A positive change in a charge means that electrons were lost there, a positive change in a bond order that the bond became stronger. Everything else in the window works as for one run: pairs seen from one fragment or chosen, values on chosen atoms, colors, labels and the legend, whose title begins with "Change in".

**None** in the same menu gives the values themselves back.

Single numbers (the reliability index R) and the tables of orbitals are not subtracted: an EFO of one calculation need not correspond to the same row of the other. Key numbers and Tables keep showing this calculation's own.

## Both values and the change

Under the choices, the table gives for each fragment, atom or pair the value in the other calculation, the value in this one, and the **Change**, for pairs with the **Largest changes** first. **Copy** and **Copy pairs** put the three columns on the clipboard for a spreadsheet.

A closed-shell calculation has no spin populations in its results file. They are zero, and are taken as zero.

## How the two are matched

The line under the menu says how many fragments and atoms match, and how far apart the two geometries are (RMSD):

- Atoms are matched by their places when the two structures lie on each other, and by their numbers otherwise. If the two files list the elements in another order, align one structure onto the other first ([Aligning related molecules](../molecule.md#aligning-related-molecules)).
- Fragments are matched by their atoms, whatever their numbers. If the fragments are not the same in both runs, only the values on atoms are compared.

Atoms in molecules such as TFVC are found from the density of each calculation, so their boundaries move a little between the two, and part of a change in a charge comes from that. In the example above, the charge of Fe changes by +0.06, and it would change by +0.13 with the atoms of ferrocene kept for both densities.

An amber line says when the two calculations differ in more than the state of the molecule: another functional, basis set or atomic definition. Part of the change then comes from that.

## The change in density

When both calculations have the same geometry, **Draw the change in density** draws the density of this calculation minus that of the other: the positive color where electrons were gained, the negative one where they were lost. It appears in the Surfaces window as any other surface, at ±0.004 e/bohr³ to begin with. The Surfaces window offers the same as **Change in density from**, next to the total density, also for wavefunction files without APOST-3D results.

It is computed from both wavefunctions on one grid, so no cube files are needed. For two different geometries it is not offered: the difference would only show the atoms that moved.

## Which calculations to run

- Oxidation or reduction: the same functional and basis set with one electron less or more, the same fragments in both APOST-3D inputs. At the geometry of the first (a vertical change) the density can be compared as well. At its own optimized geometry, the change includes the relaxation of the structure.
  Check that an open-shell calculation converged to the state you want, here to the lowest one (in Gaussian, `stable=opt`): the change belongs to that state.
- An excited state: in Gaussian, a TD-DFT calculation with `density=current` writes the density of the excited state into the `.fchk` as a second density, next to that of the ground state. Add `DENS 2` to the APOST-3D input to analyze it, otherwise the ground state is analyzed. The other calculation is the ground state.

Sessions keep which calculation the change is from. Both have to be there when the session is opened again.

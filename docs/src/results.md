# APOST-3D results on the molecule

Every APOST-3D run writes a results file, `<job>.apost.json`, next to its text report `<job>.apost`. APOST-3Dview reads that file (never the text report) and shows what is in it on the molecule, in tables, and in the **APOST-3D** window.

## Opening results

Open the `<job>.apost.json` file: its `.fchk` (the one APOST-3D read, in the same folder) opens with it, and the **APOST-3D** window opens with the results. If the `.fchk` is already open, the results are added to it.

Opening the `.fchk` instead shows the calculation alone. When its results are next to it, the **APOST-3D** window says so and offers **Open these results**.

Before showing anything, APOST-3Dview checks that the results belong to this `.fchk`: the same atoms at the same positions, the same number of basis functions and the same SCF energy. Results of another calculation are refused, with a red **Results not loaded** box in the window that says what differs. Two other boxes can appear: one when APOST-3D stopped before the end of the run (with its message; what was written before the stop is still shown), and one when no `.fchk` was found next to the results (the geometry then comes from the results file, and orbitals aren't available).

## The APOST-3D window

<img class="window" src="images/first-start-apost-window.png" alt="The APOST-3D window with a results file open">

From the top:

- **Results** and **New input**: the results, or an APOST-3D input for this `.fchk` (see [Making an APOST-3D input](input.md)).
- One line with the atomic definition, the wavefunction and the number of fragments, and **Run**, folded: the results file, the job, the APOST-3D version, when the run started, the wavefunction, the basis functions, the electrons, the energy and the analyses.
- **On the molecule**: what is drawn on the molecule (below).
- The values of what is shown, as a table, or for a pair quantity as a heat map with the strongest pairs.
- **Key numbers**: the run's single numbers, such as the reliability index R of the oxidation states. For GEOS, **d_occ** is how far the electron assignment is from the EFO occupations (0 for an ideal one), and **Delta d_occ** how much farther the runner-up assignment would be: the larger, the clearer the assignment.
- **Tables**: the tables of the analyses (EFOs, OSLOs, frontier occupations), one at a time.
- **Fragments**: the fragments as APOST-3D defined them, with their atoms. Click one to select its atoms in the view (<kbd>Cmd</kbd>-click or <kbd>Ctrl</kbd>-click adds them to the selection). Atoms in no fragment are named here, as a check that the fragments were defined as intended.
- **Input** and **Text report**: APOST-3D's input and its text report, as they are, with **Copy** and **Copy all**.

## What to show: the Show menu

At first nothing is drawn on the molecule. Choose what to show in **Show**, under **On the molecule**:

- *Fragments*: each fragment as a soft translucent envelope in its own color. The atoms keep their element colors.
- Any value APOST-3D computed. The menu groups them by where they live:
  - *Fragment values* and *Atom values*: one value on each fragment or atom, such as a charge, a spin population or an oxidation state. A fragment is colored by its value, an atom gets a colored halo.
  - *Between fragments* and *Between atoms*: one value for each pair, such as a bond order or an interaction energy.
  - *Energy partitioning (IQA)*, when the run has one (see [Energy partitioning (IQA)](results/iqa.md)).

![The Show menu](images/results-show-menu.png)

The box next to **Show** hides what is shown without losing the choice.

Some values come from the diagonal or off-diagonal part of a matrix, and the menu names them by that: an *intra* value lies within one atom or fragment (the local spin, a localization index, a self-energy), an *inter* value lies between two (a bond order, a spin coupling, an interaction energy). When two matrices name a part the same way, the menu adds the matrix it comes from, as in *(exchange-only bond orders, TFVC)* and *(improved bond orders, TFVC)*.

Values that follow from others (electron populations and counts, valences, overlap populations) and the Mulliken values printed for comparison in a run with another atomic definition are left out; tick **Also list other values**, at the end of the menu, to list them too.

## Pair values: seen from one, or chosen pairs

A pair quantity, such as a bond order or an interaction energy, is shown in one of two ways, chosen in **Pairs:**.

**Seen from one** (the default) shows it from one atom or fragment at a time: that one is drawn in gold and named in **Seen from**, and every other one takes the color of its value with it. Click another atom or fragment in the view, or choose it in **Seen from**, to see the values from there. A click on a fragment in the **Fragments** list, or on a row of the heat map or of the strongest pairs, does the same. **Numbers on:** **Chosen atoms** (or **Chosen fragments**) writes the values only on the ones you add, while the colors stay on all: for two rings alike by symmetry, for example, the numbers of one ring are enough. A click in the view sets the focus here, so select them with an Alt/Option-drag box.

**Chosen pairs** shows only the pairs you pick, much as **Measure** shows the distances you pick. Clicks in the view then select atoms as usual:

- With one atom selected, **Add the strongest pairs of** adds its three pairs of largest magnitude (often its own bonds).
- With two atoms selected, **Add pair** adds theirs, with its value on the button.

Each pair is listed with its value and a **×** to take it away, and **Remove all pairs** empties the list. **Drawn as:** chooses how they look:

- **Lines**: a bonded pair's bond takes the pair's color; any other pair gets a thin line between the two atoms. A line that would pass through another atom bows around it.
- **Bridges**: a translucent bridge around the two atoms, in the pair's color.

All pairs are drawn equally thick: their color, on the scale fitted to the pairs shown (or a fixed one), and their value tell them apart. Each value sits beside its line, clear of it; when two would overlap, one moves a line up or down, and any value can be dragged in the view to another place. Sessions keep the pairs, how they are drawn and where their values were dragged.

![Chosen pairs between atoms in the water dimer: O1's two bonds, the repulsive O1-O4 pair bowing around H6 and the hydrogen bond O1-H6](images/results-chosen-pairs.png)

### Pairs between fragments

For a quantity between fragments (an inter-fragment bond order or interaction energy), **Chosen pairs** works the same way, with fragments instead of atoms: select an atom of a fragment for its strongest pairs, or an atom of each of two fragments for their pair.

- **Lines** go from one fragment's center to the other's. Fragments in no pair are drawn light gray.
- **Bridges** enclose all the atoms of both fragments, joined between their centers.

Two neighboring fragments are usually bonded, and then the line between their centers runs inside the bond between them: for such pairs, use **Bridges**. Lines suit fragments apart, such as two ligands across a metal. One or two pairs read best; with more, the bridges overlap. To see all the pairs of one fragment, **Seen from one** remains the clearer view.

![A pair between fragments drawn as a bridge: the repulsive interaction between the two rings of ferrocene](images/results-fragment-pair.png)

## Colors, labels and the legend

- **Colors**: **Automatic** fits the scale to the values shown. **Fixed** keeps a range of your own for this quantity, in every open structure, so figures of different systems compare. Signed quantities use a red to blue scale through gray: charges and spins red when negative and blue when positive, energies blue when attractive (negative) and red when repulsive. Other quantities use a gray to blue scale.
- **Logarithmic colors**, for signed quantities: the colors follow the order of magnitude, so small values keep their sign's color next to large ones.
- **Reverse colors**, for signed quantities: swaps red and blue, for a figure that should follow another convention. Sessions remember it.
- **Values on the molecule** prints each value, **with names** above it (atom names follow the **Labels:** setting of the **Molecule** window). With **beside them** (the default) each value is placed next to its atom or fragment, clear of atoms, bonds, halos and envelopes and of the other values, and joined to it by a thin line that runs to the atom's edge (for a fragment, to its envelope): nothing in the picture is covered, and which value belongs to which atom reads at a glance, even for an atom behind another. The lines keep clear of other atoms, bonds and values too. Drag a value to put it somewhere else: its line follows, and the others keep clear of it. **Put the values back** returns the ones you dragged to the places the program chose. Sessions keep where each was dragged. Untick it to print each value on its atom or fragment instead; then, in a crowded view, a label that would cover another moves a line up or down or is left out. Either way, the value of an atom hidden behind others is left out. **decimals** is **auto**, or a number you choose, and **label size** sets their size. Every value is still in the window's tables, and turning or zooming the view brings labels back. In a very crowded view a value may have to sit a little away from its atom: hiding atoms that don't matter (the hydrogens, for instance) gives the values room.
- **Values on:** **All atoms** (or **All fragments**), or **Chosen atoms** (**Chosen fragments**) for the values of a few only, such as the charges of the atoms a discussion is about. Select them in the view (click, or Alt/Option-drag a box; for fragments, any atom of each) and click the **Add** button below it (it names them: "Add F2", or "Add the 3 selected atoms"); **×** takes one out. Their colors are fitted to the chosen ones. Offered for one value per atom or fragment (charges, spins, populations, a matrix's diagonal), not for pairs, which have **Chosen pairs**. Sessions keep the chosen ones.
- **Bond thickness from bond orders** draws each bond by its bond order. It is off by default, since equal bonds usually look better in figures.

The legend in the corner names what is shown and gives the scale. It is drawn into exported images too, at the same size relative to the picture; **legend size** makes it larger for a figure printed small, such as one of three parts side by side on a page.

## Values as numbers

Below **On the molecule**, the values of what is shown are listed, with **Copy** (or **Copy matrix**) to paste them into a spreadsheet. For a matrix, a line says what its diagonal and its off-diagonal mean and gives its total; the heat map shows every pair (hover over a cell for its value, click it to see the molecule from its row), and **Strongest pairs** lists the pairs by size.

With two atoms selected, **Selected pair** lists every pair value APOST-3D computed for them.

## The analyses

- [Fragments, charges and bond orders](results/fragments.md)
- [Local spin](results/local-spin.md)
- [Energy partitioning (IQA)](results/iqa.md)
- [Effective fragment orbitals and OSLOs](results/efos-oslos.md)
- [The change between two calculations](results/change.md): any of these values as its change from another calculation of the same molecule

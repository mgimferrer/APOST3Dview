# Looking at a molecule

This chapter uses `CH3F-GEOS.fchk` from the `examples` folder (`examples/CH3F-GEOS`), but any `.fchk`, `.molden`, `.xyz` or `.cube` file works the same way.

## Moving around

- Rotate: drag with the mouse (either button) or the trackpad. The rotation is free in every direction, over the top too. The arrow keys rotate as well, two at once for a diagonal.
- Pan: <kbd>Shift</kbd>+drag.
- Zoom: scroll over the molecule, or pinch on a trackpad. Scrolling over a window scrolls only that window.
- Spin: <kbd>Space</kbd>, or **Spin (Space)** in the bar along the bottom, turns the molecule continuously in the direction of the last arrow key pressed; the number next to it is the speed. Press <kbd>Space</kbd> again to stop.

Every control is listed in [Mouse and keyboard](controls.md).

## How the molecule is drawn

The **Molecule** window sets how the structure shown is drawn:

- **Style:** how atoms and bonds are drawn, one style for everything shown (see [Styles](#styles) below). The sliders under it set the sizes of the chosen style: **atom size** and **bond radius** for **Ball and stick**, **stick radius** for **Sticks** and **Thin sticks**, **atom size** for **Space-filling**.
- **Labels:** **None**, **Number** (1), **Element** (C) or **Both** (C1). With labels on, a **label size** slider and a color button appear.
- **Hide hydrogens** hides every hydrogen atom; **Show all** shows every hidden atom and bond again, and makes all bonds solid.

Bonds are found from the distances between atoms. A bond that is missing, or one that shouldn't be there, can be fixed by hand (below).

### Styles

<figure>
<img src="images/molecule-styles.png" alt="An Fe d EFO of ferrocene drawn in the four styles">
<figcaption>The same Fe d EFO of ferrocene (the FeCp2-EOS-OSLO example) in the four styles.</figcaption>
</figure>

- **Ball and stick** (the default): atoms as balls joined by bonds.
- **Sticks**: every atom is a round joint as thick as its bonds, so orbitals and densities aren't covered by balls. The sticks are as thick as the bonds of **Ball and stick** to start with.
- **Thin sticks**: the same, much thinner: the molecule as a skeleton under large surfaces, useful for big complexes.
- **Space-filling**: atoms as van der Waals spheres (**atom size** 1), without bonds, to show how a molecule fills space, for example how bulky ligands shield a metal.

The colors are the same in every style. In the two stick styles, an atom without a visible bond (an ion, or an atom whose bonds you hid) stays a ball, so it doesn't disappear, and a bond drawn thicker by its bond order (APOST-3D results) gets joints as thick. Fragment envelopes, atom halos, their values and atom labels keep the size they have in **Ball and stick**, so APOST-3D pictures read the same in every style. Each style keeps its own sizes: switching to another style and back gives the same picture. Sessions and your own looks remember the style; the **Default** and **Publication** looks don't change it.

### Bond orders

Double, triple and aromatic bonds are drawn as two or three sticks where their order is known. A file opened usually doesn't say (an .fchk or .xyz has only atoms), so its bonds are drawn as one stick, as always, until you ask:

![Fe(CO)6 2+ (the FeCO6-EOS example) with its bond orders read from the distances: six C≡O drawn as three sticks, the Fe-C bonds as one](images/molecule-bond-orders.png)

- **From distances** reads every bond's order from its length, as **Clean (C)** does: aromatic rings are found as such (drawn as a solid stick and a dashed one inside the ring), the others are single, double or triple, and no atom gets more bonds than its valence allows (plus one formal charge, for the O of C≡O). Bonds to metals are left out.
- **From APOST-3D**, for results with bond orders, rounds them: from 2.5 triple, from 1.7 double, in a ring from 1.15 aromatic (ferrocene's Cp C-C are 1.23), outside rings from 1.5 double, otherwise single. Bonds to metals are left out.
- **Forget** draws every bond as one stick again. **Shown** switches the drawing off without forgetting them.

They are never written into your files; sessions keep them. The parallel sticks lie in the plane of the atoms' other bonds; in the two stick styles an atom with such a bond gets a joint that holds all its sticks. In the [Build window](building.md) you can also set a bond's order yourself, and molecules built there come with theirs.

## Selecting atoms and bonds

Click an atom to select it, and click more atoms to add them; click a selected atom again to take it out. A click on a bond selects the bond. To select many atoms at once, hold <kbd>Alt</kbd> (<kbd>Option</kbd> on a Mac) and drag a box around them. <kbd>Esc</kbd> clears the selection, and the bar along the bottom names what is selected.

While something is selected, the **Molecule** window shows what can be done with it, under **With the selection**:

<img class="window" src="images/molecule-window.png" alt="The Molecule window with two atoms selected">

- **Hide selected** hides the selected atoms and bonds.
- With two atoms selected: **Create bond** if they aren't bonded (for a contact too long to be found automatically), or **Hide bond** if they are.
- With two to four atoms selected: **Add distance**, **Add angle** or **Add dihedral** (below). With one atom selected, a line says how many more to click.
- With bonds selected: **Solid**, or **Dashed (TS)** for a bond forming or breaking in a transition state.
- **Clear (Esc)** clears the selection.

## Measuring

Select two atoms for a distance, three for an angle, or four for a dihedral, in that order (the angle is at the second atom, the dihedral is about the bond between the second and the third). Then click **Add distance**, **Add angle** or **Add dihedral**, in the **Molecule** window or in the **Measure** window. A measurement already made (the same atoms, in either order) is not added again: the button reads **Already measured** and its row is highlighted in the **Measure** window.

<img class="window" src="images/measure-window.png" alt="The Measure window with a distance and an angle">

Each measurement is drawn as a dashed line with its value beside the bond, or inside the angle, always readable over the molecule. Each angle and dihedral is also marked by a thin arc, so that it is clear which one a value belongs to: an angle's arc runs between its two bonds at its middle atom, and a dihedral's goes around the middle of its central bond, from the first bond's direction to the last's, as seen along the central bond (a dihedral of 0° is a single short line). Angles at the same atom get arcs one inside the other. Untick **Arcs** in the **Measure** window to draw them without. Drag a value to move it: a thin line, in the value's color, keeps it joined to what it measures (the bond's middle, or the arc), as values beside their atoms are; **Put the labels back** returns the dragged ones to their own places. The **Measure** window lists the measurements (**×** removes one, **Remove all** every one), and **Label style** sets the font size, bold, the unit of distances (**Ångstrom** or **Bohr**), the decimal places and the colors.

![A distance and an angle in fluoromethane](images/molecule-measurements.png)

## Undo and the History

Every action can be undone: <kbd>Cmd</kbd>+<kbd>Z</kbd> (<kbd>Ctrl</kbd>+<kbd>Z</kbd> on Windows and Linux) undoes the last one, and <kbd>Cmd</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd>, or <kbd>Ctrl</kbd>+<kbd>Y</kbd>) does it again. An action is anything that changes the picture or what a session records: hiding atoms or bonds, a measurement added, moved or removed, a surface generated, removed, shown or hidden, its isovalue or colors, what the APOST-3D window shows, the look in **Appearance**, an edit in **Build**, a structure opened or closed (closing one by mistake is undone like anything else). Turning, moving or zooming the view, selecting atoms, which structure is shown, where windows are and the export settings are not actions.

**History** in the toolbar lists the actions, newest at the top ("Hid 2 atoms (H2, H3)", "Isovalue of HOMO: 0.075 → 0.03", "Added distance O1-H2"). Click one to go back to just after it; the actions after it turn grey and can be redone until you do something new. Undo reads nothing again from the files: a surface removed comes back at once. Changes to one thing made in quick succession (a name typed, a value typed twice) are one action. The list keeps the last 100 actions while the program is open; sessions don't keep it, and opening a session starts a fresh one.

<img class="window" src="images/history-window.png" alt="The History window after a few actions">

## Coordinates

**Coordinates...** in the **Molecule** window opens the Cartesian coordinates of the structure, in Ångstrom or Bohr, as a table of atomic numbers (**Standard**) or element symbols (**Symbol XYZ**). **Copy** puts them on the clipboard. **Save as .xyz...** writes them as an `.xyz` file, in Ångstrom, for any structure: from a `.fchk`, a `.molden` or a cube file, a results file, a built copy, or the frame shown of a path. The save dialog opens in the file's folder with its name.

## Several structures

Open as many files as you like: the **Molecule** window lists them, and clicking a name shows that structure. Each structure keeps its own view: going back to one gives back the view it was left with, and a structure shown for the first time is framed. The view is kept as it is between two structures with the same geometry (two files of the same molecule). With **Keep the view when switching structures** ticked, the next structure is seen with the same orientation and zoom, centered on it: handy for comparing related molecules, or for [panels of several structures](figures.md#panels-of-several-structures). Hidden atoms, the selection and measurements belong to each structure; the look of the scene ([Appearance](appearance.md)) is shared by all.

### Aligning related molecules

Related molecules from separate calculations (two metals with the same ligands, two oxidation states) often come out of their programs turned differently, so the same view shows them differently. To show them the same way, align one onto the other on matching atoms:

1. In the first structure, select three or more atoms (click them one after the other; for a complex, the metal and a few ligand atoms).
2. Switch to the other structure and select the matching atoms, in the same order.
3. Click **Align onto** followed by the first structure's name in the **Molecule** window.

The structure is now seen exactly as the other one (**Keep the view when switching structures** is turned on): the matched atoms lie on the same spots, lit the same way, and stay so as you turn either one. The window says how well the atoms matched (the RMSD, in Å). Nothing in the files changes: orbitals, densities and APOST-3D values stay where they were computed; only the view is turned. **Undo alignment** goes back to the structure's own coordinates. Sessions keep the alignment.

<img src="images/case-be-mg-aligned.png" alt="Be and Mg complexes aligned on their C-M-C cores, the frontier natural orbitals of each">

Be(cAAC)₂ and Mg(cAAC)₂, two separate CASSCF calculations, with Mg aligned onto Be on the metal, the two carbene carbons and their nitrogens (RMSD 0.339 Å): both are seen in the same orientation and at the same scale, so their frontier natural orbitals (HONO, LUNO) compare directly. Made as a panel figure, see [Figures and videos](figures.md).

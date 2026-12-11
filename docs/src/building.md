# Editing a molecule

The **Build** window builds and changes a geometry: add atoms, groups, ligands and molecules, set a distance, an angle or a dihedral, turn a group about a bond, move atoms, delete atoms, change an element. Edits never touch a file or the structure opened from it. The first edit makes a copy, and every edit can be undone.

**Build** is in the toolbar once **Building and editing molecules** is ticked. APOST-3Dview asks at the first start, and **Features...** in the About window changes it later.

![Ethane turned to eclipsed in the Build window: the copy under the original, the blue frame and status bar of the Build mode](images/build-window.png)

## The Build mode

While the Build window is open, the view has a thin blue frame and the status bar is blue, starting with "Building:" and the name of the structure. Close the window (or click **Build** in the toolbar again) and the app is exactly as before.

Clicks select atoms as always, and the edits act on the selection, in the order the atoms were clicked. <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Z</kbd> undoes, <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>Z</kbd> redoes, <kbd>Delete</kbd> deletes the selected atoms (or, with no atoms selected, the selected bonds) and <kbd>D</kbd> switches dragging atoms on or off. These keys work only while the Build window is open, and never while you type in a field. Every key and gesture of Build mode is also listed in [Mouse and keyboard](controls.md).

## Edits go to a copy

Nothing happens when the window opens. At the first edit, APOST-3Dview makes a copy of the structure shown, named after it with "(edited)", places it right under the original in the Molecule window's list and shows it. The original stays as it was. Later edits go to the same copy while it is the structure shown.

The copy takes the geometry, the bonds (including those made with **Create bond**), how they are drawn, hidden atoms and measurements. It doesn't take the wavefunction, orbitals, surfaces or APOST-3D results: those belong to the calculation, and stay with the original.

The copy's name is in the **Name:** field at the top of the window. **Continue in a new copy** keeps the copy as it is now and goes on in a new copy of it, so you can keep several stages side by side.

The frames of a path can't be edited. Open each frame as a structure (Frames window) to edit one geometry.

## Adding atoms, groups and ligands

The **Add** section at the top of the Build window works like GaussView or Chemcraft: pick something, then click where it goes.

![tBu picked, the pointer on a hydrogen of ethane: the tBu is drawn in blue outlines where it would go, and the status bar says "Click to replace H5 by tBu"](images/build-add.png)

1. Pick an element (H, C, N, ... or any element in **Table…**), or a group from one of the categories under the elements: **Groups**, **Rings**, **Ligands**, **Molecules** and **Mine** (your own groups). The categories start closed. Clicking one opens its panel beside the Build window, with every entry drawn (see [The library panel](#the-library-panel) below); clicking an entry picks it and closes the panel. Or type part of a name in the find field (<kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>F</kbd>): "carbene", "phosphine", "Dipp", "η5"; the panel opens with what matches.
2. Move the pointer over the molecule. Before you click, the view shows in blue outlines where the new atoms would go, the atom under the pointer is ringed, and the status bar says exactly what a click will do, for example "Click to replace H5 by tBu".
3. Click. It is one edit (made in the copy, undone with <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Z</kbd>), and the new atoms are left selected, so **Turn about**, dragging or <kbd>C</kbd> act on them right away.

What is picked stays picked, so several clicks add several groups. <kbd>Esc</kbd> or **Select** gives clicks back their usual meaning (a second <kbd>Esc</kbd> clears the selection).

What a click does depends on where:

- On a hydrogen: the group takes its place, bonded to the same atom along the same direction. An element brings its own hydrogens: C gives CH3, N gives NH2, O gives OH.
- On another atom: the group bonds to it on its free direction, the empty corner left by its neighbours and lone pairs (a tetrahedron, a triangle or a line, as the atom's valence asks; at a metal, the site its other ligands leave). An element changes the atom instead; with **Adjust hydrogens** ticked (the default) its hydrogens are added or removed to fit (C to N on a CH3 gives NH2, a ring C to N in benzene gives pyridine). H on an atom adds one hydrogen.
- In empty space: the group goes there as a separate piece, on the plane through the middle of the view. A group's open bond gets a hydrogen (tBu gives isobutane); a ligand or a molecule goes as it is.

The new bond has the typical length for its two atoms (the same table **Clean (C)** uses), and the group is turned about it to where it has the most room, which also makes it staggered. Nothing else moves: <kbd>C</kbd> tidies everything when you want it.

On a metal, what is picked goes on one of the metal's free sites: see the next section.

### The library panel

![The Ligands panel beside the Build window, in sections, with the card of 2,2'-bipyridine: its drawing, κ²N,N′ · L₂ · neutral](images/build-library.png)

The panel shows a category's entries as tiles, each with a drawing of the entry and its short name under it. It is not a window: it closes when you pick something, press <kbd>Esc</kbd>, click the category again or click anywhere outside it and the Build window (that click does nothing else). It covers the view, not the windows. Whatever is picked stays picked after it closes.

- **Recent** comes first: the last eight entries you picked, kept between sessions on this computer.
- **Groups** and **Ligands** are in sections. Groups: Alkyl, Aryl, Alkenyl, alkynyl, cyano, Carbonyl, O, N, S and Si, B, P (by the atom that bonds and what is on it). Ligands: Carbon donors, Carbenes, Nitrogen donors, Phosphorus donors, Oxygen and sulfur donors, Anionic, Bidentate, Pincers (mer), Facial tridentate, Tetradentate and macrocycles and π ligands (by how many atoms bind, and how).
- The drawing shows where an entry binds. Blue marks the donor atoms (a halo on each) or the ring or double bond of an η ligand (a filled face). The metal is a grey M with an arrow from each neutral donor (an L donor, a lone pair), a plain line from each anionic one (an X donor: the O⁻ of acac, the N⁻ of a porphyrin) and a dashed line from the centre of an η ring. A group ends in a wavy bond where it goes on. Aromatic rings are drawn with a circle; formal charges where they sit (the N⁺ and O⁻ of a nitro group, the B⁻ of Tp).
- The corner of a ligand's tile says how it binds: κC, κ²N,N′, κ³P,N,P′ (the atoms that bind, primed when they are the same element), η⁵, η²:η².
- Pointing at a tile shows its card: the drawing large, the full name, how it binds with its type in the covalent bond classification (L for a neutral two-electron donor, X for an anionic one: CO is L, acac LX, Cp L₂X, a porphyrin L₂X₂) and its charge as a free ligand, and where its coordinates come from.

Everything in a drawing is worked out from the entry itself, the same atoms and bonds the builder places, so a drawing can't show something other than what you get. The 2D layouts are made once from each entry by RDKit, when the library is written; your own groups are drawn flat from their 3D shape. A test checks every entry: its drawing has exactly its atoms, marks the donors the builder uses, and the common ligands come out with their known κ or η, L/X type and charge.

**Bond:** **single (1)**, **double (2)** or **triple (3)** says what bond an element is added with, and stays chosen like the element: with C, a click on a hydrogen gives CH3, =CH2 or ≡CH; with N, NH2, =NH or ≡N; with O, OH or =O. The atom it goes on gives up the hydrogens it no longer has room for, and its remaining hydrogens take its new shape (a CH3 becoming =CH- turns flat); its heavy neighbours never move. The status bar says so before the click ("Click to replace H4 by =CH2 (its atom gives up 1 more H)"), and says why when the element makes no such bond (O makes no triple bond). On a metal nothing is given up: an oxo (=O), imido or alkylidene ligand bonds as it is. A lone hydrogen added to a full atom doesn't replace anything: it protonates (H3O+, NH4+).

### Ligands on metals

![bpy picked, the pointer on the Fe of an Fe(CO)4 missing two cis corners: the two free sites are numbered markers, the bpy is drawn in blue outlines on them, and the status bar says "Click to bind bpy to Fe1 on sites 1 and 2 (cis)"](images/build-ligands.png)

Pick a ligand (or a group, or a CO) and point at a metal. Small numbered markers appear on the metal's free sites, the ones the ligand would take are filled, the ligand is drawn in blue outlines where it would go, and the status bar says it: "Click to bind bpy to Fe1 on sites 1 and 2 (cis)". When it can go on in more than one way (cis or trans, fac or mer, which side), the status bar says "way 1 of 3": <kbd>Tab</kbd> shows the next way and <kbd>Shift</kbd>+<kbd>Tab</kbd> the one before. Pointing at a marker puts the ligand's first donor on that site (a pincer's middle donor, a monodentate ligand itself). Click to bind it: one edit, the ligand left selected.

The free sites are the empty corners of the shape the metal will have once the ligand is on, turned to fit the ligands already there. **Metal shape:** (shown while a ligand is picked and the structure has a metal) says which shape:

| Shape | Corners | Auto picks it for |
|---|---|---|
| Linear | 2 | 1 or 2 donors in all |
| Trigonal planar | 3 | 3 donors |
| Tetrahedral | 4 | 4 donors |
| Square planar | 4 | 4 donors on Ni, Pd, Pt, Rh, Ir and Au, or when the ligands there are already square |
| Trigonal bipyramidal, Square pyramidal | 5 | 5 donors (whichever the ligands there fit) |
| Octahedral | 6 | 6 donors |

**Auto** takes the smallest shape that fits the ligands already there (within 20°) and the new ligand's bite (within 13°): bpy on a bare metal goes square planar, not linear. Ligands added one at a time end up trans first, then square planar, then octahedral; for a tetrahedral metal (Ni(CO)4, ZnCl4) choose **Tetrahedral**. When nothing fits well, the best way is still offered and the status bar says so: **Clean (C)** with **Ideal** metals tidies it.

An η ligand bonds through all its ring (or π) atoms, drawn with a bond from the metal to each. A ring of five or more (Cp, Cp*, an arene) takes a face of the octahedron, three corners, and an allyl or a diene an edge, two, while everything fits in six corners: two Cp give ferrocene (staggered), an arene and three CO a piano stool, Cp and COD a CpRh(COD). Beyond six (Cp2ZrCl2) every donor takes one corner. An alkene takes one corner, and COD bonds through its two C=C as two donors.

Chelates, pincers, tripodal and macrocyclic ligands are moved as one rigid piece, their donors' directions fitted onto the sites (the same fit as aligning two structures), then moved in or out to their typical metal-donor lengths. A one-donor ligand is turned about its bond to where it has most room.

Metal-donor lengths are the covalent radii's, shortened where the radii are known to be long: carbonyls, cyanides and isocyanides by 0.25 Å (Fe-CO 1.83 Å), carbenes by 0.12, other carbon donors by 0.10, phosphorus by 0.15, sulfur and halides by 0.05, the ring atoms of η ligands by 0.05 (Fe-C 2.03 Å in ferrocene, the rings 1.63 Å from Fe). Low-spin radii are used for Mn, Fe and Co. These are starting values: set a distance, or Clean with **Ideal** metals, when it matters.

The Ligands category holds, besides the one-site ligands: bpy, phen, en, tmeda, acac, oxalate, dmgH, 8-quinolinolate, a dithiolate, dmpe and dppe; the pincers terpy, PNP (iPr and tBu), PCP (tBu), POCOP (tBu), NCN, a bis(imino)pyridine (Dipp) and a CNC bis(NHC)pyridine (Dipp); Tp and tacn (facial) and the linear triphos, PhP(CH2CH2PPh2)2; porphine, phthalocyanine, salen, cyclam and cyclen; and Cp, Cp*, indenyl, benzene, C6Me6, p-cymene, ethylene, acetylene, allyl, butadiene, COD, C7H7 and COT. Ligands that bond through a deprotonated C or O (PCP, NCN, acac) come without that hydrogen.

**Add hydrogens** gives the selected atoms (all atoms when none is selected) the hydrogens their usual valence asks for, and **Remove hydrogens** removes theirs. **Mirror** makes the mirror image, reflected left to right as seen: the other enantiomer. **New molecule** starts a new structure, without a file, from what is picked (methane with **Select**), so you can build from nothing; it is written into sessions like an unsaved copy.

### Your own groups

Select the atoms of a group in any structure, for example a ligand from a calculation. Exactly one bond must leave the selection: it says where the group bonds. Open **Mine**: under its tiles, type a name, tick **Ligand** if it should be listed with the ligands, and click **Save selection as a group**. It is saved as an .xyz file in the settings folder (**Open groups folder** shows it: copy the files to share them) and appears under **Mine**, drawn flat from its shape, with × to delete it.

### Where the groups come from

The common groups, rings and ligands, the chelates, macrocycles and η ligands are from Avogadro's fragment collection (BSD licence, which comes with the program as Avogadro-fragments-LICENSE.txt), the molecules and some ligands are PubChem 3D conformers, and the cAAC and Dipp are from a DFT structure (Chem. Sci. 2022, 13, 6583). The NHCs, the pincers, dppe, Cp*, C6Me6, p-cymene and a few groups are put together from those by the builder itself and tidied with Clean (the pincers around a square planar Pd, which is then taken away). A test checks every one: in one piece, no atoms too close, Clean changes its bond lengths by less than 0.2 Å, and placed on a bare Fe it makes only the bonds it should, its donors 1.6 to 2.9 Å from the Fe.

## Bond orders, making bonds and joining pieces

Click a bond to select it, then press <kbd>1</kbd>, <kbd>2</kbd>, <kbd>3</kbd> or <kbd>4</kbd>, or click **Single (1)**, **Double (2)**, **Triple (3)** or **Aromatic (4)**: the bond gets that order and, with **Adjust hydrogens** ticked, both its atoms gain or lose hydrogens and take their new shape. Ethane's C-C set to double gives ethylene, flat; to triple, acetylene; back to single, ethane. With several bonds selected, all of them change. A bond's order decides how it is drawn (see [Bond orders](molecule.md#bond-orders)), and **Clean (C)** keeps it.

With two atoms selected:

- **Bond (B)**, or <kbd>B</kbd>: a bond between them. Nothing moves.
- **Join (J)**, or <kbd>J</kbd>: two hydrogens go and their atoms bond (two benzenes give biphenyl); two other atoms each give up a hydrogen to make room, the one facing the other atom, so the new bond runs between them as you see them. When they are on two separate pieces, the smaller piece moves into place, at the typical bond length, turned where it has the most room, as an added group would. When they are on the same piece, a ring closes where it is: then **Clean (C)** or **Clean from bonds (Shift+C)** gives it its shape. The bond has the order chosen under **Bond:** in the Add section.

After **Bond (B)** or **Join (J)** the new bond is selected, so <kbd>1</kbd>, <kbd>2</kbd> or <kbd>3</kbd> right away changes its order, with the hydrogens following: two methyl groups joined give ethane, then <kbd>2</kbd> ethylene.

## Setting a distance, an angle or a dihedral

Select 2 atoms for a distance, 3 for an angle (the second is the vertex) or 4 for a dihedral. The value appears in a field. Type the new one and press <kbd>Enter</kbd> or **Set**. Distances are in the unit of Measure (Å or bohr), angles and dihedrals in degrees. Dihedrals have the IUPAC sign, as in Gaussian or ORCA: positive when, looking from the second atom to the third, the first bond turns clockwise to cover the last.

**Moves:** says what moves:

- **C2 and its side** (with C2 the last atom clicked, the default): the last atom and everything still connected to it once its bond is cut. For a dihedral, the bond cut is the middle one, so the whole group behind the third atom turns, every atom of it.
- **C2 alone**: the last atom only.
- **Both sides, half each**: each end with its side, by half the change.

The sides follow the bonds drawn. When the atoms are in one ring the sides can't move apart, and only the last atom moves (the window says so). To move a piece that the bonds join to the rest, hide the bond that joins it (Molecule window): it is cut there. To move two pieces together, join them with **Create bond**.

Under the field, a slider sets the same value by dragging: the molecule follows while you drag, and one drag is one step for <kbd>Cmd</kbd>/<kbd>Ctrl</kbd>+<kbd>Z</kbd>. Distances go from 0.5 to 4 Å, angles from 1 to 179°, dihedrals from -180 to 180°. What moves is what **Moves:** says.

With 2 atoms selected, **Turn** turns the second atom's side about their bond by the angle typed, in degrees.

## Moving, deleting and changing atoms

- **Move**: moves the selected atoms by the x, y and z typed (empty means 0), along the molecule's own axes.
- **Delete selected atoms**: deletes them and their bonds. Measurements that used them go too.
- **Delete the bond** (shown when bonds are selected: click a bond to select it): deletes the selected bonds, so the two atoms are no longer bonded. The atoms stay where they are and no hydrogens are added. Unlike hiding a bond in the Molecule window, this changes the structure: what moves with an edit, Clean, Join and saved sessions all follow it.
- **Element:** turns the selected atoms into the element clicked, or the one typed in **Other element:** and **Change**. Only the element changes: the hydrogens stay as they were.

After an edit the bonds stay as they were, so a stretched bond stays drawn. **Bonds from distances** works them out again from the distances, as when a file is opened.

## Dragging atoms

**Drag atoms (D)** (or the <kbd>D</kbd> key) lets you move atoms with the mouse. It is off whenever the Build window opens, so a drag only moves atoms when you switched it on, and closing the Build window switches it off.

While it is on:

- A drag from an atom moves it in the plane of the screen, following the pointer exactly.
- <kbd>Cmd</kbd>+drag (<kbd>Ctrl</kbd>+drag on Windows and Linux) from an atom turns what moves about its center: left and right about the screen's vertical, up and down about its horizontal.
- <kbd>Shift</kbd>+drag up or down from an atom moves it toward you or away (down brings it closer), the one direction a plain drag can't.
- A drag from empty space still rotates the view, and <kbd>Alt</kbd>+drag still draws a selection box. Clicks still select.
- <kbd>Esc</kbd> before releasing puts everything back where the drag started.

**Drag moves:** chooses what moves:

- **The atom (or the selection)**: the atom grabbed, or every selected atom when the one grabbed is selected. Select a group first, then grab any of its atoms.
- **Its piece**: everything bonded to the atom grabbed, directly or through other atoms, such as a whole ligand or a solvent molecule. Pieces follow the bonds drawn: hide a bond to cut a piece off.

Each drag is one edit: the first one makes the copy, and **Undo** takes a whole drag back. While you drag, the status bar says how far the atoms moved or how much they turned, and measurement labels follow the atoms, so you can drag a distance close to what you want by eye and then **Set** it exactly. Over an atom, the pointer becomes a hand.

## Clean and Clean from bonds

**Clean (C)** tidies the geometry from where it is: bond lengths typical for the two elements and the kind of bond (single, aromatic, double or triple, read from how long the bond is now), angles from the atom's electron domains (VSEPR: 180° for two, 120° for three, 109.5° for four, a little less with lone pairs, so water is bent and ammonia pyramidal), flat aromatic and sp2 centres, staggered single bonds, and no atoms on top of each other. It takes milliseconds, and it is a starting geometry for a calculation, not an optimization: the lengths and angles are typical values, not this molecule's.

- **Keep the symmetry** (on): the point group the structure has to within 0.01 Å stays exact.
- **Hold the selected atoms**: they don't move, and the rest adapts around them.
- **Metals:** **Keep as they are** (the default) leaves bond lengths and angles at metals alone, since simple rules describe them poorly. **Ideal** takes metal-ligand lengths from covalent radii and snaps the angles at a metal to the nearest ideal polyhedron (octahedral, tetrahedral, square planar, trigonal bipyramidal), for badly drawn complexes.
- Under **Advanced**, **Prefer staggered single bonds** can be switched off, to keep a conformation you set on purpose.

**Clean from bonds (Shift+C)** is for drawings too poor for Clean: everything flat, atoms on top of each other, a ring folded through itself. It builds the structure again from its bonds alone (which atoms are bonded to which) and the handedness of any stereocentre the drawing shows, then cleans it. The coordinates themselves hardly matter, so the bonds must be right: look at them before using it, and fix a missing or extra one with **Create bond** or by hiding it (Molecule window). The result is one sensible conformation, not necessarily the one you meant, and it is placed where the drawing was.

Both are one edit each, so **Undo** takes them back.

## Symmetry

The Molecule window shows every structure's point group on the **Point group:** line, also without the Build window. It is the group a quantum chemistry program would find: atoms where the symmetry puts them to within 0.0001 Å, about as tight as Gaussian, ORCA (10⁻⁴ bohr) and Q-Chem (10⁻⁵). A geometry optimized without symmetry is rarely that exact, so when the structure is close to a higher group the line names it too, with how far the atoms are from it: "C1 (C3v within 0.0005 Å)".

![CH3F from its calculation, C3v to 0.0005 Å: the Symmetrize list open, C3v previewed with its C3 axis and three mirror planes](images/build-symmetry.png)

In the Build window the Symmetry section says the same in its title, "Symmetry: C1, close to C3v (0.0005 Å)", so it can stay folded. Open it for:

- **Symmetrize...** opens the list of the point groups the structure is close to (within 0.3 Å), closest first. For each it gives the **Largest move**, how far the atom moving most would go, and the **RMS move** (root mean square), how far the atoms go on average. A large largest move with a small RMS move means one atom is out of place; both large, the whole structure is.
- Click a group and the view shows the structure with it: the atoms are drawn where the group puts them, those that move are outlined where they are now (with a line to where they go when they move more than 0.05 Å), and the group's symmetry elements are drawn: rotation axes as lines through the center (labeled C2, C3, ...), mirror planes as faint discs (for groups with at most four of them: the nine planes of an octahedron would hide the molecule), the inversion center as a dot. The status bar names the atom that moves most and how far. Pointing at another group draws its elements. The list opens with the group the title names already shown.
- Nothing moves until **Apply** (it reads "Apply C3v", for the group shown): the atoms go where the preview showed, the group exact to about 10⁻⁶ Å, so a program finds it. The center and the orientation stay as they are. Like every edit it goes to the copy and can be undone, and the status bar says how far the atoms moved. **Cancel**, <kbd>Esc</kbd>, folding the section, closing the Build window or another structure leave the structure as it was.
- **Standard orientation** turns and moves the coordinates as Gaussian orients a molecule: the center of nuclear charge at the origin and the main axis of the structure's symmetry (the highest group within 0.01 Å) along z, with x along a perpendicular C2 axis or in a mirror plane. The view turns with the molecule, so the picture doesn't change. It is never done on its own: only this button moves the coordinates that way.

Moves below about 0.01 Å can't be seen in the view: there the numbers and the drawn axes and planes say which group is which.

The list keeps only real choices. A lower group is left out unless it needs less than half the move of every higher group listed: a slightly irregular benzene offers D6h, not the twenty lower groups that each need nearly as much. Moves below 0.0001 Å count as none, so the rounding of a calculation's coordinates doesn't keep groups apart. **Show all groups** lists every group found instead, lower groups and other orientations of a group included, as other programs do. When the structure has no higher group nearby the section says so.

### Rough drawings

A molecule drawn by hand is often far from any group: an octahedral complex with every ligand a few tenths of an ångström off has nothing within 0.3 Å, and the section says "No higher symmetry within 0.3 Å". **Symmetrize...** then searches further, to 0.6, 1.0 and 1.5 Å in turn, and lists what the first of these finds together with what lies up to one step further (so a badly drawn benzene shows D6h, not only a lower group it happens to be nearer to). An amber note says how far it searched. With moves this large, look at the preview before applying it.

So that a wide search can't pair atoms the wrong way (the O of one carbonyl with the O of another), the groups found this way must also send bonds onto bonds: each bond of a usual length must land on two atoms near enough to be bonded. Bonds missing from the drawing, or drawn too long, don't count against a group, and pieces that aren't bonded to each other (the two molecules of a water dimer) are free to map onto each other. Different orientations of the same group count once here, the closest kept.

Averaging atoms over long distances makes the group exact but can leave odd bond lengths, so when **Apply** moves atoms more than 0.1 Å, Clean follows with the group kept, in the same edit: one **Undo** gives back the drawing. The status bar says "Symmetrized to Cs and cleaned (Cs kept)". The group the structure can reach is limited by its least symmetric part: five CO and a bent ligand on an Fe can be Cs at best, never C4v or Oh.

The section also shows each metal's **Metal shape:** how far its donors are from the ideal shape for their number, as the root mean square angle between their directions and the shape's corners: "Fe1: octahedral, 12° off". For five donors (and four) both shapes are named when they are about as close: "Fe1: square pyramidal, 8° off (trigonal bipyramidal 14°)". An η ring counts as one donor taking a face, so ferrocene reads as octahedral. This helps when the molecule as a whole can't be symmetric because its ligands differ. **Clean (C)** with **Metals:** **Ideal** makes the shape ideal.

The groups, rings, ligands and molecules of the Add section are exactly as symmetric as they nearly are in their sources (benzene D6h, a Cp ring C5v about its metal, a phenyl C2v about its bond), and groups and ligands are turned to the exact staggered or symmetric position, so what is built from them has its real point group: two Cp on an Fe give D5d, an arene and three CO on Cr give C3v.

The point groups are checked against pymatgen on 29 structures, from water to C60 and from ideal geometries to real calculations ([File formats and what is validated](formats.md)).

## Undo and saving

**Undo** and **Redo** go back and forth through the copy's edits, up to 200 of them, while the program runs.

**Save as .xyz...** writes the copy's coordinates, offering its name as the file name, so rename it first to get the file name you want. The comment line of the file says which file it was made from. After saving, the copy refers to that file, and its note in the Molecule window says "edited, saved".

A session keeps edited copies. A copy saved as a file is kept like any file. A copy not saved yet is written into the session itself, and such a session needs this version of APOST-3Dview or a later one (an older one says so instead of opening it). Closing an unsaved copy asks nothing, and undo can't bring it back, so save the ones you want to keep.

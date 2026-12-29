# Changelog

What changed in each version of APOST-3Dview, for its users. The newest version is at the top. Changes not yet in a release are under "Unreleased".

## 1.1.0 (2026-12-29)

The version described in the paper.

### New
- **The change between two calculations**: with two calculations of the same molecule open (oxidized and neutral, excited and ground state), **Change from:** in the APOST-3D window shows every value of one minus the same value of the other: charges, spin populations, bond orders, oxidation states, local spin and energies, on fragments, atoms and pairs, with a table of both values and the change to copy. Atoms and fragments are matched by themselves, and a different functional, basis set or atomic definition is said. At the same geometry, **Draw the change in density** draws where electrons were gained and lost, also for two wavefunction files without APOST-3D results (**Change in density from** in the Surfaces window). Sessions keep it. Guide chapter "The change between two calculations".
- **A picture reopens its scene**: a PNG exported with **Also save the session** carries the session inside it; opening (or dropping) the picture gives the scene back. The session inside names files only relative to the picture, never by their full path.
- **The EOS (and GEOS) occupation diagram**: in the APOST-3D window, each fragment a row and each EFO a dot placed by its occupation (not its energy), filled when its electron is assigned, the LO-FU gap shaded with R; hover names an EFO, a click draws it; saved as PNG (600 DPI) or SVG.
- **Undo for every action, and a History list**: Cmd/Ctrl+Z undoes the last action (hiding atoms, a measurement, a surface and its settings, what the APOST-3D window shows, the look, an edit in Build, a structure opened or closed), Shift+Cmd/Ctrl+Z (or Ctrl+Y) redoes it; **History** in the toolbar lists them and goes back to any. The view and the selection are not actions. Build's Undo and Redo are the same.
- **Values on chosen atoms or fragments**: in the APOST-3D window, **Values on:** **Chosen atoms** shows the values (charges, spins, populations...) of only the atoms you add from the selection, colored on their own scale; the same for fragments. Sessions keep them.
- **A moved measurement keeps a line to what it measures**: a distance, angle or dihedral value dragged away is joined to its bond or arc by a thin line, as values beside their atoms are; **Put the labels back** in the Measure window returns them.
- **Arcs for angles and dihedrals**: each angle is marked by a thin arc between its two bonds, each dihedral by an arc around its central bond, so it is clear which angle a value belongs to; angles at the same atom nest. On by default, **Arcs** in the Measure window turns them off, sessions keep the choice (older sessions reopen without them, as they were made).
- **Cite**: a button next to About shows what to cite (APOST-3Dview and the APOST-3D paper), each with Copy citation and Copy BibTeX, and links to the list of the methods' papers in APOST-3D's documentation.
- **The electrostatic potential on a density surface**: in the Surfaces window, a total density can be **Colored by the electrostatic potential**, computed exactly at every point (red negative, blue positive, with a legend and an automatic or set range). Checked against Gaussian's cubegen. Large molecules get it in the background; exports wait for it; sessions keep it. A new example, `examples/electrostatic-potential` (4-nitroaniline), and a guide section with the steps.
- **.wfx and .wfn files** (the AIM wavefunction formats written by Gaussian, ORCA's orca_2aim and many other programs) open like a .fchk: their orbitals, molecular or natural, the total density and, when the file tells the spins apart, the spin density. Checked point by point against the .fchk of the same calculation (Gaussian and ORCA; closed and open shell, s to g functions, an ECP, MP2 and CASSCF natural orbitals). A file whose orbitals hold fewer electrons than it states (ORCA leaves out weakly occupied natural orbitals) says so when it opens.
- **The share of selected atoms in a density without APOST-3D results**: Part: in the Surfaces window now also works for a wavefunction alone, with TFVC atoms computed from the density as APOST-3D computes them (identical to APOST-3D's for all its reference results).
- **Atomic and fragment densities**: with APOST-3D results of real-space atoms (TFVC, Becke), **Part:** in the Surfaces window draws a fragment's or the selected atoms' share of the total or spin density, w(r)ρ(r); its integral is their electron (spin) population as APOST-3D reports it, and the parts add up to the whole. Checked on CH3F: the fragment densities integrate to APOST-3D's populations within the grid's accuracy.
- **Turning the view the other way**: About > **Settings...** (was Features...) also has **Mouse**: **Inverted left and right** and **Inverted up and down**, for people used to the other direction. Kept per computer.
- **Ordering the surface list**: arrows move a surface up or down, and **Sorted** puts the list in order (densities, orbitals by number, the orbitals of each analysis, cube files) and keeps it so as more are generated; moving one by hand switches it off.
- **Editing a molecule**: a Build window (switched on at the first start, or in About > Features...) sets distances, angles and dihedrals (moving the last atom with its side, alone, or both sides by half), turns a group about a bond, moves, deletes and changes atoms. Edits go to a copy under the original, which never changes, can be undone and redone, and the copy is saved as .xyz or kept in sessions. Clean (C) tidies a geometry in milliseconds (typical bond lengths, VSEPR angles, flat rings, no overlaps, symmetry kept), and Clean from bonds (Shift+C) builds a badly drawn structure again from its bonds alone. Symmetry: every structure's point group in the Molecule window (as Gaussian, ORCA or Q-Chem would see it, and the higher group it is close to), and in the Build window the groups it is close to with their elements drawn in the view, Symmetrize, and Standard orientation. Atoms can also be dragged with the mouse (Drag atoms, key D: move, turn, toward or away, a whole piece at once). While the window is open the view has a blue frame and the status bar is blue. Guide chapter "Editing a molecule", and every key and gesture in "Mouse and keyboard".
- **Building molecules**: the Build window's Add section adds elements, groups (CH3, tBu, Ph, Dipp, OMe, NO2, CF3, OTf, SiMe3, PPh2, ...), rings, ligands (CO, phosphines, isocyanides, and the carbenes IMe, ItBu, IMes, IPr, SIMes, SIPr and cAAC) and molecules with a click: on a hydrogen it replaces it, on another atom it bonds on its free direction (an element changes the atom, its hydrogens adjusted), in empty space it goes apart. Before the click the view shows where the atoms would go and the status bar says what will happen. Also Add and Remove hydrogens, Mirror (the other enantiomer), New molecule (build from nothing), and your own groups saved from a selection. 97 groups, ligands and molecules, from Avogadro's fragment collection, PubChem and a DFT structure.
- **Ligands on metals**: pick a ligand and point at a metal to see its free sites, numbered, and where the ligand would go; Tab shows the other ways it can go on (cis or trans, fac or mer), pointing at a site puts its first donor there, and Metal shape forces a shape (linear to octahedral; Auto picks the smallest that fits, square planar for the usual d8 metals). Chelates and pincers go on as one piece, η rings take a face (two Cp give staggered ferrocene, an arene and three CO a piano stool), with typical metal-donor lengths (Fe-CO 1.83 Å). 40 new ligands: bpy, phen, en, acac, dppe and other chelates; the pincers terpy, PNP, PCP, POCOP, NCN, bis(imino)pyridine and CNC bis(NHC); Tp, tacn, triphos; porphine, phthalocyanine, salen, cyclam, cyclen; Cp, Cp*, indenyl, arenes, alkenes, allyl, dienes, COD, C7H7, COT.
- **Bond orders**: double, triple and aromatic bonds drawn as two or three sticks (aromatic: a solid and a dashed one) wherever the order is known. For an opened file, the Molecule window reads them from the distances or, for APOST-3D results, from APOST-3D's bond orders; sessions keep them, files are never changed. In the Build window: add an element with a double or triple bond (=CH2, ≡CH, =O, M=O), the atom it goes on giving up hydrogens and taking its new shape; set a selected bond's order with keys 1 to 4, both ends following (ethane, ethylene, acetylene); B bonds two atoms; a selected bond is deleted with the Delete key or Delete the bond; J joins two pieces (or closes a ring); a slider sets a distance, angle or dihedral by dragging. The library's groups come with their orders.
- **Chosen pairs**: in the APOST-3D window, **Pairs:** **Chosen pairs** shows a bond order, interaction energy or other pair quantity only for the pairs you pick, between atoms or between fragments, as Measure does for distances: select one atom for its strongest pairs, or two for their pair. They are drawn as lines (between atoms: a bonded pair's bond in the pair's color, a thin line otherwise; between fragments: from center to center) or as translucent bridges around both, all equally thick and colored by their value, the value beside each and draggable. **Seen from one** (the focus view) stays the default.

### Changed
- **Numbers on chosen atoms when seen from one**: the focus view of a pair quantity can write its numbers on chosen atoms or fragments only (**Numbers on:**), the colors staying on all, for example on one of two rings alike by symmetry.
- **Legends and the occupation diagram, tidier**: a legend's title never breaks a fragment's name ("2 C5H5") across two lines, and in the occupation diagram a count (×3) next to a frontier line sits beside its dot instead of across the line.
- **Measuring**: the Molecule window's button says what it adds (**Add distance**, **Add angle**, **Add dihedral**), one selected atom says how many more to click, and a measurement already made (the same atoms in either order) is not added again: the button reads **Already measured** and its row is highlighted in the Measure window.
- **Values beside their atoms**: values on atoms and fragments (charges, oxidation states, IQA energies seen from one atom, ...) are now placed next to their atom or fragment, clear of atoms, bonds, halos, envelopes and other values, so nothing in a picture is covered, each joined to its atom (or its fragment's envelope) by a thin line. A value can be dragged anywhere, its line following; **Put the values back** undoes that. **beside them**, next to **with names**, can be unticked to print them on the atoms as before.
- **The total density** starts at isovalue 0.05 (was 0.1), which shows more of each atom's share; sessions keep the isovalue they were saved with.
- **Results of APOST-3D 5.0.2** (format 1.2) are read. For GEOS, Key numbers show the occupation distance of the electron assignment as **d_occ** and, when the run tried a runner-up assignment, **Delta d_occ** (5 decimals), in place of the RMSD. Results of APOST-3D 5.0 and 5.0.1 show the same d_occ (from their RMSD or rsd; Delta only from 5.0.1 on). The examples are the 5.0.2 runs.
- **New input for ORCA files**: with Energy partitioning ticked, the form says that ORCA must be run with NoRI (no density fitting), as APOST-3D 5.0 requires for ENPART; the guide says the same for every program.
- **The Build window's library**: the categories (Groups, Rings, Ligands, Molecules, Mine) start closed, and one opens as a panel beside the Build window, with every entry drawn: a skeletal drawing with where it binds in blue (L donors with an arrow to M, X donors with a line, η rings filled), how it binds in the tile's corner (κ²N,N′, η⁵), recent picks first, ligands and groups in sections (carbenes, bidentate, pincers, facial, macrocycles, π ligands; alkyl, aryl, carbonyl, ...). Pointing at a tile shows its card: the drawing large, the full name, κ or η, L/X type and charge. The panel closes on a pick, Esc or a click outside.
- **Frames are a feature of their own**: a Frames window in the toolbar holds how the frames are lined up, how they play (speed, smoothness, loop, pauses) and the views kept along the way, and opens with a multi-frame file; the bar at the bottom is now only the player (and the energy profile). Reaction paths and trajectories can be switched off in About > Features... (on by default): a multi-frame file then opens at its first geometry, and the Molecule window offers to play them.

### Fixed
- In a narrow APOST-3D window, the row of label options under the values continues on a second line instead of being cut at the window's edge.
- An angle or dihedral that rounds to zero shows as 0.00°, not −0.00°.
- **Save as .xyz...** in the Coordinates window is offered for every structure (it was only for .fchk files: .molden, cube and results files, built copies and frames of a path had none), with a save dialog instead of writing next to the file, which could overwrite an existing .xyz.
- Library: tacn, cyclam and cyclen had no N-H hydrogens (they bound as amides), dmgH was the neutral dmgH2, and "triphos" was named as the tripodal ligand but is the linear PhP(CH2CH2PPh2)2 (now named so). Found by the new drawings.
- Joining two atoms now gives up the hydrogens facing each other (it gave up those pointing at you, so the new bond pointed at the viewer and was hard to click), and the new bond is selected afterwards, so 1, 2 or 3 sets its order at once, hydrogens included. The same after Bond (B).
- Clean with Ideal metals pulled the trans bonds of a square planar metal to the tetrahedral angle; four-coordinate metals with two bonds near trans are now kept square planar.
- **Symmetry in the Build window**: the list of groups is now short and only holds real choices (a slightly irregular benzene offered 36 groups, now D6h; an exact molecule offered all its subgroups, and other orientations of its own group that would move atoms by 0.15 Å). The section folds, with the point group and the nearby higher group in its title. Symmetrize... lists the groups closest first, with the largest and the RMS move of the atoms (Show all groups for every group found); clicking one shows the structure with it in the view (atoms that move outlined where they are now) before Apply makes it an edit, and Cancel or Esc leave it as it was. Groups with many mirror planes draw their axes only. Library entries are exactly symmetric, and groups and ligands are turned to the exact staggered position, so built molecules have their real point group (two Cp on Fe give D5d, not D5).
- **Symmetrize for rough drawings**: when nothing is found within 0.3 Å (a molecule drawn by hand), Symmetrize... searches further, up to 1.5 Å, keeping only groups that send bonds onto bonds, and says how far it went. When atoms move more than 0.1 Å, Apply cleans the structure afterwards with the group kept, in one edit. The Symmetry section also shows how close each metal is to its ideal shape ("Fe1: octahedral, 12° off").
- Clean kept C≡O, isocyanides, nitro groups and azides as they are (it had made their multiple bonds single, so cleaning a metal carbonyl stretched C-O to 1.42 Å).
- Dihedral angles in Measure had the opposite sign to the IUPAC convention (and to Gaussian, ORCA and Chemcraft). Their size was right. Now positive when, looking from the second atom to the third, the first bond turns clockwise to cover the last one.

## 1.0.1 (2026-11-26)

The version of the first submission of the paper.

### New
- **Reaction paths**: a multi-frame `.xyz` (IRC, NEB, an optimization) opens as one structure whose frames play in the window. Frames are lined up onto each other (or on chosen atoms, or kept as in the file), bonds grow and fade as they form and break, geometries in between are smooth, and the energy profile from the comment lines can be clicked to jump along the path. Views can be kept at chosen frames, so the molecule turns as the path plays. The GIF export records what plays. Example in `examples/reaction-path/`, guide chapter "Reaction paths and other frames".
- **Several surfaces in one panel**: a panel of a figure can hold any set of surfaces of one structure, drawn together in their own colors (a metal d EFO with a ligand EFO, as in bonding papers), with their captions joined by " + ".

### Changed
- The EOS legend reads "R(%) = 79.4", as APOST-3D's report and the paper write it.
- "Energy decomposition" is now "Energy partitioning" (IQA is not an energy decomposition analysis).
- **Linux**: the download now runs on any 64-bit Linux with glibc 2.17 or later (RHEL, CentOS, Rocky and AlmaLinux 7 and later, Ubuntu 14.04 and later). Version 1.0.0 needed glibc 2.35 (Ubuntu 22.04 or newer) and stopped with "GLIBC_2.xx not found" on older systems.

### Fixed
- Without a graphics driver it can use (Vulkan on Linux), the program now stops with a message saying what is missing and how to install it, instead of crashing. It no longer falls back to OpenGL, which can't draw its pictures yet.
- Ambient occlusion is recomputed when the geometry changes (it kept the old shading until the view moved).

## 1.0.0 (2026-11-23)

### New
- **Panel figures**: several orbitals (or structures) in one PNG, each panel with a caption written from the APOST-3D tables, optional letters, one legend, sized for a half or a full page at a chosen DPI, with a live preview.
- **Aligning related molecules** on matched atoms, so molecules from separate calculations are shown in the same orientation and scale (RMSD shown). Only the view moves, never the data.
- **Frontier EFOs**: a Frontier button picks the last occupied and first unoccupied EFOs, the ones that set the reliability index R.
- **Exact EFOs**: drawn from APOST-3D's unweighted orbital file, times their fragment's weight, as APOST-3D's cube files show them. The density APOST-3D analysed is the one drawn.
- **Molecule styles**: ball and stick, sticks, thin sticks or space-filling.
- **Orbital colors**: a choice of three pairs, checked against the atom colors and for color-vision deficiencies.
- **Orthographic projection**, now the default (figures without perspective, as in papers). Perspective is still available.
- **Open > Recent**: the last ten files and sessions.
- **`apost3dview --render`**: a session's figure rendered without a window.
- **User guide**, online and in every download, with eight complete example calculations, three of them the paper's.
- **ORCA files** converted by `orca2fchk.py` are recognized, and the input generator names their functionals by libxc id.

### Changed
- Energies are blue when attractive and red when repulsive; Reverse colors flips any signed quantity.
- Energies shown with four decimals in au and one in kcal/mol.
- Oxidation states and other whole numbers without decimals (+2, not +2.00). Oxidation-state legends give the reliability index R.
- Labels in exported images keep the screen's proportions. A legend size for figures printed small.
- Orbital lobes in deep azure and crimson, apart from the N and O atom colors.
- Nothing is ticked when a file opens.
- Reads APOST-3D 5.0's results files (format 1.0).

### Fixed
- Scrolling over a window no longer zooms the molecule.
- Sessions record each file's size and checksum, report a file that changed, and open without their absolute paths when shared with their files.
- A surface cut flat by the edge of its grid says so.
- `.fchk` numbers written without the exponent's E (`1.27052287-118`) are read.

## 0.9.0 (2026-10-21)

First public release: APOST-3D results on the molecule (fragments, charges, bond orders, local spin, effective oxidation states, EFOs and OSLOs, IQA energies), orbitals and densities from `.fchk` and `.molden` files (Gaussian, Q-Chem, PySCF, ORCA), `.cube` files, the APOST-3D input generator with automatic fragments, sessions, PNG and GIF export. Downloads for Windows, macOS and Linux.

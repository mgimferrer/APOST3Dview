# Effective fragment orbitals and OSLOs

APOST-3D's oxidation state analyses work with orbitals of their own: the effective fragment orbitals (EFOs) of EOS and GEOS, and the oxidation states localized orbitals (OSLOs) of OSLO. APOST-3D writes them to an orbital file of their own next to the results (for example `<job>-OSLOs.fchk`), and APOST-3Dview draws them like any other orbital, each named after its fragment.

This page uses two examples: `C2H6-OSLO-2CH3` (ethane, two CH3 fragments, OSLO) and `CH3F-GEOS` (fluoromethane, F and CH3, GEOS).

## The orbitals in the Surfaces window

Open `C2H6-OSLO-2CH3.apost.json`, then the **Surfaces** window. The **Orbitals:** menu at the top switches from *SCF orbitals* to the orbitals of the analyses in the run: *EOS EFOs*, *GEOS EFOs*, *OSLOs*, and *OSLOs (before orthogonalization)* when APOST-3D wrote them (these are the orbitals the FOLI values were computed for).

<img class="window" src="../images/oslo-surfaces.png" alt="The OSLOs of ethane in the Surfaces window">

Only the orbitals the analysis describes are listed, each with its fragment (or the two fragments it is shared between, with their shares) and its numbers:

- EFOs: the occupation, the electrons assigned to it, and its fit (how closely the orbital stored in the file reproduces the EFO). Negative EFOs of GEOS are in italics.
- OSLOs: the FOLI value.

The lists are per spin channel when there are two: α and β for EOS, paired and unpaired for GEOS. Tick orbitals (**Select all** and **Clear** help), choose the grid as for any orbital, and generate them. They are named like "OSLO 9 · 1 CH3 + 2 CH3" or "EFO 3 α · 2 CN" in the list of surfaces.

### Exact EFOs and the fitted ones

> To judge the shape of an EFO, use its cube file or APOST-3Dview. The orbitals in APOST-3D's EFO files (`<job>-EOS-EFOs.fchk`, `<job>-GEOS-EFOs.fchk`) are projections of the EFOs onto the basis set of the calculation. They are close to the EFO on its own fragment, but they have small tails on the other fragments, and for weakly occupied EFOs they can be only a rough approximation. APOST-3D writes them, and APOST-3Dview can show them, because any program can read such a file; but an EFO's exact shape is in its cube file (`CUBE` in the APOST-3D input), and APOST-3Dview draws it exactly from APOST-3D's unweighted file (results format 0.17 and later), which is what it does by default.

APOST-3D writes the EFOs of EOS and GEOS to two orbital files. The first holds fits, in the basis set of the calculation, of each EFO times its fragment's atomic weight. A fit leaves small tails on the other fragments, which show up at low isovalues (0.02, say) as small extra lobes on atoms the EFO doesn't belong to. With TFVC, Becke or Becke-rho atoms APOST-3D also writes, since its results format 0.17, the *unweighted* EFOs: plain combinations of the basis functions which, times their fragment's weight, give each EFO exactly. That is what its cube files hold, and it is what APOST-3Dview draws whenever that file is there: the weights are rebuilt from the results file, and the surfaces are those of the cube files, without writing cubes.

To see the orbitals of the first file exactly as stored, tails included, open **Advanced** under the list of EFOs and tick **Draw as stored in the .fchk**: a way to see what other programs show from that file, not the EFO's shape. The EFOs already drawn are redrawn either way, and sessions keep the choice.

Results written before format 0.17, and runs with Hirshfeld atoms, have only the fitted file. Their EFOs are drawn as stored, approximations as described above, and the Surfaces window says so. An EFO with a fit below 60% is then marked *approximate*: the orbital in the file only roughly reproduces the EFO and can show lobes the exact one doesn't have. Hover over the mark for the reason. Running APOST-3D again (0.17 or later) gives the exact EFOs. With Mulliken, Löwdin and other Hilbert-space atoms the EFOs in the file are exact already, and OSLOs are exact localized orbitals.

## Drawing an orbital from its table

The **Tables** section of the **APOST-3D** window lists the tables of the analyses, one at a time from its menu: here, the OSLOs with their fragments and FOLI.

<img class="window" src="../images/oslo-table.png" alt="The OSLO table of ethane, with a Draw button on each row">

**Draw** on a row generates that orbital and shows it, in one click. **Copy** puts the table on the clipboard, for a spreadsheet. A table whose orbitals have no orbital file says so ("No orbital file for these orbitals."), as does one whose orbital file isn't next to the results.

## Colored by fragment

Orbitals are drawn in the usual positive and negative colors. With **Color by fragment** ticked (in the surface's settings, in the **Surfaces** window), an orbital is drawn in its fragment's color instead, the same color as in the **Fragments** list; an orbital shared by two fragments fades from one color to the other across the bond, and its negative lobe is a paler shade. This shows at a glance which fragment an orbital belongs to:

![OSLO 9 of ethane, the C-C bond shared by the two CH3, colored by fragment](../images/tour-oslo.png)

## Frontier EFOs and the reliability index

EOS assigns the electrons to the EFOs of all fragments in order of decreasing occupation. The frontier EFOs are the last occupied (LO) EFO and the first unoccupied (FU) EFO. The closer their occupations, the less clear-cut the assignment: the reliability index R(%) = 100 · min(1, max(0, λ<sub>LO</sub> − λ<sub>FU</sub> + 0.5)) is 100 when they differ by more than half an electron, and 50 when they are equal.

In the **Surfaces** window, **Frontier** ticks the frontier EFOs of the set, in every channel: all of them when several are degenerate (two equivalent ligands, say). In the list they are marked **LO** and **FU**. Here, the frontier EFOs of CH3F's GEOS, colored by fragment: the last occupied one on F, the first unoccupied one on CH3.

![The LO EFO (on F) and the FU EFO (on CH3) of fluoromethane's GEOS](../images/efo-frontier.png)

**Key numbers** gives R (for each spin channel, and overall), and **Tables** has a table of the frontier EFOs of each fragment: the occupations of its last occupied and first unoccupied EFO. (R is computed from these per-fragment values: the FU EFO is the most occupied first unoccupied EFO of a fragment other than the LO EFO's, since moving an electron within a fragment doesn't change its oxidation state.)

Results files written before APOST-3D's results format 0.15 don't say which EFOs are the frontier ones; for them, **Frontier** isn't offered.

## The occupation diagram

**EOS occupation diagram** (or **GEOS occupation diagram**) in the APOST-3D window draws how the electrons were assigned. Each fragment is a row, with its oxidation state; each EFO is a dot on that row, placed by its occupation along the horizontal axis, from 0 to 1 electron (2 for GEOS paired EFOs; negative GEOS EFOs fall below 0). A filled dot is an EFO whose electron is assigned to the fragment, an open one an EFO whose electron is not; EFOs at nearly the same occupation are one dot, with their number above it (×9). The band between the dashed line and the solid one is the gap between the first unoccupied (FU) and the last occupied (LO) EFO, and R(%) is written above it. A diagram is drawn for each spin channel of an open shell (or once, when both spins are the same), and for the paired and unpaired EFOs of GEOS. Occupations are gross; with atoms that don't overlap (Löwdin, NAO, IAO, QTAIM) the results file gives the net ones, which are then the same.

The diagram is about occupations only, not energies: there is no energy anywhere in it, the dots are not levels, and the axis runs left to right so that it can't be read as an orbital energy diagram. EFOs are ordered by occupation because that is how EOS assigns the electrons. Hovering a dot names the EFO and its occupation (or the range of a group); clicking a single dot draws that EFO on the molecule. **Save as PNG...** writes it at 600 DPI, **Save as SVG...** as a vector drawing to edit in a drawing program. Ferrocene's (the FeCp2-EOS-OSLO example): the Fe d EFOs at 0.890 and 0.817 and the Cp EFOs at 0.795 are assigned, the third Fe d pair at 0.310 is not.

![The EOS occupation diagram of ferrocene](../images/eos-occupation-diagram.png)

## Checks on the orbital files

An orbital file is read the first time its orbitals are needed, and checked against the open `.fchk` (the same atoms at the same positions, the same number of basis functions) and against the results (the same APOST-3D run). A file from another calculation or another run is refused, with the reason in the **Surfaces** window: run APOST-3D again to write it anew.

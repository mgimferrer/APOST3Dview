"""2D layouts for the drawings of the Build window's library.

Reads crates/build/assets/library.toml and writes
crates/build/assets/library-layouts.toml: for each entry, a 2D position of
every atom other than hydrogen (by the entry's own atom number), and where
the metal (ligands) or the open bond (groups, rings) is drawn. The app draws
the tiles from these and the entry itself (bonds, orders, hydrogens,
charges, donors: worked out in crates/build/src/depiction.rs).

The layouts come from RDKit's CoordGen, from each entry's own atoms and
bonds:
- a ligand with one donor, or a chelate: the metal is an atom of the layout
  bonded to the donors, so they face it; a chelate is also laid out without
  it, with the metal put beyond its donors, and the less crowded of the two
  is kept;
- an eta ligand: laid out alone, the metal beyond its ring or double bonds;
- a group or ring: a dummy atom on the attaching atom gives the open bond.
Each drawing is then turned so the metal is below the ligand, and a group's
open bond points left. Bond lengths are scaled to 1.

Run it after make_library (the test library::tests::every_entry_is_drawn
checks the two files agree):

    python3 -m venv /tmp/rdkit && /tmp/rdkit/bin/pip install rdkit==2025.9.2
    /tmp/rdkit/bin/python crates/build/library/draw_layouts.py
"""
import json
import math
import os
import re

from rdkit import Chem
from rdkit.Chem import rdDepictor

rdDepictor.SetPreferCoordGen(True)

HERE = os.path.dirname(os.path.abspath(__file__))
ASSETS = os.path.join(HERE, "..", "assets")


def parse(text):
    entries = []
    for block in re.split(r'\n(?=key = ")', text)[1:]:
        key = re.search(r'key = "([^"]*)"', block)[1]
        tab = re.search(r'tab = "([^"]*)"', block)[1]
        atoms = [line.split()[0] for line in re.search(r'atoms = """\n(.*?)"""', block, re.S)[1].split("\n") if line.strip()]
        bonds = []
        found = re.search(r'bonds = """\n(.*?)"""', block, re.S)
        for line in (found[1].split("\n") if found else []):
            if line.strip():
                i, j, order = line.split()
                bonds.append((int(i) - 1, int(j) - 1, order))
        attach = re.search(r"attach = (\d+)", block)
        donors = re.search(r"donors = (\[.*\])", block)
        entries.append({
            "key": key,
            "tab": tab,
            "atoms": atoms,
            "bonds": bonds,
            "attach": int(attach[1]) - 1 if attach else None,
            "donors": [[a - 1 for a in group] for group in json.loads(donors[1])] if donors else None,
        })
    return entries


BOND = {"1": Chem.BondType.SINGLE, "2": Chem.BondType.DOUBLE, "3": Chem.BondType.TRIPLE, "aromatic": Chem.BondType.AROMATIC, "?": Chem.BondType.SINGLE}


def coordinates(mol):
    mol.UpdatePropertyCache(strict=False)
    Chem.FastFindRings(mol)
    rdDepictor.Compute2DCoords(mol)
    conf = mol.GetConformer()
    return [[conf.GetAtomPosition(k).x, conf.GetAtomPosition(k).y] for k in range(mol.GetNumAtoms())]


def crowding(pos, bonded):
    best = 1e9
    for i in range(len(pos)):
        for j in range(i + 1, len(pos)):
            if frozenset((i, j)) not in bonded:
                best = min(best, math.dist(pos[i], pos[j]))
    return best


def layout(e):
    """(positions of the heavy atoms in entry order, metal or None, open-bond end or None)."""
    el = e["atoms"]
    heavy = [i for i, s in enumerate(el) if s != "H"]
    index = {a: k for k, a in enumerate(heavy)}
    bonds = [(index[i], index[j], o) for i, j, o in e["bonds"] if el[i] != "H" and el[j] != "H"]
    if e["donors"] is not None:
        groups = [[index[a] for a in g] for g in e["donors"]]
    elif e["tab"] == "ligands" and e["attach"] is not None:
        groups = [[index[e["attach"]]]]
    else:
        groups = None
    attach = index[e["attach"]] if (groups is None and e["attach"] is not None and e["tab"] != "molecules") else None
    eta = groups is not None and any(len(g) > 1 for g in groups)

    m = Chem.RWMol()
    for a in heavy:
        atom = Chem.Atom(el[a])
        atom.SetNoImplicit(True)
        m.AddAtom(atom)
    for i, j, o in bonds:
        m.AddBond(i, j, BOND[o])
        if o == "aromatic":
            m.GetAtomWithIdx(i).SetIsAromatic(True)
            m.GetAtomWithIdx(j).SetIsAromatic(True)
    dummy = None
    if (groups is not None and not eta) or attach is not None:
        dummy = m.AddAtom(Chem.Atom(0))
        for a in ([g[0] for g in groups] if groups is not None else [attach]):
            m.AddBond(a, dummy, Chem.BondType.SINGLE)
    mol = m.GetMol()
    pos = coordinates(mol)
    n = len(heavy)

    if groups is not None and not eta:
        donors = [g[0] for g in groups]
        if len(donors) == 1:
            # The metal straight out of the donor, in the widest gap
            # between its bonds.
            a = donors[0]
            nb = [j for i, j, _ in bonds if i == a] + [i for i, j, _ in bonds if j == a]
            if not nb:
                angle = 0.0
            elif len(nb) == 1:
                angle = math.atan2(pos[a][1] - pos[nb[0]][1], pos[a][0] - pos[nb[0]][0])
            else:
                angles = sorted(math.atan2(pos[b][1] - pos[a][1], pos[b][0] - pos[a][0]) for b in nb)
                gaps = [((angles[(t + 1) % len(angles)] - angles[t]) % (2 * math.pi) or 2 * math.pi, angles[t]) for t in range(len(angles))]
                gap, start = max(gaps)
                angle = start + gap / 2
            pos[dummy] = [pos[a][0] + math.cos(angle) * 1.45, pos[a][1] + math.sin(angle) * 1.45]
        else:
            bonded = {frozenset((i, j)) for i, j, _ in bonds} | {frozenset((d, dummy)) for d in donors}
            alone = Chem.RWMol(mol)
            alone.RemoveAtom(dummy)
            other = coordinates(alone.GetMol())
            centre = [sum(other[d][0] for d in donors) / len(donors), sum(other[d][1] for d in donors) / len(donors)]
            middle = [sum(q[0] for q in other) / n, sum(q[1] for q in other) / n]
            v = [centre[0] - middle[0], centre[1] - middle[1]]
            length = math.hypot(*v) or 1.0
            far = max(math.dist(other[d], centre) for d in donors)
            reach = max(1.0, math.sqrt(1.6 ** 2 - far ** 2)) if far < 1.6 else 0.9
            other.append([centre[0] + v[0] / length * reach, centre[1] + v[1] / length * reach])
            worst = max(math.dist(other[d], other[-1]) for d in donors)
            # With the metal in its rings CoordGen may stretch a bond (a
            # metal closing three rings): then the other layout.
            lengths = sorted(math.dist(pos[i], pos[j]) for i, j, _ in bonds)
            stretched = lengths[-1] > 1.33 * lengths[len(lengths) // 2]
            if stretched or (worst < 2.6 and crowding(other, bonded) > crowding(pos, bonded) * 1.15):
                pos = other
            else:
                # The metal a little further out of the chelate ring, so the
                # arrows show.
                centre = [sum(pos[d][0] for d in donors) / len(donors), sum(pos[d][1] for d in donors) / len(donors)]
                v = [pos[dummy][0] - centre[0], pos[dummy][1] - centre[1]]
                length = math.hypot(*v)
                if length > 0.2:
                    pos[dummy] = [pos[dummy][0] + v[0] / length * 0.5, pos[dummy][1] + v[1] / length * 0.5]
    metal = None
    if groups is not None:
        if eta:
            middle = [sum(pos[k][0] for k in range(n)) / n, sum(pos[k][1] for k in range(n)) / n]
            centres = [[sum(pos[a][0] for a in g) / len(g), sum(pos[a][1] for a in g) / len(g)] for g in groups]
            centre = [sum(c[0] for c in centres) / len(centres), sum(c[1] for c in centres) / len(centres)]
            v = [centre[0] - middle[0], centre[1] - middle[1]]
            length = math.hypot(*v)
            v = [0.0, -1.0] if length < 0.3 else [v[0] / length, v[1] / length]
            metal = [centre[0] + v[0] * 1.7, centre[1] + v[1] * 1.7]
        else:
            metal = pos[dummy]
    end = pos[dummy] if attach is not None else None

    # Scale to bond length 1, turn: the metal below, an open bond to the left.
    lengths = [math.dist(pos[i], pos[j]) for i, j, _ in bonds]
    scale = 1.0 / (sum(lengths) / len(lengths)) if lengths else 1.0
    points = [pos[k] for k in range(n)]
    pivot = [sum(p[0] for p in points) / n, sum(p[1] for p in points) / n]
    turn = 0.0
    if metal is not None:
        donors_centre = [sum(pos[a][0] for g in groups for a in g) / sum(len(g) for g in groups), sum(pos[a][1] for g in groups for a in g) / sum(len(g) for g in groups)]
        v = [metal[0] - donors_centre[0], metal[1] - donors_centre[1]]
        if math.hypot(*v) > 0.3:
            turn = -math.pi / 2 - math.atan2(v[1], v[0])
            pivot = donors_centre
    elif end is not None:
        v = [end[0] - pos[attach][0], end[1] - pos[attach][1]]
        turn = math.pi - math.atan2(v[1], v[0])
        pivot = pos[attach]
    c, s = math.cos(turn), math.sin(turn)

    def place(p):
        x, y = p[0] - pivot[0], p[1] - pivot[1]
        # y up in RDKit; stored with y down (screen), as the app draws.
        return [round((x * c - y * s) * scale, 3), round(-(x * s + y * c) * scale, 3)]

    return [place(p) for p in points], heavy, (place(metal) if metal is not None else None), (place(end) if end is not None else None)


def main():
    text = open(os.path.join(ASSETS, "library.toml")).read()
    count = 0
    out = ["# 2D layouts of the library's drawings, written by crates/build/library/draw_layouts.py", "# (RDKit CoordGen). atoms: the entry's own atom numbers (not hydrogens);", "# at: their positions, bond length 1, y pointing down.", ""]
    for e in parse(text):
        points, heavy, metal, end = layout(e)
        count += 1
        out.append(f'[layout."{e["key"]}"]')
        out.append("atoms = [" + ", ".join(str(a + 1) for a in heavy) + "]")
        out.append("at = [" + ", ".join(f"[{x:.3f}, {y:.3f}]" for x, y in points) + "]")
        if metal is not None:
            out.append(f"metal = [{metal[0]:.3f}, {metal[1]:.3f}]")
        if end is not None:
            out.append(f"open_bond = [{end[0]:.3f}, {end[1]:.3f}]")
        out.append("")
    open(os.path.join(ASSETS, "library-layouts.toml"), "w").write("\n".join(out))
    print(f"{count} layouts written")


main()

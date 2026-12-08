"""Write a synthetic JEOL session (demo_session/) and its finished project (demo_project.json).

Everything here is invented: melt, olivine and clinopyroxene compositions with noise, a drawn
BSE image and stage positions that fall on the right grains. Truth: yields 0.55 melt, 0.25
olivine, 0.20 clinopyroxene, and 20 % of the initial Fe missing from the products.

Usage: python make_demo_session.py

Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
"""
import json, os
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

here = os.path.dirname(os.path.abspath(__file__))
out = os.path.join(here, "demo_session")
qnt = os.path.join(out, "DEMO_0001_QNT")
os.makedirs(qnt, exist_ok=True)
rng = np.random.default_rng(20261202)

OX = ["Na2O", "MgO", "Al2O3", "SiO2", "K2O", "CaO", "TiO2", "Cr2O3", "MnO", "FeO", "NiO", "P2O5"]
TRUE = {
    "melt": dict(SiO2=49.5, TiO2=1.6, Al2O3=15.5, Cr2O3=0.03, FeO=8.0, MnO=0.15, MgO=7.5, CaO=11.5, Na2O=2.9, K2O=0.5, P2O5=0.2),
    "olivine": dict(SiO2=40.0, FeO=14.0, MnO=0.2, MgO=45.3, CaO=0.25, NiO=0.25),
    "cpx": dict(SiO2=51.5, TiO2=0.6, Al2O3=3.5, Cr2O3=0.5, FeO=5.5, MnO=0.15, MgO=16.5, CaO=20.5, Na2O=0.35),
}
YIELD = {"melt": 0.55, "olivine": 0.25, "cpx": 0.20}
FE_LOST = 0.20

# --- the picture: 1280 x 960, glass matrix, darker olivine, brighter clinopyroxene ---------------
W, H, MAG = 1280, 960, 200.0
PIX = 120000.0 / (MAG * W)  # micrometres per pixel
CENTRE = (10.0, 20.0, 11.0)  # stage mm
GREY = {"melt": 118, "olivine": 84, "cpx": 162}
img = Image.new("L", (W, H), GREY["melt"])
phase_map = Image.new("L", (W, H), 0)  # 0 melt, 1 olivine, 2 cpx
draw, pm = ImageDraw.Draw(img), ImageDraw.Draw(phase_map)


def grain(cx, cy, r, sides, turn, squash):
    a = np.linspace(0, 2 * np.pi, sides, endpoint=False) + turn
    return [(cx + r * np.cos(t), cy + r * squash * np.sin(t)) for t in a]


olivines = [(210, 190, 95), (560, 330, 120), (980, 210, 105), (330, 640, 110), (820, 700, 125), (1120, 560, 80)]
cpxs = [(760, 120, 70), (140, 430, 60), (600, 620, 75), (1060, 820, 85), (420, 880, 55), (1180, 330, 60)]
for k, (x, y, r) in enumerate(olivines):
    poly = grain(x, y, r, 6, 0.4 * k, 0.8)
    draw.polygon(poly, fill=GREY["olivine"]); pm.polygon(poly, fill=1)
for k, (x, y, r) in enumerate(cpxs):
    poly = grain(x, y, r, 4, 0.5 + 0.7 * k, 0.55)
    draw.polygon(poly, fill=GREY["cpx"]); pm.polygon(poly, fill=2)
img = img.filter(ImageFilter.GaussianBlur(1.2))
arr = np.asarray(img, dtype=float) + rng.normal(0, 5, (H, W))
Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8)).save(os.path.join(out, "image001.png"))
pmap = np.asarray(phase_map)

# --- the points: (pixel x, pixel y, phase, comment) ----------------------------------------------
points = []
for (x, y, r) in olivines:
    points.append((x - r // 4, y, "olivine", "ol"))
for (x, y, r) in olivines[:2]:
    points.append((x + r // 3, y + r // 5, "olivine", "ol"))
for (x, y, r) in cpxs:
    points.append((x, y, "cpx", "cpx"))
while sum(p[2] == "melt" for p in points) < 10:
    x, y = int(rng.integers(60, W - 60)), int(rng.integers(60, H - 60))
    if pmap[y - 25:y + 25, x - 25:x + 25].max() == 0:
        points.append((x, y, "melt", "glass"))
for x, y, name, _ in points:
    assert pmap[y, x] == {"melt": 0, "olivine": 1, "cpx": 2}[name]

rows = []
for no, (x, y, name, comment) in enumerate(points, 1):
    c = {k: max(0.0, v * (1 + rng.normal(0, 0.008)) + rng.normal(0, 0.01)) for k, v in TRUE[name].items()}
    rows.append([no, x, y, comment, c])
# Two analyses a user should catch: a low-total olivine and a beam that straddled olivine and glass.
rows[7][4] = {k: v * 0.962 for k, v in rows[7][4].items()}
rows[7][3] = "ol crack"
x, y, r = olivines[4]
edge = {k: 0.5 * TRUE["olivine"].get(k, 0) + 0.5 * TRUE["melt"].get(k, 0) for k in OX}
rows.append([len(rows) + 1, x + int(0.82 * r), y, "ol rim?", edge])

elem, wt, stg, summ, pos = [], [], [], [], []
for no, x, y, comment, c in rows:
    vals = [c.get(k, 0.0) for k in OX]
    total = sum(vals)
    # Image x runs against stage X, image y with stage Y (JEOL JXA-8530F convention used by the viewer).
    sx = CENTRE[0] + (0.5 - x / W) * PIX * W / 1000
    sy = CENTRE[1] + (y / H - 0.5) * PIX * H / 1000
    elem.append(f"{no:5d} {len(OX):2d} " + " ".join(OX) + " ")
    wt.append(f"{no:5d} {len(OX):2d} " + " ".join(f"{v:.5f}" for v in vals) + f" {total:.5f} ")
    stg.append(f'{no:5d} "DEMO" "DEMO_0001_QNT" {no:5d} {sx:9.4f} {sy:9.4f} {CENTRE[2]:9.4f}     0     0 "   " ')
    summ.append(f'{no:4d} "{comment}" {total:8.3f} {sx:.4f} {sy:.4f} {CENTRE[2]:.4f} 2026/01/15 10:{no:02d}:00  ')
    pos.append(f"<AnalysisPositionData><DataString>NEW;E:\\;QNTICON;DEMO\\DEMO_0001_QNT;{no};0</DataString>"
               "<ImageOffset>0 0</ImageOffset></AnalysisPositionData>")
for name, lines in [("elem.qnt", elem), ("wt.qnt", wt), ("stg.qnt", stg), ("summary.qnt", summ)]:
    open(os.path.join(qnt, name), "w", newline="\r\n").write("\n".join(lines) + "\n")
open(os.path.join(out, "image001.txt"), "w", newline="\r\n").write(
    f"$CM_MAG {MAG:.0f}\n$CM_SIGNAL COMPO\n$CM_STAGE_POS {CENTRE[0]} {CENTRE[1]} {CENTRE[2]} 0 0 0\n"
    f"$CM_FULL_SIZE {W} {H}\n$CM_DATE 2026/01/15\n$CM_TIME 09:50:00\n$$SM_SCAN_ROTATION 0.00\n")
open(os.path.join(out, "image001_PosInfo.xml"), "w").write("<AnalysisPositions>\n" + "\n".join(pos) + "\n</AnalysisPositions>\n")

# --- the finished project: true phase compositions and the starting composition ------------------
NAMES = ["SiO2", "TiO2", "Al2O3", "Cr2O3", "FeOT", "MnO", "MgO", "CaO", "Na2O", "K2O", "P2O5", "Other", "H2O", "CO2"]


def comp(d):
    c = [0.0] * 14
    for k, v in d.items():
        c[NAMES.index({"FeO": "FeOT", "NiO": "Other"}.get(k, k))] += v
    return c


comps = {k: comp(v) for k, v in TRUE.items()}
bulk = [round(sum(YIELD[k] * comps[k][i] for k in comps), 4) for i in range(14)]
bulk[4] = round(bulk[4] / (1 - FE_LOST), 4)


def phase(name, choice, c):
    # Entered standard deviations (the scatter given to the analyses above) feed the Monte Carlo calculation.
    return {"phase": {"name": name, "comp": c, "active": True, "restore": True, "k_override": None},
            "choice": choice, "domain": "", "spots": [], "spot_ids": [], "sd": [round(0.008 * v + 0.01 * (v > 0), 4) for v in c]}


full = [i not in (4, 12, 13) for i in range(14)]
project = {
    "software": "mb-core 0.1.0",
    "meta": {"run_id": "Demo session", "pressure": "1.0 GPa", "temperature": "1250 C", "duration": "24 h", "capsule": "Pt",
             "liner": "", "sample_metal_contact": "direct", "notes": "Synthetic. Truth: yields melt 0.55, olivine 0.25, cpx 0.20; Fe deficit 20 %"},
    "charge": {"geometry": "Single",
               "materials": [{"name": "Starting basalt", "comp": bulk}, {"name": "B", "comp": [0.0] * 14}, {"name": "C", "comp": [0.0] * 14}],
               "masses": [1.0, 1.0, 1.0], "loads_known": True},
    "phases": [phase("Melt", "Silicate glass/melt", comps["melt"]), phase("Olivine", "Olivine", comps["olivine"]),
               phase("Clinopyroxene", "Clinopyroxene", comps["cpx"])],
    "melt": 0,
    "spec": {"selected_dry": True, "full": full, "subset": [n in ("SiO2", "Al2O3", "MgO", "CaO", "Na2O") for n in NAMES], "scale": [1.0] * 14},
    "source": "Wet", "joint_tol": 0.05, "seed": 20261202, "draws": 2000,
}
json.dump({"project": project, "spots": []}, open(os.path.join(here, "demo_project.json"), "w"), indent=1)
print(len(rows), "points; starting composition:", dict(zip(NAMES, bulk)))

"""Write a synthetic sandwich (A | B | A) project with unknown loads and a known answer.

Truth: 30 % A + 70 % B by mass; products 0.6 P1 + 0.4 P2 before Fe loss; 25 % of the Fe removed
from the products, so the expected Fe deficit is 25 % and the expected retained modes follow from
the Fe-depleted phases. Synthetic data: safe for the public repository.

Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
"""
import json, os

NAMES = ["SiO2", "TiO2", "Al2O3", "Cr2O3", "FeOT", "MnO", "MgO", "CaO", "Na2O", "K2O", "P2O5", "Other", "H2O", "CO2"]


def comp(**kw):
    return [float(kw.get(n, 0.0)) for n in NAMES]


def mix(*parts):
    return [sum(w * c[i] for w, c in parts) for i in range(14)]


p1 = comp(SiO2=40, MgO=50, FeOT=10)                    # olivine-like
p2 = comp(SiO2=52, Al2O3=4, MgO=18, CaO=20, FeOT=6)    # melt-like
target = mix((0.6, p1), (0.4, p2))
d = comp(SiO2=3, Al2O3=2, MgO=-4, CaO=-1)
a = mix((1, target), (1, d))
b = mix((1, target), (-0.3 / 0.7, d))


def lose_fe(c, frac):
    """Remove a fraction of the phase's FeOT; the analysis is of what remains."""
    out = list(c)
    out[4] = c[4] * (1 - frac)
    t = sum(out) / 100.0
    return [v / t for v in out], t  # composition of the depleted phase, mass retained per unit


p1m, t1 = lose_fe(p1, 0.25)
p2m, t2 = lose_fe(p2, 0.25)


def phase(name, choice, c):
    return {"phase": {"name": name, "comp": c, "active": True, "restore": True, "k_override": None},
            "choice": choice, "domain": "", "spots": [], "spot_ids": [], "sd": None}


full = [n not in ("FeOT", "H2O", "CO2") for n in NAMES]
subset = [n in ("SiO2", "Al2O3", "MgO", "CaO", "Na2O") for n in NAMES]
project = {
    "software": "mb-core 0.1.0",
    "meta": {"run_id": "Synthetic sandwich", "pressure": "", "temperature": "", "duration": "", "capsule": "",
             "liner": "", "sample_metal_contact": "",
             "notes": f"Truth: A 30 %, B 70 %; yields {0.6 * t1:.4f} and {0.4 * t2:.4f}; Fe deficit 25 %"},
    "charge": {"geometry": "SandwichABA",
               "materials": [{"name": "A (outer layers)", "comp": a}, {"name": "B (middle layer)", "comp": b},
                             {"name": "C", "comp": [0.0] * 14}],
               "masses": [1.0, 1.0, 1.0], "loads_known": False},
    "phases": [phase("Olivine", "Olivine", p1m), phase("Melt", "Silicate glass/melt", p2m)],
    "melt": 1,
    "spec": {"selected_dry": True, "full": full, "subset": subset, "scale": [1.0] * 14},
    "source": "Dry", "joint_tol": 0.05, "seed": 20261202, "draws": 2000,
}
out = os.path.join(os.path.dirname(os.path.abspath(__file__)), "sandwich_example.json")
json.dump({"project": project, "spots": []}, open(out, "w"), indent=1)
print(out, "expected yields", 0.6 * t1, 0.4 * t2)

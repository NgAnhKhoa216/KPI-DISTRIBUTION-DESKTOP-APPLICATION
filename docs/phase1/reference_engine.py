"""Reference implementation of Chia KPI.xlsx logic (Phase 1).

Reproduces the workbook formulas exactly, INCLUDING the flagged discrepancies
(see FORMULA_SPEC.md section 6). Used to generate Excel-comparison fixtures
and to verify against the workbook's cached values.

Usage: python3 -I reference_engine.py "Chia KPI.xlsx" [out_dir]
"""
import calendar, datetime as dt, json, sys
import openpyxl

MANAGER_ROLE = "QUẢN LÝ"
# output column -> (Taget ngay source column for normal employees, factor, Taget ngay source for manager)
# NOTE D1: GIFT_QTY uses R (Điểm QUÀ) for normal employees but Q (Sản lượng QUÀ) for manager. Preserved.
METRICS = [
    # code,              normal_src,  factor,  manager_src
    ("bill_count_target", ["T"],       "bill",  ["T"]),
    ("BIA_DRINK",         ["F"],       "dt",    ["F"]),
    ("COMBO",             ["H"],       "dt",    ["H"]),
    ("GIFT",              ["R"],       "dt",    ["R"]),
    ("FOOD",              ["G"],       "dt",    ["G"]),
    ("BIA_DRINK_QTY",     ["P"],       "dt",    ["P"]),
    ("COMBO_QTY",         ["X"],       "dt",    ["L", "M", "N"]),  # X = SUM(L:N)
    ("GIFT_QTY",          ["R"],       "dt",    ["Q"]),
    ("FOOD_QTY",          ["O"],       "dt",    ["O"]),
]
TARGET_COLS = "A B C D E F G H I J K L M N O P Q R S T U V W X".split()


def load(path):
    wb = openpyxl.load_workbook(path, data_only=False)
    return wb


def v(ws, ref):
    return ws[ref].value


def so_do(wb):
    """Compute 'So do' sheet. Inputs are the non-formula cells only."""
    ws = wb["So do"]
    month = v(ws, "D1")
    days = calendar.monthrange(month.year, month.month)[1]
    vong_tua, tbb, qua = float(v(ws, "B2")), float(v(ws, "B3")), float(v(ws, "B4"))
    target = days * vong_tua * tbb * 24 + qua            # B1
    bills = vong_tua * days * 24                         # C2
    # shift table rows 7..11 ; C10/C11 are '=10.35%+0.15625%' style formulas -> evaluate
    shifts = {}
    for r, key in zip(range(7, 12), ["9-19", "12-22", "14-24", "18-4", "21-7"]):
        c = v(ws, f"C{r}")
        if isinstance(c, str):
            c = sum(float(p.strip().rstrip("%")) / 100 for p in c.lstrip("=").split("+"))
        shifts[key] = {"row": r, "label": v(ws, f"A{r}"), "count": float(v(ws, f"B{r}")),
                       "pct": float(c), "tbb": v(ws, f"G{r}")}
    total_count = sum(s["count"] for s in shifts.values())                       # B12
    morning_rev_tbb = sum(shifts[k]["tbb"] * shifts[k]["count"] for k in ["9-19", "12-22", "14-24"])
    ev_tbb = (tbb * total_count - morning_rev_tbb) / (shifts["18-4"]["count"] + shifts["21-7"]["count"])  # G10/G11
    shifts["18-4"]["tbb"] = shifts["21-7"]["tbb"] = ev_tbb
    for s in shifts.values():
        s["D"] = s["count"] * s["pct"]; s["E"] = s["pct"] * target; s["F"] = s["E"] * s["count"]
    # tree rows 16..32
    label_to_shift = {"9h-19h": "9-19", "12h-22h": "12-22", "14h-24h": "14-24", "18h-4h": "18-4", "21h-7h": "21-7"}
    tree = []
    section = None
    for r in range(16, 33):
        a, b, c = v(ws, f"A{r}"), v(ws, f"B{r}"), v(ws, f"C{r}")
        if a: section = a.strip().rstrip(":")
        node = {"row": r, "section": section, "slot": b, "name": c}
        if b and b.startswith("PV"):
            node["shift"] = label_to_shift[b[b.index("(") + 1:b.index(")")]]
        tree.append(node)
    by_row = {n["row"]: n for n in tree}
    # morning PV (rows 18-20): D = pct, E = D*B1, F = E/G(shift)
    for r in (18, 19, 20):
        n = by_row[r]
        if n["name"]:
            s = shifts[n["shift"]]; n["D"] = s["pct"]; n["E"] = n["D"] * target; n["F"] = n["E"] / s["tbb"]
    lead_m = by_row[17]
    lead_m["D"] = sum(by_row[r].get("D", 0) for r in (18, 19, 20)); lead_m["E"] = lead_m["D"] * target
    lead_m["F"] = sum(by_row[r].get("F", 0) for r in (18, 19, 20))
    # evening / night PV: F = (C2 - F17) * E / (B1 - E17)
    for lead, members in ((21, range(22, 27)), (27, range(28, 33))):
        for r in members:
            n = by_row[r]
            if n["name"]:
                s = shifts[n["shift"]]; n["D"] = s["pct"]; n["E"] = n["D"] * target
                n["F"] = (bills - lead_m["F"]) * n["E"] / (target - lead_m["E"])
        L = by_row[lead]
        L["D"] = sum(by_row[r].get("D", 0) for r in members); L["E"] = L["D"] * target
        L["F"] = sum(by_row[r].get("F", 0) for r in members)
    mgr = by_row[16]
    mgr["D"] = sum(by_row[r]["D"] for r in (17, 21, 27)); mgr["E"] = sum(by_row[r]["E"] for r in (17, 21, 27))
    mgr["F"] = sum(by_row[r]["F"] for r in (17, 21, 27))
    for n in tree:
        if "F" in n and n["row"] != 16: n["G"] = n["F"] / bills
    # VLOOKUP(J, C16:G32, 2) for %dt ; VLOOKUP(J, C17:G32, 5) for %bill ; Excel VLOOKUP is case-insensitive, first match
    def lookup(code, start_row, col):
        for n in tree:
            if n["row"] >= start_row and n["name"] and n["name"].lower() == code.lower():
                return n.get(col)
        raise KeyError(code)
    alloc = []
    for r in range(2, 15):
        code = v(ws, f"J{r}")
        if not code: continue
        alloc.append({"sale": v(ws, f"I{r}"), "code": code, "shift_label": v(ws, f"K{r}"),
                      "dt_pct": lookup(code, 16, "D"), "bill_pct": lookup(code, 17, "G")})
    return {"month": month.date().isoformat(), "days": days, "vong_tua": vong_tua, "tbb": tbb, "qua": qua,
            "target": target, "monthly_bills": bills, "shifts": shifts, "tree": tree, "alloc": alloc}


def daily_targets(wb):
    ws = wb["Taget ngay"]
    out = []
    for r in range(5, ws.max_row + 1):
        d = ws[f"A{r}"].value
        if not isinstance(d, dt.datetime): continue
        rec = {col: ws[f"{col}{r}"].value for col in TARGET_COLS}
        rec["A"] = d.date().isoformat()
        rec["X"] = rec["L"] + rec["M"] + rec["N"]  # X = SUM(L:N)
        out.append(rec)
    return out


def employees(wb):
    """Employee master as listed in the output sheet (one block of rows per employee)."""
    ws = wb["KPI target nhân viên ngày"]
    seen = {}
    for r in range(8, ws.max_row + 1):
        code = ws[f"D{r}"].value
        if code and code not in seen:
            seen[code] = {"code": code, "name": ws[f"E{r}"].value, "sale": ws[f"F{r}"].value,
                          "role": ws[f"G{r}"].value, "store_code": ws[f"B{r}"].value, "store_name": ws[f"C{r}"].value}
    return list(seen.values())


def employee_daily_kpi(day, emp, alloc_by_code):
    out = {}
    if emp["role"] == MANAGER_ROLE:           # RULE B: manager = 100% of store target, always first
        for code, _, _, msrc in METRICS:
            out[code] = sum(day[c] for c in msrc)
        return out
    a = alloc_by_code[emp["code"].lower()]
    for code, src, factor, _ in METRICS:
        pct = a["bill_pct"] if factor == "bill" else a["dt_pct"]
        out[code] = sum(day[c] for c in src) * pct
    return out


def generate(path):
    wb = load(path)
    sd = so_do(wb)
    days = daily_targets(wb)
    emps = employees(wb)
    alloc_by_code = {a["code"].lower(): a for a in sd["alloc"]}
    rows = []
    for e in emps:
        for d in days:
            rows.append({"target_date": d["A"], "store_code": e["store_code"], "store_name": e["store_name"],
                         "employee_code": e["code"], "employee_name": e["name"], "employee_sale": e["sale"],
                         "employee_role_name": e["role"], **employee_daily_kpi(d, e, alloc_by_code),
                         "tree_rule_warning": ""})
    return sd, days, emps, rows


if __name__ == "__main__":
    sd, days, emps, rows = generate(sys.argv[1])
    print(json.dumps({"target": sd["target"], "bills": sd["monthly_bills"], "rows": len(rows)}, ensure_ascii=False))

"""規則の確かめ (福盛・CPJD・京都の話し声) と、TSV の「推測」の行の置き換えの下書き"""
import csv
import glob
import json
import os
import re
import sys
from collections import Counter, defaultdict

import numpy as np

sys.path.insert(0, "/work")
import keihan as K

IN, OUT = "/in", "/work/out"
os.makedirs(OUT, exist_ok=True)
K.load_fukumori(f"{IN}/fukumori.tsv")


def surfaces(key, src):
    m = re.match(r"^([^\s(\[]+)(?:\[[^\]]*\])?(?:\(([^)]*)\))?", src)
    if not m:
        return []
    kana, kanji = m.group(1), m.group(2)
    out = []
    if kanji:
        out += [k for k in re.split(r"[、,]", kanji) if k]
    out.append(kana)
    return out


def single_word(text, key):
    ws = [w for w in K.words(text) if w["pos"] != "記号"]
    if len(ws) == 1 and K.norm(ws[0]["pron"]) == key:
        return ws[0]
    return None


# ---- 1. 福盛の 1 語の名詞で、東京 → 京阪 の対応を数える -----------------------------------------
entries = []
for key, (t, src) in K.FUKU.items():
    if not K.parse(t):
        continue
    ws = None
    for s in surfaces(key, src):
        cand = [w for w in K.words(s) if w["pos"] != "記号"]
        if cand and K.norm("".join(w["pron"] for w in cand)) == key:
            ws = cand
            break
    entries.append((key, t, src, ws))
K.train(entries)

# 対応の表 (報告用)
table = []
for f, c in sorted(K.NOUN.c.items(), key=lambda x: str(x[0])):
    if len(f) == 2:
        table.append((f, sum(c.values()), c.most_common(3)))
for f, c in sorted(K.VERB.c.items(), key=lambda x: str(x[0])):
    table.append(("動詞",) + (f,) and (("動詞", f), sum(c.values()), c.most_common(2)))

# ---- 2. 福盛の項目で、当たりを測る (自分自身は辞書から引かない) ------------------------------------
res = defaultdict(lambda: [0, 0, 0])  # 規則の名前 → [当たり, 外れ, 基準 (README の規則) の当たり]
miss_examples = defaultdict(list)
n_total = n_read = 0
for key, t, src, ws in entries:
    n_total += 1
    if not ws:
        continue
    n_read += 1
    pred, name = K.predict(ws, exclude=key, kyoto=False)
    # 基準: 今の「推測」の規則 (東京の句の核のまま)
    acc = ws[0]["acc"]
    base = K.readme_rule(K.moras(key), acc)
    cat = name.split(" (")[0] + (" (" + name.split(" (", 1)[1].split(":")[0].split(" + ")[0].strip(" )") + ")" if " (" in name else "")
    if "活用表" in name:
        cat += " 活用"
    if "付属" in name:
        cat += " + 付属"
    if pred is None:
        res["(出せない) " + name][0] += 0
        res["(出せない) " + name][1] += 1
        continue
    ok = pred == t
    r = res[cat]
    r[0] += ok
    r[1] += (not ok)
    r[2] += base == t
    if not ok and len(miss_examples[cat]) < 12:
        miss_examples[cat].append(f"{src} → 規則 {pred}")

# ---- 3. 実測 (CPJD・京都の話し声) と比べる ------------------------------------------------------
def classify(v):
    n = len(v)
    good = [x for x in v if x is not None]
    if n < 2 or len(good) < max(2, 0.7 * n):
        return None
    x = np.array([np.nan if s is None else s for s in v], float)
    idx = np.arange(n)
    ok = ~np.isnan(x)
    x = np.interp(idx, idx[ok], x[ok])
    drops = x[:-1] - x[1:]
    i = int(np.argmax(drops))
    k = i + 1 if drops[i] >= 2.0 else 0
    peak = k - 1 if k else int(np.argmax(x))
    low_start = peak > 0 and x[peak] - x[0] >= 2.5 and x[0] <= x[1:peak + 1].min() + 0.5
    if not low_start:
        return f"H{k}"
    if k == 0:
        return "L0" if peak == n - 1 else f"L{peak + 1}"
    return f"L{k}"


def phrases_of(text):
    """OpenJTalk の句 (chain_flag で区切る) → [(かな, 語の並び)]"""
    out = []
    for w in K.words(text):
        if w["pos"] == "記号":
            continue
        if out and w["chain_flag"] == 1:
            out[-1][1].append(w)
        else:
            out.append(["", [w]])
    return [(K.norm("".join(w["pron"] for w in ws)), ws) for _, ws in out]


meas = []  # (出どころ, かな, 実測, 規則, 辞書)
yt = json.load(open(f"{IN}/yt_result.json", encoding="utf-8"))
for r in yt["cmp"]:
    if r["got"] is None or r["res"] == "判定できない":
        continue
    for k, ws in phrases_of(r["text"]):
        if k == r["kana"]:
            pred, name = K.predict(ws, exclude=k)
            meas.append(("京都の話し声", k, r["got"], pred, name, r["tsv"]))
            break
cp = json.load(open(f"{IN}/result.json", encoding="utf-8"))
for spk, sents in cp.items():
    for sid, phs in sents.items():
        p = f"{IN}/cpjd/{spk}/{sid}.txt"
        if not os.path.exists(p):
            continue
        text = open(p, encoding="utf-8-sig").read()
        mine = {k: ws for k, ws in phrases_of(text)}
        for ph in phs:
            got = classify(ph["st"])
            if not got or ph["kana"] not in mine:
                continue
            ws = mine[ph["kana"]]
            pred, name = K.predict(ws, exclude=ph["kana"])
            dic = K.lookup(ph["kana"])
            meas.append(("CPJD " + spk.split("_")[1], ph["kana"], got, pred, name, dic))

# ---- 4. TSV の「推測」の行を置き換えた下書き -----------------------------------------------------
def pattern_hl(t, n):
    p = K.parse(t)
    if not p:
        return ""
    reg, k = p
    out = []
    for i in range(1, n + 1):
        if reg == "H":
            out.append("高" if k == 0 or i <= k else "低")
        else:
            if k == 0 or k > n:
                out.append("高" if i == n else "低")
            elif i == k:
                out.append("高")
            else:
                out.append("低")
    return "".join(out)


changes = []
summary = {}
for name in ["01", "02"]:
    with open(f"{IN}/{name}.tsv", encoding="utf-8-sig", newline="") as f:
        lines = f.read().split("\r\n")
    head = lines[0].split("\t")
    ix = {h: i for i, h in enumerate(head)}
    rows = [l.split("\t") for l in lines[1:] if l]
    sent = defaultdict(list)
    text_of = {}
    for r in rows:
        key = (r[ix["場面"]], r[ix["文"]])
        sent[key].append(r)
        if r[ix["文の全文"]].strip():
            text_of[key] = r[ix["文の全文"]].strip()
    cnt = Counter()
    for key, rs in sent.items():
        text = text_of.get(key, "")
        ws_all = [w for w in K.words(text) if w["pos"] != "記号"] if text else []
        spans, pos = [], 0
        for w in ws_all:
            k = K.norm(w["pron"])
            spans.append((pos, pos + len(k), w))
            pos += len(k)
        joined = "".join(K.norm(w["pron"]) for w in ws_all)
        tsv_joined = "".join(r[ix["かな"]] for r in rs)
        aligned = joined == tsv_joined
        off = 0
        for r in rs:
            kana = r[ix["かな"]]
            a, b = off, off + len(kana)
            off = b
            if r[ix["確からしさ"]] != "推測":
                continue
            if "別の語" in r[ix["根拠"]]:
                cnt["11-23 に手で直した行は残す"] += 1
                continue
            cnt["推測"] += 1
            if not aligned:
                cnt["読みが合わず置き換えない"] += 1
                continue
            ws = [w for s, e, w in spans if a <= s < b]
            if not ws or spans and any(s < a < e for s, e, _ in spans):
                cnt["語の切れ目が句とずれる"] += 1
                continue
            pred, rname = K.predict(ws)
            if pred is None or not rname.startswith("規則"):
                cnt["規則で出せない"] += 1
                continue
            p = K.parse(pred)
            if p and p[1] > K.moras(kana):
                cnt["規則で出せない"] += 1
                continue
            old = r[ix["型"]]
            cnt["置き換えた"] += 1
            if pred != old:
                cnt["型が変わる"] += 1
                changes.append((name, f"{r[ix['場面']]}-{r[ix['文']]}-{r[ix['句']]}", kana, old, pred, rname, text))
            r[ix["型"]] = pred
            r[ix["高低"]] = pattern_hl(pred, K.moras(kana))
            adopt = os.environ.get("ADOPT", "")
            r[ix["確からしさ"]] = (rname[:-1] + f"、{adopt})") if adopt and rname.endswith(")") else rname
            r[ix["根拠"]] = f"2026-11-28 規則で写した (前は推測 {old}: {r[ix['根拠']]})"
    with open(f"{OUT}/{name}-rules.tsv", "w", encoding="utf-8", newline="") as f:
        f.write("\r\n".join(["\t".join(head)] + ["\t".join(r) for r in rows]) + "\r\n")
    summary[name] = dict(cnt)

# 変わる行が実測と合うか
mby = defaultdict(list)
for src, k, got, pred, name, dic in meas:
    mby[k].append(got)

# ---- 報告 -------------------------------------------------------------------------------
o = []
o.append(f"福盛の項目 {n_total}・語の並びが読めた {n_read}")
o.append("規則の名前\t当たり\t外れ\t当たりの割合\t同じ項目で今の推測の規則 (東京の核のまま) の当たり")
tot = [0, 0, 0]
for k, (a, b, c) in sorted(res.items(), key=lambda x: -(x[1][0] + x[1][1])):
    if k.startswith("(出せない)"):
        o.append(f"{k}\t-\t{b}\t-\t-")
        continue
    o.append(f"{k}\t{a}\t{b}\t{a / max(a + b, 1) * 100:.0f}%\t{c / max(a + b, 1) * 100:.0f}%")
    tot = [tot[0] + a, tot[1] + b, tot[2] + c]
o.append(f"合計 (出せたもの)\t{tot[0]}\t{tot[1]}\t{tot[0] / max(tot[0] + tot[1], 1) * 100:.1f}%\t{tot[2] / max(tot[0] + tot[1], 1) * 100:.1f}%")
o.append("\n## 外れの例")
for k, ex in miss_examples.items():
    o.append(f"[{k}] " + " / ".join(ex[:8]))
o.append("\n## 名詞の対応の表 (拍, 東京の核の形) → 京阪の型の多数 (上位 3)")
for f, n, top in table:
    if n >= 5:
        o.append(f"{f}\t{n}\t" + "  ".join(f"{r}×{c}" for r, c in top))
o.append("\n## 実測との比べ (実測の型が読めた句。1 回ごと)")
for srcname in sorted(set(m[0] for m in meas)):
    ms = [m for m in meas if m[0] == srcname]
    rp = [m for m in ms if m[3]]
    dp = [m for m in ms if m[5]]
    o.append(f"{srcname}: 句 {len(ms)}・規則が出せた {len(rp)} のうち実測と合う {sum(m[2] == m[3] for m in rp)} ({sum(m[2] == m[3] for m in rp) / max(len(rp), 1) * 100:.0f}%)・辞書/TSV の型がある {len(dp)} のうち実測と合う {sum(m[2] in str(m[5]).split('/') for m in dp)} ({sum(m[2] in str(m[5]).split('/') for m in dp) / max(len(dp), 1) * 100:.0f}%)")
o.append("\n## TSV の置き換え")
for k, v in summary.items():
    o.append(f"{k}: {v}")
o.append("\n## 型が変わる行 (ファイル・行・かな・前 → 規則・規則の名前・実測があれば)")
for c in changes:
    m = mby.get(c[2])
    mm = ""
    if m:
        mc = Counter(m)
        mm = f"\t実測 {' '.join(f'{a}×{b}' for a, b in mc.most_common())} → {'合う' if c[4] in mc else '合わない'}"
    o.append(f"{c[0]}\t{c[1]}\t{c[2]}\t{c[3]} → {c[4]}\t{c[5]}{mm}")
open(f"{OUT}/report.txt", "w", encoding="utf-8").write("\n".join(o) + "\n")
print("\n".join(o[:60]))

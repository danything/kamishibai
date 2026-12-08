"""東京式 (OpenJTalk) の型と品詞から、京阪式 (福盛 2019 の書き方) の型を規則で出す。

型の書き方: 先頭 H/L (高起・低起) + 数字 (その拍のあとで下がる。0 は下がらない)。福盛 2019 と同じ。
規則は 3 つの層:
  1. 文献の対応 (金田一の類別の 2 拍名詞・動詞の 1 類/2 類、福盛 3.1 節の活用表、京都の ました・ましょう)
  2. 福盛の語から数えた対応 (東京の核の形 → 京阪の型、助詞の付き方)。確かめのときは自分自身を数から外す
  3. どちらも無ければ、今の「推測」の規則 (東京の核のまま)
"""
import csv
import re
from collections import Counter, defaultdict
from functools import lru_cache

import pyopenjtalk

SMALL = set("ャュョァィゥェォヮ")
VOWEL = {}
for row, v in [("アカサタナハマヤラワガザダバパャァ", "ア"), ("イキシチニヒミリギジヂビピィ", "イ"), ("ウクスツヌフムユルグズヅブプュゥヴ", "ウ"),
               ("エケセテネヘメレゲゼデベペェ", "エ"), ("オコソトノホモヨロヲゴゾドボポョォ", "オ")]:
    for k in row:
        VOWEL[k] = v


def norm(pron: str) -> str:
    s = pron.replace("’", "").replace("'", "").replace("ヲ", "オ")
    out = []
    for ch in s:
        if ch == "ー":
            out.append(VOWEL.get(out[-1], "ア") if out else "")
        elif ch in "、。？！,.?! 　":
            continue
        else:
            out.append(ch)
    return "".join(out)


def moras(k: str) -> int:
    return sum(1 for ch in k if ch not in SMALL)


def parse(t):
    m = re.match(r"^([HL])(\d+)$", t or "")
    return (m.group(1), int(m.group(2))) if m else None


def tclass(t):
    p = parse(t)
    if not p:
        return None
    return f"{p[0]}0" if p[1] == 0 else f"{p[0]}*"


# ---- 福盛 2019 の辞書 (同じかなの別の語を拾わないよう、漢字が書いてあれば表記を確かめる) ----------------
FUKU = {}


def load_fukumori(path):
    with open(path, encoding="utf-8-sig") as f:
        for r in csv.DictReader(f, delimiter="\t"):
            FUKU.setdefault(r["key"], (r["type"], r["src"]))


def glosses(src):
    m = re.match(r"^([^\s(\[]+)(?:\[[^\]]*\])?(?:\(([^)]*)\))?", src)
    if not m:
        return None, []
    return m.group(1), [g for g in re.split(r"[、,]", m.group(2) or "") if g]


def is_kana(s):
    return bool(re.fullmatch(r"[ぁ-ゖァ-ヺー]+", s or ""))


def lookup(key, exclude=None, surface=None):
    if key == exclude:
        return None
    v = FUKU.get(key)
    if not v:
        return None
    t, src = v
    if surface:
        _, gl = glosses(src)
        if gl and surface not in gl:
            return None  # 同じ読みの別の語。台本がかなだけのときも、辞書の語に漢字が書いてあれば同じ語か分からないので使わない
    return t


# ---- OpenJTalk ------------------------------------------------------------------------
@lru_cache(maxsize=None)
def _frontend(text):
    return tuple(tuple(sorted(w.items())) for w in pyopenjtalk.run_frontend(text))


def words(text):
    return [dict(w) for w in _frontend(text)]


@lru_cache(maxsize=None)
def tokyo_lex(orig):
    """語を単独で読んだときの東京式 (読み, 拍, 核)"""
    ws = [w for w in words(orig) if w["pos"] != "記号"]
    if not ws:
        return None
    k = norm("".join(w["pron"] for w in ws))
    return k, moras(k), ws[0]["acc"]


# ---- 数えた対応 (自分自身を外して引ける) ----------------------------------------------------
class Tally:
    def __init__(self):
        self.c = defaultdict(Counter)
        self.own = defaultdict(list)  # 項目のかな → [(表の鍵, 値)]

    def add(self, key, val, owner=None):
        self.c[key][val] += 1
        if owner:
            self.own[owner].append((key, val))

    def get(self, key, exclude=None, min_count=5):
        c = Counter(self.c.get(key, {}))
        for k, v in self.own.get(exclude, []):
            if k == key and c[v] > 0:
                c[v] -= 1
        c = +c
        tot = sum(c.values())
        if tot < min_count:
            return None
        top, n = c.most_common(1)[0]
        if n / tot < MIN_SHARE:
            return None  # 多数がはっきりしないときは使わない
        return top


MIN_SHARE = float(__import__("os").environ.get("MIN_SHARE", "0.6"))


def tidy(t):
    """低起で 1 拍目のあとに下がる (L1) は、高起の H1 と同じ高低になる"""
    return "H1" if t == "L1" else t


NOUN = Tally()   # (拍, 東京の核の形, 語種) → 京阪の型 (東京の核からの相対)
VERB = Tally()   # (拍, 東京で平板か, 一段か) → 京阪の式 (H/L)
ATT = Tally()    # (体言/用言, 型の組, 付属のかな) → 付き方


def shape(n, acc):
    return "0" if acc == 0 else ("1" if acc == 1 else ("n" if acc == n else f"m{acc}"))


def goshu(surface):
    if re.fullmatch(r"[ァ-ヺー]+", surface or ""):
        return "外"
    if re.fullmatch(r"[一-龥]{1,2}", surface or ""):
        return "漢字"
    return "他"


def rel(n, acc, t):
    p = parse(t)
    if not p:
        return None
    reg, k = p
    if k == 0:
        return (reg, "0")
    if acc and k == acc:
        return (reg, "=")
    if k == n:
        return (reg, "n")
    return (reg, k)


def back(n, acc, r):
    reg, k = r
    if k == "0":
        return f"{reg}0"
    if k == "=":
        return f"{reg}{acc}"
    if k == "n":
        return f"{reg}{n}"
    return f"{reg}{k}" if k <= n else None


def noun_learned(n, acc, surface, exclude=None):
    for key in [(min(n, 6), shape(n, acc), goshu(surface)), (min(n, 6), shape(n, acc))]:
        r = NOUN.get(key, exclude)
        if r:
            return back(n, acc, r)
    return None


def noun_by_class(n, acc):
    """金田一の類別の対応 (2 拍名詞)。1 類 平板 → H0、2・3 類 尾高 → H1 (大阪では 3 類も H1)、4・5 類 頭高 → L0"""
    if acc == 0:
        return "H0"
    if n == 2:
        return "H1" if acc == 2 else "L0"
    return None


def readme_rule(n, acc):
    """今の TSV の「推測」の規則 (README)"""
    if acc == 0:
        return "H0"
    if n == 2 and acc == 2:
        return "H1"
    if n == 2 and acc == 1:
        return "L0"
    return f"H{min(acc, n)}"


def att_code(t, head_n, gold):
    """付属が付いたときの型を、元の型からの相対で表す"""
    if gold == t:
        return "same"
    g = parse(gold)
    if not g:
        return None
    reg, k = g
    if k == 0:
        return f"{reg}0"
    d = k - head_n
    return f"{reg}n{d:+d}"


def att_back(code, t, head_n, total_n):
    if code == "same":
        return t
    reg = code[0]
    if code[1:] == "0":
        return f"{reg}0"
    d = int(code[2:])
    k = head_n + d
    return f"{reg}{k}" if 1 <= k <= total_n else None


def attach_readme(t, head_n, tail):
    """README の規則 (福盛の例から): 核のある語はそのまま、H0 はそのまま、L0 は語の最後の拍だけ高い。です は L0 のまま"""
    reg, k = parse(t)
    if k != 0:
        return t
    if tail.startswith("デモ"):
        return f"{reg}{head_n + 1}"
    if reg == "H":
        return f"H{head_n}" if tail.startswith("ヤ") else "H0"
    if tail.startswith("デス") or tail.startswith("デショ"):
        return "L0"
    return f"L{head_n}"


def attach(t, head_n, tail, kind, exclude=None):
    if not tail:
        return t, ""
    total = head_n + moras(tail)
    tc = tclass(t)
    for key in [(kind, tc, tail), (kind, tc, tail[:2]), (kind, tc, tail[:1])]:
        code = ATT.get(key, exclude, min_count=3)
        if code:
            v = att_back(code, t, head_n, total)
            if v:
                return v, "付属: 数えた"
    return attach_readme(t, head_n, tail), "付属: README"


# ---- 動詞の活用 (福盛 2019 3.1 節の表。拍は終止形の拍 2〜5) ---------------------------------
CLS = ["L0_C", "L0_V", "H0_C", "H0_V", "H1_C"]


def T(*rows):
    return {n: dict(zip(CLS, r.split())) for n, r in zip(range(2, 6), rows)}


CONJ = {
    "た": T("L0 H1 H1 H1 H1", "L2 L2 H2 H1 -", "L3 L2 H3 H2 -", "L3 L3 H3 H3 -"),
    "て": T("L0 H1 H1 H1 H1", "L2 L2 H2 H1 -", "L3 L2 H3 H2 -", "L3 L3 H3 H3 -"),
    "て+補助": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "てる": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "とく": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "とる": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "といた": T("L3 H2 H3 H2 H3", "L3 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "とけ": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "たい": T("L2 H1 H2 H1 H2", "L3 L2 H3 H2 -", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -"),
    "たく": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "ない": T("L2 H1 H2 H1 H2", "L3 L2 H3 H2 -", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -"),
    "なかった": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "てない": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "へん": T("L2 H1 H1 H1 H1", "L2 L2 H2 H1 -", "L3 L2 H3 H2 -", "L4 L3 H4 H3 -"),
    "へんかった": T("L2 H1 H1 H1 H1", "L2 L2 H2 H1 -", "L3 L2 H3 H2 -", "L4 L3 H4 H3 -"),
    "てへん": T("L3 H2 H3 H2 -", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "ん": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "んかった": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    "ます": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "ません": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
    "ました": T("L3 H2 H3 H2 H3", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -"),
    # 大阪 (README の規則): ましょう -2
    "ましょう": T("L4 H3 H4 H3 H4", "L5 L4 H5 H4 -", "L6 L5 H6 H5 -", "L7 L6 H7 H6 -"),
}
# 京都 (京ことばのサイトの活用形の表): ました は語幹の終わりのあとで下がる (-4)、ましょう は平ら (0)
KYOTO = {
    "ました": T("L2 H1 H2 H1 H2", "L3 L2 H3 H2 -", "L4 L3 H4 H3 -", "L5 L4 H5 H4 -"),
    "ましょう": T("L0 H0 H0 H0 H0", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -", "L0 L0 H0 H0 -"),
}

ENDINGS = [
    ("ヘンカッタ", "へんかった"), ("ヒンカッタ", "へんかった"), ("ナカッタ", "なかった"), ("ンカッタ", "んかった"),
    ("マショオ", "ましょう"), ("マシタ", "ました"), ("マセン", "ません"), ("マス", "ます"),
    ("トイタ", "といた"), ("テヘン", "てへん"), ("デヘン", "てへん"), ("テナイ", "てない"), ("デナイ", "てない"),
    ("テル", "てる"), ("デル", "てる"), ("トル", "とる"), ("ドル", "とる"), ("トク", "とく"), ("ドク", "とく"), ("トケ", "とけ"), ("ドケ", "とけ"),
    ("タイ", "たい"), ("タク", "たく"), ("ナイ", "ない"), ("ヘン", "へん"), ("ヒン", "へん"),
    ("テ", "て"), ("デ", "て"), ("タ", "た"), ("ダ", "た"), ("ン", "ん"),
]
AUX_HEADS = ("イ", "ア", "オ", "ミ", "シモ", "シマ", "ク", "キ", "モラ", "モロ", "クレ", "ル", "マ")


def verb_class(w0, exclude):
    """(式の列の名前, 出どころ)。福盛の辞書に終止形があればそれ。無ければ数えた対応、さらに無ければ金田一の対応 (東京の平板 → 高起・起伏 → 低起)"""
    lex = tokyo_lex(w0["orig"])
    if not lex:
        return None, None, None
    bkey, bn, bacc = lex
    ct = w0["ctype"]
    v = "V" if (ct.startswith("一段") or ct.startswith("サ変") or ct.startswith("カ変")) else "C"
    t = lookup(bkey, exclude, w0["orig"])
    src = "辞書"
    if t is None:
        reg = VERB.get((min(bn, 5), bacc == 0, v), exclude)
        if reg:
            t, src = f"{reg}0", "数えた対応"
        else:
            t, src = ("H0" if bacc == 0 else "L0"), "類の対応"
    if t == "H1" and bn == 2:
        return "H1_C", src, bn
    p = parse(t)
    if not p:
        return None, src, bn
    return f"{p[0]}0_{v}", src, bn


def is_func(w):
    return w["pos"] in ("助詞", "助動詞") or (w["pos"] == "動詞" and w.get("pos_group1") == "非自立") or \
        (w["pos"] == "名詞" and w.get("pos_group1") in ("非自立", "接尾") and w.get("pos_group2") in ("助動詞語幹", "特殊"))


def verb_core(ws, exclude, kyoto):
    """動詞 + 活用 → (型, 核の拍, 残りの付属, 名前)"""
    w0 = ws[0]
    cls, src, bn = verb_class(w0, exclude)
    if not cls:
        return None, 0, "", "動詞の式が取れない"
    n = min(max(bn, 2), 5)
    stem = norm(w0["pron"])
    rest = norm("".join(w["pron"] for w in ws[1:]))
    base_t = "H1" if cls == "H1_C" else cls.split("_")[0]
    if not rest:
        return base_t, moras(stem), "", f"動詞の式: {src}"
    for pre, name in ENDINGS:
        if rest.startswith(pre):
            after = rest[len(pre):]
            key = name
            if name == "て" and after.startswith(AUX_HEADS):
                key, after = "て+補助", ""
            tab = (KYOTO.get(key) if kyoto else None) or CONJ[key]
            v = tab[n][cls]
            if v in (None, "-"):
                return None, 0, "", "表に無い組み合わせ"
            return v, moras(stem) + moras(pre), after, f"動詞の式: {src} + 活用表{'(京都)' if kyoto and key in KYOTO else ''}"
    if w0["cform"].startswith("基本形"):
        return base_t, moras(stem), rest, f"動詞の式: {src}"
    return None, 0, "", f"活用が読めない ({rest})"


def noun_head(head, exclude):
    """名詞など (付属の前まで) → (型, 名前)"""
    hk = norm("".join(w["pron"] for w in head))
    hn = moras(hk)
    surface = "".join(surf(w) for w in head)
    t = lookup(hk, exclude, surface)
    if t:
        return t, "辞書の語"
    if len(head) == 1:
        w = head[0]
        lex = tokyo_lex(w["orig"]) if w["orig"] not in ("*", "") else None
        acc = lex[2] if lex and lex[0] == hk else w["acc"]
        lt = noun_learned(hn, acc, surface, exclude)
        if lt:
            return lt, "東京→京阪の対応 (福盛で数えた)"
        ct = noun_by_class(hn, acc)
        if ct:
            return ct, "類の対応"
        return readme_rule(hn, acc), "推測"
    # 複合語: 式は前の語から、核は東京の複合語の核から
    first = head[0]
    fk = norm(first["pron"])
    ft = lookup(fk, exclude, surf(first))
    if not ft:
        lex = tokyo_lex(first["orig"]) if first["orig"] not in ("*", "") else None
        facc = lex[2] if lex and lex[0] == fk else 0
        ft = noun_learned(moras(fk), facc, first["string"]) or noun_by_class(moras(fk), facc) or readme_rule(moras(fk), facc)
    reg = parse(ft)[0] if parse(ft) else "H"
    lexc = tokyo_lex(surface)
    cacc = lexc[2] if lexc and lexc[0] == hk else head[0]["acc"]
    if cacc == 0:
        return f"{reg}0", "複合 (前の語の式 + 東京の核)"
    return f"{reg}{max(cacc, 2) if reg == 'L' else cacc}", "複合 (前の語の式 + 東京の核)"


def split(ws):
    ws = [w for w in ws if w["pos"] != "記号"]
    if not ws:
        return None, [], []
    w0 = ws[0]
    if w0["pos"] == "動詞" and w0.get("pos_group1") == "自立":
        return "用言", ws, []
    if w0["pos"] == "形容詞":
        return "形容詞", ws, []
    head = []
    for w in ws:
        if is_func(w) and head:
            break
        head.append(w)
    return "体言", head, ws[len(head):]


def _predict(ws, exclude=None, kyoto=True):
    """句の語の並び → (型, 規則の名前)。出せなければ (None, 理由)"""
    kind, head, tail_ws = split(ws)
    if not kind:
        return None, "空"
    ws = [w for w in ws if w["pos"] != "記号"]
    full = norm("".join(w["pron"] for w in ws))
    t = lookup(full, exclude, "".join(surf(w) for w in ws))
    if t:
        return t, "辞書の句"
    if kind == "用言":
        v, core_n, after, name = verb_core(ws, exclude, kyoto)
        if v is None:
            return None, name
        if after:
            v, an = attach(v, core_n, after, "用言", exclude)
            name += f" + {an}"
        return v, f"規則 ({name})"
    if kind == "形容詞":
        w0 = ws[0]
        lex = tokyo_lex(w0["orig"])
        if not lex or norm(w0["pron"]) != lex[0]:
            return None, "形容詞の活用形 (規則なし)"
        bkey, bn, _ = lex
        t = lookup(bkey, exclude, w0["orig"])
        src = "辞書"
        if not t:
            t, src = f"H{max(bn - 2, 1)}", "-3 型 (福盛)"
        rest = norm("".join(w["pron"] for w in ws[1:]))
        if rest:
            t, an = attach(t, bn, rest, "用言", exclude)
            src += f" + {an}"
        return t, f"規則 (形容詞: {src})"
    if any(w.get("pos_group1") == "数" for w in head):
        return None, "数 (規則の外)"
    t, name = noun_head(head, exclude)
    tail = norm("".join(w["pron"] for w in tail_ws))
    if tail:
        hn = moras(norm("".join(w["pron"] for w in head)))
        t, an = attach(t, hn, tail, "体言", exclude)
        name += f" + {an}"
    return t, ("推測 (東京の核のまま)" if name.startswith("推測") else f"規則 ({name})")


# ---- 福盛の項目から数える -----------------------------------------------------------------
def train(entries):
    """entries: [(かな, 型, src, 語の並び)]"""
    for key, t, src, ws in entries:
        if not ws or not parse(t):
            continue
        kind, head, tail_ws = split(ws)
        if kind == "体言":
            if len(head) == 1 and not tail_ws and head[0]["pos"] == "名詞" and head[0].get("pos_group1") != "数":
                w = head[0]
                r = rel(moras(key), w["acc"], t)
                if r:
                    NOUN.add((min(moras(key), 6), shape(moras(key), w["acc"]), goshu(w["string"])), r, key)
                    NOUN.add((min(moras(key), 6), shape(moras(key), w["acc"])), r, key)
            if tail_ws:
                hk = norm("".join(w["pron"] for w in head))
                ht = lookup(hk, key, "".join(surf(w) for w in head))
                tail = norm("".join(w["pron"] for w in tail_ws))
                if ht and tclass(ht):
                    code = att_code(ht, moras(hk), t)
                    if code:
                        for k in [tail, tail[:2], tail[:1]]:
                            ATT.add(("体言", tclass(ht), k), code, key)
        elif kind == "用言":
            w0 = ws[0]
            lex = tokyo_lex(w0["orig"])
            if lex and lex[0] == key and len(ws) == 1:
                ct = w0["ctype"]
                v = "V" if (ct.startswith("一段") or ct.startswith("サ変") or ct.startswith("カ変")) else "C"
                p = parse(t)
                VERB.add((min(lex[1], 5), lex[2] == 0, v), p[0], key)
            v, core_n, after, _ = verb_core(ws, key, kyoto=False)
            if v and after and tclass(v):
                code = att_code(v, core_n, t)
                if code:
                    for k in [after, after[:2], after[:1]]:
                        ATT.add(("用言", tclass(v), k), code, key)


def predict(ws, exclude=None, kyoto=True):
    t, name = _predict(ws, exclude, kyoto)
    return (tidy(t) if t else t), name


def surf(w):
    """辞書の表記と比べる形。台本がかなだけなら、OpenJTalk の原形 (漢字のことが多い) を使う"""
    s, o = w.get("string", ""), w.get("orig", "")
    if is_kana(s) and o and o != "*" and not is_kana(o) and w["pos"] == "名詞":
        return o
    return s

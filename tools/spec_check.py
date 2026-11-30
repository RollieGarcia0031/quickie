#!/usr/bin/env python3
"""Independent re-implementation of the SPEC.md search/model rules (no imports from
the original app). Passing this against golden/*.json proves SPEC.md is complete.
Run:  python3 tools/spec_check.py golden/
The Rust port should mirror this file's structure function-by-function."""
import json, re, sys
from pathlib import Path
G = Path(sys.argv[1])

W = {"title":100.0,"tags":70.0,"category":45.0,"description":30.0,"command":20.0,"notes":10.0}
CROSS = W["notes"]*0.25
FUZZ_MIN_RATIO, FUZZ_MIN_LEN = 0.82, 4

def is_word(ch): return ch.isalnum() or ch == "_"
def lower(s): return s.lower()

# ---- ratcliff/obershelp ------------------------------------------------
def lcs_block(a, b, alo, ahi, blo, bhi):
    best_i, best_j, best_k = alo, blo, 0
    for i in range(alo, ahi):
        for j in range(blo, bhi):
            k = 0
            while i+k < ahi and j+k < bhi and a[i+k] == b[j+k]: k += 1
            if k > best_k: best_i, best_j, best_k = i, j, k   # strict '>' keeps earliest i, then earliest j
    return best_i, best_j, best_k
def matched(a, b, alo, ahi, blo, bhi):
    i, j, k = lcs_block(a, b, alo, ahi, blo, bhi)
    if k == 0: return 0
    return k + (matched(a,b,alo,i,blo,j) if alo < i and blo < j else 0) \
             + (matched(a,b,i+k,ahi,j+k,bhi) if i+k < ahi and j+k < bhi else 0)
def ratio(a, b):
    a, b = list(a), list(b)
    if not a and not b: return 1.0
    return 2.0*matched(a,b,0,len(a),0,len(b))/(len(a)+len(b))

# ---- word score ----------------------------------------------------------
def word_start_hit(hay_lower, word):
    start = 0
    while True:
        i = hay_lower.find(word, start)
        if i < 0: return False
        if i == 0 or not is_word(hay_lower[:i][-1]): return True
        start = i + len(hay_lower[i:i+1])   # advance one char
def words_of(s):
    out, cur = [], []
    for ch in s:
        if is_word(ch): cur.append(ch)
        else:
            if cur: out.append("".join(cur)); cur = []
    if cur: out.append("".join(cur))
    return out
def word_score(text, needle, weight, fuzzy):
    hay, w = lower(text), lower(needle)
    if not hay or not w: return 0.0
    if hay == w: return weight
    if word_start_hit(hay, w): return weight*0.8
    if w in hay: return weight*0.45
    if fuzzy and len(w) >= FUZZ_MIN_LEN:
        for cand in words_of(hay):
            if len(cand) < FUZZ_MIN_LEN-1: continue
            if ratio(w, cand) >= FUZZ_MIN_RATIO: return weight*0.22
    return 0.0

# ---- tokenizer / query -----------------------------------------------------
def tokenize(text):
    toks, cur, quote = [], [], None
    for ch in text:
        if ch in "\"'":
            starts = (not cur) or "".join(cur).endswith(":")
            if quote == ch: quote = None
            elif quote is None and starts: quote = ch
            else: cur.append(ch)
        elif ch.isspace() and quote is None:
            if cur: toks.append("".join(cur)); cur = []
        else: cur.append(ch)
    if cur: toks.append("".join(cur))
    return toks

FLAGMAP = {"i": re.I, "m": re.M, "s": re.S, "x": re.X}
def parse_query(raw):
    tags, words = [], []
    for t in tokenize(raw):
        if t[:4].lower() == "tag:" and len(t) > 4:
            tg = t[4:].strip().lower()
            if tg: tags.append(tg)
        else: words.append(t)
    if not words: return dict(tokens=[], tags=tags, pattern=None)
    joined = " ".join(words)
    ptxt, ftxt, slash = "", "", False
    if joined[:3].lower() == "re:": ptxt = joined[3:].strip()
    else:
        # /pattern/flags : first char '/', LAST '/' splits, suffix must be only a-z
        last = joined.rfind("/")
        if joined.startswith("/") and last > 0 and all("a" <= c <= "z" for c in joined[last+1:]):
            ptxt, ftxt, slash = joined[1:last], joined[last+1:], True
    if ptxt or ftxt:
        flags, bad = 0, False
        for f in ftxt.lower():
            if f not in FLAGMAP: bad = True; break
            flags |= FLAGMAP[f]
        try:
            if bad: raise re.error("flag")
            pat = re.compile(ptxt, flags)
        except re.error:
            fb = joined if slash else ptxt
            return dict(tokens=tokenize(fb), tags=tags, pattern=None)
        return dict(tokens=[], tags=tags, pattern=pat)
    if joined[:3].lower() == "re:": return dict(tokens=[], tags=tags, pattern=None)
    return dict(tokens=words, tags=tags, pattern=None)
def is_empty(q): return not q["tokens"] and not q["tags"] and q["pattern"] is None

# ---- scoring ------------------------------------------------------------------
def fields_of(c):
    return {"title":c["title"],"category":c["category"],"description":c["description"],
            "command":c["command"],"notes":c["notes"],"tags":" ".join(c.get("keywords",[]))}
def match_score(c, q):
    if is_empty(q): return 0.0
    f = fields_of(c); total = 0.0
    if q["pattern"] is not None:
        mf = {k: q["pattern"].search(v) is not None for k, v in f.items()}
        hay = " ".join([f["title"],f["category"],f["description"],f["command"],f["notes"],f["tags"]])
        if not (any(mf.values()) or q["pattern"].search(hay) is not None): return 0.0
        ft = sum(W[k]*0.6 for k in W if mf[k])
        if ft > 0:
            total += ft
            if mf["title"]: total += W["title"]*0.2
        else: total += CROSS
    for tok in q["tokens"]:
        best = word_score(c["title"], tok, W["title"], True)
        for kw in c.get("keywords", []): best = max(best, word_score(kw, tok, W["tags"], True))
        for k in ("category","description","command","notes"): best = max(best, word_score(f[k], tok, W[k], False))
        if best <= 0: return 0.0
        total += best
    if len(q["tokens"]) > 1:
        phrase = lower(" ".join(q["tokens"]))
        if phrase in lower(c["title"]): total += W["title"]*0.3
        elif any(phrase in lower(k) for k in c.get("keywords", [])): total += W["tags"]*0.3
    for tf in q["tags"]:
        if not any(word_score(k, tf, 1.0, True) > 0 for k in c.get("keywords", [])): return 0.0
        total += 10.0
    return total

def search(cmds, raw):
    q = parse_query(raw)
    if is_empty(q): return list(range(len(cmds)))
    ranked = [(match_score(c, q), i) for i, c in enumerate(cmds)]
    ranked = [(s, i) for s, i in ranked if s > 0]
    ranked.sort(key=lambda t: (-t[0], t[1]))
    return [i for _, i in ranked]

def ckey(n): return " ".join(str(n).split()).lower()
def ranked_groups(cmds, idxs, order):
    groups = {}; names = []
    for cat in order: groups[ckey(cat)] = (cat, []); names.append(ckey(cat))
    for i in idxs:
        k = ckey(cmds[i]["category"])
        if k not in groups: groups[k] = (cmds[i]["category"], []); names.append(k)
        groups[k][1].append(i)
    best = {}
    for rank, i in enumerate(idxs): best.setdefault(ckey(cmds[i]["category"]), rank)
    live = [k for k in names if groups[k][1]]
    live.sort(key=lambda k: best.get(k, len(idxs)))
    return [[groups[k][0], groups[k][1]] for k in live]

def spans(text, raw):
    if not text: return []
    q = parse_query(raw); out = []
    if q["pattern"] is not None:
        for m in q["pattern"].finditer(text):
            if m.end() > m.start(): out.append(m.span())
    else:
        for t in q["tokens"]:
            for m in re.finditer(re.escape(t), text, re.I):
                if m.end() > m.start(): out.append(m.span())
    out.sort(); merged = []
    for s, e in out:
        if merged and s <= merged[-1][1]: merged[-1] = (merged[-1][0], max(e, merged[-1][1]))
        else: merged.append((s, e))
    return [list(m) for m in merged]

# ---- run against golden ----------------------------------------------------------
cmds = json.load(open(G/"sample_loaded.json"))["commands"]
for c in cmds:
    c.setdefault("keywords", [])
bad = 0
for case in json.load(open(G/"search_cases.json"))["cases"]:
    q = case["query"]
    got = search(cmds, q)
    exp = [r["index"] for r in case["results"]]
    if got != exp: bad += 1; print("ORDER", repr(q), got, exp); continue
    pq = parse_query(q)
    if pq["tokens"] != case["parsed"]["tokens"] or pq["tags"] != case["parsed"]["tags"] or \
       (pq["pattern"].pattern if pq["pattern"] else None) != case["parsed"]["pattern"]:
        bad += 1; print("PARSE", repr(q), pq, case["parsed"])
    if not is_empty(pq):
        for r in case["results"]:
            s = match_score(cmds[r["index"]], pq)
            if abs(s - r["score"]) > 1e-3: bad += 1; print("SCORE", repr(q), r["title"], s, r["score"])
    if ranked_groups(cmds, got, json.load(open(G/"sample_loaded.json"))["categories"]) != case["groups"]:
        bad += 1; print("GROUPS", repr(q))
for c in json.load(open(G/"fuzzy_cases.json"))["cases"]:
    if abs(ratio(c["a"], c["b"]) - c["ratio"]) > 1e-9: bad += 1; print("FUZZY", c, ratio(c["a"], c["b"]))
for c in json.load(open(G/"span_cases.json"))["cases"]:
    if spans(c["text"], c["query"]) != c["spans"]: bad += 1; print("SPAN", c, spans(c["text"], c["query"]))
print("SEARCH FAILURES:", bad)

# ======================= model + storage rules (second half) =======================
KNOWN = {"category","title","description","command","notes","kind","keywords","tags"}
def norm(v): return "" if v is None else " ".join(str(v).split())
def as_text(v, default=""):
    if v is None: return default
    return v if isinstance(v, str) else (json.dumps(v) if not isinstance(v, (int, float)) or isinstance(v, bool) else str(v))
def as_keywords(*vals):
    out, seen = [], set()
    for v in vals:
        if v is None: continue
        if isinstance(v, str): cands = v.split(",")
        elif isinstance(v, list): cands = v
        else: continue
        for c in cands:
            t = as_text(c).strip()
            if t and t.lower() not in seen: seen.add(t.lower()); out.append(t)
    return out
def from_dict(d):
    return {"title": as_text(d.get("title"), "Untitled").strip() or "Untitled",
            "category": norm(d.get("category")) or "Uncategorized",
            "description": as_text(d.get("description")), "command": as_text(d.get("command")),
            "notes": as_text(d.get("notes")),
            "kind": "url" if as_text(d.get("kind"), "command").strip().lower() == "url" else "command",
            "keywords": as_keywords(d.get("keywords"), d.get("tags")),
            "extra": {k: v for k, v in d.items() if k not in KNOWN}}
def to_dict(c):
    out = {"category": norm(c["category"]) or "Uncategorized", "title": c["title"] or "Untitled",
           "description": c["description"], "command": c["command"], "notes": c["notes"]}
    if c["kind"] == "url": out["kind"] = "url"
    if c["keywords"]: out["keywords"] = list(c["keywords"])
    for k, v in c["extra"].items(): out.setdefault(k, v)
    return out
def find_name(cats, name):
    k = ckey(name)
    return next((c for c in cats if ckey(c) == k), None)
def merge_categories(cats, cmds):
    merged = []
    for c in cats:
        n = norm(c)
        if n and find_name(merged, n) is None: merged.append(n)
    for c in cmds:
        n = norm(c["category"]) or "Uncategorized"
        s = find_name(merged, n)
        if s is None: merged.append(n); s = n
        c["category"] = s
    if find_name(merged, "Uncategorized") is None: merged.append("Uncategorized")
    return merged
class LoadError(Exception): pass
def load_text(text):
    try: data = json.loads(text)
    except Exception: raise LoadError("json")
    if not isinstance(data, dict): raise LoadError("shape")
    entries = data.get("commands")
    if not isinstance(entries, list): raise LoadError("commands")
    cats = data.get("categories", [])
    if not isinstance(cats, list) or any(not isinstance(c, str) for c in cats): raise LoadError("categories")
    if any(not isinstance(e, dict) for e in entries): raise LoadError("entry")
    cmds = [from_dict(e) for e in entries]
    return merge_categories(cats, cmds), cmds
def save_text(cats, cmds):
    cats = merge_categories(list(cats), cmds)
    return json.dumps({"categories": cats, "commands": [to_dict(c) for c in cmds]}, indent=2, ensure_ascii=False) + "\n"

bad2 = 0
for c in json.load(open(G/"model_cases.json"))["cases"]:
    if to_dict(from_dict(c["input"])) != c["output"] or list(to_dict(from_dict(c["input"]))) != list(c["output"]):
        bad2 += 1; print("MODEL", c["input"], to_dict(from_dict(c["input"])), c["output"])
for c in json.load(open(G/"load_cases.json"))["cases"]:
    text = c.get("input_text") or json.dumps(c["input"], ensure_ascii=False)
    try: cats, cmds2 = load_text(text)
    except LoadError:
        if not c["error"]: bad2 += 1; print("LOAD should succeed", c["name"])
        continue
    if c["error"]: bad2 += 1; print("LOAD should fail", c["name"]); continue
    if cats != c["categories"] or save_text(cats, cmds2) != c["saved_text"]: bad2 += 1; print("SAVE", c["name"])
print("MODEL/LOAD FAILURES:", bad2)
sys.exit(1 if (bad or bad2) else 0)

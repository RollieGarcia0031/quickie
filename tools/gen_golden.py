#!/usr/bin/env python3
"""Generate golden fixtures from the ORIGINAL Python quick-help app.

Usage: python3 tools/gen_golden.py /path/to/quick-help-python-repo golden/
Only needed to regenerate fixtures; the Rust agent just consumes golden/*.json.
"""
import json, os, re, sys, tempfile
from difflib import SequenceMatcher
from pathlib import Path

repo, out = Path(sys.argv[1]), Path(sys.argv[2])
sys.path.insert(0, str(repo))
from quickhelp.core.models import Command
from quickhelp.core.storage import CommandStore, StorageError
from quickhelp.core import search as S
from quickhelp.core.categories import merge_categories

out.mkdir(parents=True, exist_ok=True)

# ---------------------------------------------------------------- corpus
corpus = {
 "categories": ["Video", "Git", "Web", "System", "Uncategorized"],
 "commands": [
  {"category":"Video","title":"Convert MP4 to GIF","description":"Turn a video clip into an animated gif","command":"ffmpeg -i input.mp4 -vf fps=10 output.gif","notes":"Lower fps to shrink the file","keywords":["ffmpeg","gif","convert"]},
  {"category":"Video","title":"Trim video","description":"Cut a section without re-encoding","command":"ffmpeg -ss 00:00:10 -to 00:00:20 -i in.mp4 -c copy out.mp4","notes":"","keywords":["ffmpeg","cut"]},
  {"category":"Video","title":"Extract audio","description":"Save the audio track as mp3","command":"ffmpeg -i in.mp4 -vn -acodec libmp3lame out.mp3","notes":"Use -q:a 2 for good quality","tags":"audio, mp3, FFmpeg"},
  {"category":"Git","title":"Undo last commit","description":"Keep changes staged","command":"git reset --soft HEAD~1","notes":"Do not use after pushing","keywords":["git","undo","reset"]},
  {"category":"Git","title":"Show branch graph","description":"Pretty log graph","command":"git log --oneline --graph --all","notes":"","keywords":["git","log"]},
  {"category":"git","title":"Stash with message","description":"Save work in progress","command":"git stash push -m \"wip\"","notes":"List with git stash list","keywords":["Git","stash","git"]},
  {"category":"Web","title":"Rust documentation","kind":"url","description":"The official Rust docs","command":"https://doc.rust-lang.org/std/","notes":"","keywords":["rust","docs"]},
  {"category":"Web","title":"MDN Web Docs","kind":"URL","description":"HTML, CSS and JS reference","command":"https://developer.mozilla.org/","notes":"Great for CSS","keywords":["css","html","js"]},
  {"category":"Web","title":"Open example site","kind":"url","description":"","command":"","notes":"Link with an empty command","keywords":[]},
  {"category":"System","title":"Disk usage","description":"Largest folders first","command":"du -h --max-depth=1 | sort -hr","notes":"Run in the folder you care about","keywords":["disk","du"]},
  {"category":"System","title":"List listening ports","description":"Which process uses a port","command":"ss -tulpn","notes":"Needs sudo for process names","keywords":["network","ports"]},
  {"category":"System","title":"Docker cleanup","description":"Remove unused images and containers","command":"docker system prune -af\ndocker volume prune -f","notes":"Destructive!","keywords":["docker","cleanup"]},
  {"category":"System","title":"Don't forget the backup","description":"Rsync the home folder","command":"rsync -avh --delete ~/ /mnt/backup/","notes":"It's a dry run with -n","keywords":["backup","rsync"]},
  {"category":"System","title":"Café wifi reset","description":"Restart the network manager","command":"sudo systemctl restart NetworkManager","notes":"Résumé of steps: unplug, wait, replug","keywords":["wifi","café"]},
  {"category":"System","title":"Path with slashes","description":"Find the config","command":"/home/user/.config/app/settings.json","notes":"","keywords":["config","path"]},
  {"category":"Uncategorized","title":"Merge video and audio","description":"Combine streams","command":"ffmpeg -i v.mp4 -i a.mp3 -c copy merged.mp4","notes":"fast","keywords":["merge","ffmpeg"]},
  {"category":"Uncategorized","title":"Merge audio","description":"Concatenate mp3 files","command":"cat a.mp3 b.mp3 > all.mp3","notes":"","keywords":["merge"]},
  {"category":"Uncategorized","title":"Video","description":"merge streams somehow","command":"","notes":"","keywords":[]},
  {"category":"Uncategorized","title":"Multi\nline title ignored?","description":"d","command":"x","notes":"n","keywords":["t"]},
  {"category":"Video","title":"Compress to H.265","description":"Smaller files, same look","command":"ffmpeg -i in.mp4 -c:v libx265 -crf 28 out.mp4","notes":"Slow but effective","keywords":["h265","hevc","compress"],"x_custom":{"rating":5,"tags":["a","b"]}},
  {"category":"Git","title":"Clone shallow","description":"Fetch only the latest commit","command":"git clone --depth 1 <url>","notes":"Use --unshallow to fetch the rest","keywords":["git","clone"]},
  {"category":"Web","title":"Curl JSON POST","description":"Send JSON to an API","command":"curl -X POST -H 'Content-Type: application/json' -d '{\"a\":1}' https://example.com","notes":"","keywords":["curl","http","api"]},
  {"category":"System","title":"Kill by name","description":"Stop a process","command":"pkill -f name","notes":"-9 as a last resort","keywords":["kill","process"]},
 ],
}
(out/"sample_commands.json").write_text(json.dumps(corpus, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")

store = CommandStore(out/"sample_commands.json")
db = store.load()
cmds = db.commands
(out/"sample_loaded.json").write_text(json.dumps({
    "categories": db.categories,
    "commands": [c.to_dict() for c in cmds],
}, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")

# ---------------------------------------------------------------- search cases
queries = [
 "", "   ", "ffmpeg", "FFMPEG", "merge", "video", "merge video", "video merge",
 '"merge video"', '"merge audio"', "audio mp3", "gif", "gi", "convert gif",
 "git", "git reset", "docker", "dock", "ffmpge", "dokcer", "stahs", "clone",
 "don't", "dont", "it's", "café", "cafe", "résumé", "rsync backup",
 "tag:ffmpeg", "tag:FFMPEG", "tag:git", "tag:git undo", "tag:ffmpge", "tag:nope",
 'tag:"audio files"', "tag:", "TAG:docker", "tag:git tag:stash", "tag:git log",
 "re:^git", "re:ffmpeg.*mp4", r"re:\bdocker\b", "re:GIT", "re:(?i)git",
 "/git/", "/GIT/i", "/^merge/i", "/ffmpeg.*gif/", "/a.b/s", "/^Git$/m", "/ f f m p e g /x",
 "re:(", "re:[", "/home/file", "/home/user/.config/app/settings.json",
 "re:", "re: ", "//", "/foo/I", "/foo/z", "re:^$", "re:\\d+", "re:^Undo",
 "re:docker tag:docker", "re:git tag:git", "/git/ undo",
 "https", "example.com", "-ss", "~/", "*", "a", "ab", "h265", "hevc compress",
 "mp3", "rust docs", "css", "kill process", "network", "ports sudo", "dry run",
 "Destructive!", "line title", "multi", "  git   undo  ", "'git'", '"git undo', "git'",
]
def flags_of(p):
    if p is None: return ""
    f = ""
    if p.flags & re.I: f += "i"
    if p.flags & re.M: f += "m"
    if p.flags & re.S: f += "s"
    if p.flags & re.X: f += "x"
    return f

cases = []
for q in queries:
    pq = S.parse_query(q)
    scored = []
    for i, c in enumerate(cmds):
        sc = S.match_score(c, pq)
        if sc > 0: scored.append((sc, i))
    res = S.search_commands(cmds, q)
    idx = {id(c): i for i, c in enumerate(cmds)}
    order = [idx[id(c)] for c in res]
    score_by = {i: sc for sc, i in scored}
    groups = S.ranked_groups(res, db.categories)
    cases.append({
        "query": q,
        "parsed": {
            "tokens": list(pq.tokens), "tags": list(pq.tags),
            "pattern": pq.pattern.pattern if pq.pattern is not None else None,
            "regex_flags": flags_of(pq.pattern), "empty": pq.empty,
        },
        "results": [{"index": i, "title": cmds[i].title, "score": round(score_by.get(i, 0.0), 4)} for i in order],
        "groups": [[cat, [idx[id(c)] for c in lst]] for cat, lst in groups.items()],
    })
(out/"search_cases.json").write_text(json.dumps(
    {"note": "indexes refer to commands[] of sample_loaded.json. scores rounded to 4 dp; compare with abs tol 1e-3. Empty query returns every command in original order with score 0 (not scored).",
     "cases": cases}, indent=1, ensure_ascii=False)+"\n", encoding="utf-8")

# ---------------------------------------------------------------- fuzzy ratio cases
pairs = [("ffmpge","ffmpeg"),("dokcer","docker"),("stahs","stash"),("git","git"),("abcd","abcd"),
 ("abcd","dcba"),("network","networks"),("commit","comit"),("container","containers"),
 ("kitten","sitting"),("merge","merger"),("audio","audi"),("video","vdeo"),("config","confg"),
 ("rsync","rsynk"),("backup","backpu"),("graph","graf"),("clone","clon"),("","abc"),("abc",""),
 ("café","cafe"),("hevc","hecv"),("compress","compres"),("xyzzy","plugh"),("aaaa","aaaaa"),
 ("abcabc","abc"),("night","nacht"),("reset","rest"),("undo","redo"),("terminal","terminals")]
(out/"fuzzy_cases.json").write_text(json.dumps(
    {"note": "ratio = difflib.SequenceMatcher(None, a, b).ratio(); a is the query word, b the candidate. Compare with abs tol 1e-9.",
     "cases":[{"a":a,"b":b,"ratio":SequenceMatcher(None,a,b).ratio()} for a,b in pairs]}, indent=1, ensure_ascii=False)+"\n", encoding="utf-8")

# ---------------------------------------------------------------- span cases
span_in = [
 ("Merge video and audio","merge"),("Merge video and audio","MERGE video"),("ffmpeg -i in.mp4","ffmpeg mp4"),
 ("aaaa","aa"),("abc abc","b"),("git stash push","git stash"),("Café wifi","café"),("Café wifi","caf"),
 ("a.b a*b","a.b"),("x","y"),("","x"),("hello","re:l+"),("hello","/^h/"),("hello","re:^"),("foo bar foo","/foo/i"),
 ("FOO bar","re:foo"),("FOO bar","/foo/i"),("one two","tag:one"),("one two","one tag:two"),("résumé résumé","résumé"),
]
(out/"span_cases.json").write_text(json.dumps(
    {"note": "spans are [start,end) in CHARACTER (Unicode scalar) indexes; Rust must convert from byte offsets. Spans are merged when overlapping or touching.",
     "cases":[{"text":t,"query":q,"spans":[list(s) for s in S.match_spans(t,q)]} for t,q in span_in]}, indent=1, ensure_ascii=False)+"\n", encoding="utf-8")

# ---------------------------------------------------------------- model cases
raw_entries = [
 {},
 {"title":"  Spaced  ","category":"  my   cat  "},
 {"title":"","category":""},
 {"title":None,"category":None,"description":None,"command":None,"notes":None},
 {"title":42,"command":7,"description":3.5,"notes":0},
 {"kind":"URL","title":"u"},{"kind":" url ","title":"u2"},{"kind":"link","title":"u3"},{"kind":None,"title":"u4"},
 {"title":"k","keywords":["a","A"," b ","","c"]},
 {"title":"k2","keywords":"x, y,,X ,z"},
 {"title":"k3","tags":"t1, t2","keywords":["t2","k1"]},
 {"title":"k4","tags":["T","t"],"keywords":None},
 {"title":"k5","keywords":[1,2,"1"]},
 {"title":"k6","keywords":{"a":1}},
 {"title":"e","zzz":1,"aaa":[1,2],"nested":{"b":2,"a":1}},
 {"title":"e2","kind":"command"},
 {"title":"multi","command":"line1\nline2\n","notes":"  keep spaces  "},
 {"title":"uni","description":"日本語 ünïcödé 🙂","command":"echo \"q\" 'a'"},
]
mcases=[]
for r in raw_entries:
    c = Command.from_dict(r)
    mcases.append({"input": r, "output": c.to_dict()})
(out/"model_cases.json").write_text(json.dumps(
    {"note": "output = Command.from_dict(input).to_dict(). Key ORDER of output matters for byte-exact saves. Python bool/str() quirks are intentionally excluded.",
     "cases": mcases}, indent=1, ensure_ascii=False)+"\n", encoding="utf-8")

# ---------------------------------------------------------------- load/save cases
dbs = [
 ("empty_commands", {"commands": []}),
 ("backfill_categories", {"commands":[{"title":"a","category":"Zed"},{"title":"b","category":"alpha"},{"title":"c","category":"ZED"},{"title":"d"}]}),
 ("registry_order_kept", {"categories":["B","A"],"commands":[{"title":"x","category":"a"},{"title":"y","category":"b"}]}),
 ("case_variants_fold", {"categories":["Git","git","  GIT "],"commands":[{"title":"x","category":"GIT"}]}),
 ("uncategorized_appended", {"categories":["One"],"commands":[]}),
 ("uncategorized_case_kept", {"categories":["uncategorized","One"],"commands":[{"title":"x"}]}),
 ("blank_category_names_dropped", {"categories":["", "   ", "Ok"],"commands":[]}),
 ("unicode_roundtrip", {"categories":["日本"],"commands":[{"title":"é","category":"日本","command":"echo ü"}]}),
 ("extra_keys_preserved", {"commands":[{"title":"x","category":"C","zeta":1,"alpha":{"b":1,"a":2}}]}),
 ("err_top_level_list", [1,2]),
 ("err_commands_missing", {"categories":[]}),
 ("err_commands_not_list", {"commands":{}}),
 ("err_categories_not_list", {"commands":[],"categories":"x"}),
 ("err_category_not_string", {"commands":[],"categories":["ok",5]}),
 ("err_entry_not_object", {"commands":[{"title":"ok"},"nope"]}),
]
lcases=[]
for name, data in dbs:
    with tempfile.TemporaryDirectory() as d:
        p = Path(d)/"c.json"
        p.write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
        st = CommandStore(p)
        try:
            ldb = st.load()
        except StorageError as e:
            lcases.append({"name":name,"input":data,"error":True})
            continue
        st.save(ldb)
        lcases.append({"name":name,"input":data,"error":False,
                       "categories":ldb.categories,"saved_text":p.read_text(encoding="utf-8")})
# invalid json text case
lcases.append({"name":"err_invalid_json_text","input_text":"{not json","error":True})
(out/"load_cases.json").write_text(json.dumps(
    {"note": "For error:false cases: load(input) must yield `categories` and save() must write EXACTLY `saved_text`. For error:true cases load() must return an error and must not modify the file.",
     "cases": lcases}, indent=1, ensure_ascii=False)+"\n", encoding="utf-8")
print("ok", len(cases), "search cases;", len(cmds), "commands")

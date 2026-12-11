"""Validate translations and shell syntax without running recipe examples."""
import json, re, subprocess
from pathlib import Path

def unique(pairs):
    assert len(pairs)==len(dict(pairs)), "Duplicate JSON key"
    return dict(pairs)

def read(path):
    return json.loads(path.read_text(),object_pairs_hook=unique)

base=read(Path("locales/en.json"))
for path in Path("locales").glob("*.json"):
    strings=read(path)
    assert strings.keys() <= base.keys(), path
    if path.stem=="it":
        assert strings.keys()==base.keys(), path
    if "yes" in strings:
        assert re.fullmatch("[a-z]",strings["yes"]), path
    assert all(isinstance(v,str) and v.strip() and "\x1b" not in v for v in strings.values()),path

ids={r["id"] for r in read(Path("recipes/en.json"))["recipes"]}
for path in Path("recipes").glob("*.json"):
    catalog=read(path)
    available=set()
    for r in catalog["recipes"]:
        for key in "id area title keywords usage example note context".split():
            assert isinstance(r[key], str) and r[key].strip(), (path,key)
        assert r["id"] in ids and r["id"] not in available,path
        available.add(r["id"])
        if r["context"]=="Bash":
            subprocess.run(["bash","-n"],input=r["example"],text=True,check=True)
    if path.stem in ("en","it"):
        assert available==ids
print(f"Validated {len(ids)} recipes and locale files")

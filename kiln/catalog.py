import json
import re
from urllib.parse import quote
from urllib.request import urlopen

from kiln import stack
from kiln.fit import GIB
from kiln.runtime import local_name
from kiln.stack import Error

PART = r"[A-Za-z0-9][A-Za-z0-9_.-]{0,110}"
HUB = "https://huggingface.co"


def fetch(url):
    with urlopen(url, timeout=12) as response:
        data = response.read(4194305)
    if len(data) > 4194304:
        raise Error("Catalog response too large")
    return data.decode()


def valid(name, pattern=PART):
    return local_name(name) and re.fullmatch(pattern, name)


def search(source, term):
    if not re.fullmatch(r"[a-zA-Z0-9_ ./+-]{0,90}", term):
        raise Error("Use a model or repository name")
    query = quote(term, safe="")
    if source == "ollama":
        html = fetch("https://ollama.com/search?q=" + query)
        names = re.findall(r'href="/library/(' + PART + ')"', html)
    elif source == "hf":
        rows = json.loads(fetch(HUB + "/api/models?filter=gguf&limit=50&search=" + query))
        names = [r["id"] for r in rows if not r.get("gated") and valid(r["id"], PART + "/" + PART)]
    else:
        raise Error("Unknown catalog")
    return list(dict.fromkeys(n for n in names if local_name(n)))[:100]


def variants(source, name):
    if source == "ollama" and valid(name):
        html = fetch("https://ollama.com/library/" + name + "/tags")
        tags = re.findall(r'href="/library/' + re.escape(name) + ':(' + PART + ')"', html)
        return list(dict.fromkeys(t for t in tags if local_name(name + ":" + t)))
    if source == "hf" and valid(name, PART + "/" + PART):
        data = json.loads(fetch(HUB + "/api/models/" + name + "?blobs=true"))
        return [s["rfilename"] for s in data["siblings"] if valid(s["rfilename"])
                and s["rfilename"].lower().endswith(".gguf")
                and not re.search(r"mmproj|-\d+-of-\d+", s["rfilename"], re.I)]
    raise Error("Invalid model name")


def remote(source, name, tag):
    if tag not in variants(source, name):
        raise Error("Variant unavailable. Refresh the catalog.")
    hub = source == "hf"
    base = HUB + "/v2/" if hub else "https://registry.ollama.ai/v2/library/"
    ref = ("hf.co/" if hub else "") + name + ":" + tag
    layers = json.loads(fetch(base + name + "/manifests/" + tag))["layers"]
    if not local_name(ref) or not any(layer["mediaType"] == "application/vnd.ollama.image.model" for layer in layers):
        raise Error("No local weights in this variant")
    return dict(model=ref, size=sum(int(layer["size"]) for layer in layers) / GIB,
                files=[layer["digest"] for layer in layers])


STRATA_CATALOG = """
import json
from strata_cli.launch.catalog import Catalog
c = Catalog(root="/data/install")
print(json.dumps([dict(family=r.family, title=r.family_title, variant=r.model,
    model=c.model_name_of(r.family, r.model), size=r.download_gb,
    disk=0 if r.installed else r.disk_need_gb or r.download_gb,
    weights=r.memory_gb or r.fit_gb, kv=c.kv_gb(1024, family=r.family)*1e9/1024,
    contexts=c.contexts_for(r.family, r.model))
    for r in c.rows() if r.offered and not r.custom]))
"""


def strata(container):
    raw = stack.output("docker", "exec", "-w", "/opt/strata/terminal", container,
                       "./python/bin/python3", "-B", "-c", STRATA_CATALOG, timeout=30)
    return [dict(row, size=row["size"] * 1e9 / GIB, disk=row["disk"] * 1e9 / GIB,
                 weights=row["weights"] * 1e9 / GIB)
            for row in json.loads(raw) if valid(row["family"]) and valid(row["variant"]) and local_name(row["model"])]

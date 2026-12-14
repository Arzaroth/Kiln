import json
import re
from urllib.parse import quote
from urllib.request import urlopen

from kiln import stack
from kiln.fit import GIB, dimensions
from kiln.runtime import local_name
from kiln.stack import Error

PART = r"[A-Za-z0-9][A-Za-z0-9_.-]{0,110}"
HUB = "https://huggingface.co"


def fetch(url):
    try:
        with urlopen(url, timeout=12) as response:
            data = response.read(4194305)
    except OSError as exc:
        raise Error("Catalog request failed. Check connectivity and public access to the variant.") from exc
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


def metadata(name, tag, digest, hub):
    try:
        if hub:
            data = json.loads(fetch(HUB + "/" + name + "/resolve/main/config.json"))
            conf = data.get("text_config", data)
            fields = {
                "block_count": conf.get("num_hidden_layers"),
                "attention.head_count": conf.get("num_attention_heads"),
                "attention.head_count_kv": conf.get("num_key_value_heads"),
                "embedding_length": conf.get("hidden_size"),
                "attention.key_length": conf.get("head_dim"),
                "attention.value_length": conf.get("head_dim"),
                "context_length": conf.get("max_position_embeddings")
            }
            return dimensions(lambda key: int(fields[key] or 0))
        if not re.fullmatch("sha256:[0-9a-f]{64}", digest):
            return {}
        page = fetch("https://ollama.com/library/" + name + ":" + tag + "/blobs/" + digest[7:19])
        fields = dict(re.findall(r">([\w.-]+)</div>\s*<div [^>]+>\s*([\w.-]+)</div>", page))
        prefix = fields.get("general.architecture", "") + "."
        return dict(dimensions(lambda key: int(fields.get(prefix + key, 0))), quant=fields.get("general.file_type"))
    except (OSError, ValueError, TypeError, AttributeError, Error):
        return {}


def remote(source, name, tag):
    if tag not in variants(source, name):
        raise Error("Variant unavailable. Refresh the catalog.")
    hub = source == "hf"
    base = HUB + "/v2/" if hub else "https://registry.ollama.ai/v2/library/"
    ref = ("hf.co/" if hub else "") + name + ":" + tag
    layers = json.loads(fetch(base + name + "/manifests/" + tag))["layers"]
    model = next((layer for layer in layers if layer["mediaType"] == "application/vnd.ollama.image.model"), None)
    if not local_name(ref) or not model:
        raise Error("No local weights in this variant")
    return dict(model=ref, size=sum(int(layer["size"]) for layer in layers) / GIB,
                files=[layer["digest"] for layer in layers], **metadata(name, tag, model["digest"], hub))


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

import fcntl
import hashlib
import json
from pathlib import Path
import re
import signal

from kiln import catalog, config, fit, reconfigure, runtime, stack, transfer
from kiln.stack import Error


def inputs(data, current):
    name = data["runtime"]
    spec = runtime.endpoints(current).get(name)
    if not spec or spec["kind"] not in ("strata", "ollama"):
        raise Error("Choose a running Ollama or Strata runtime")
    return spec, current.get(name, {}).get("id")


def browse(data, operation, current):
    if operation == "engines":
        return [name for name, spec in runtime.endpoints(current).items() if spec["kind"] in ("ollama", "strata")]
    spec, container = inputs(data, current)
    if spec["kind"] == "strata":
        rows = catalog.strata(container)
        if operation == "search":
            return list(dict.fromkeys(r["family"] + " · " + r["title"] for r in rows
                        if data["query"].lower() in (r["family"] + " " + r["title"]).lower()))
        return [r["variant"] for r in rows if r["family"] == data["name"].split(" · ")[0]]
    if operation == "search":
        return catalog.search(data["source"], data["query"])
    return catalog.variants(data["source"], data["name"])


def local(data, spec):
    path = Path(data["path"]).expanduser()
    model = data["name"]
    if not path.is_absolute() or not path.is_file() or not catalog.valid(model, catalog.PART + "(?::" + catalog.PART + ")?"):
        raise Error("Enter an absolute file path and a local name such as demo:latest")
    stat = path.stat()
    item = dict(model=model if ":" in model else model + ":latest",
                stamp=[stat.st_dev, stat.st_ino, stat.st_size, stat.st_mtime_ns, stat.st_ctime_ns])
    if data["source"] == "gguf":
        return dict(item, size=stat.st_size / fit.GIB, **fit.gguf_metadata(path))
    if data["source"] != "file" or "container" not in spec or stat.st_size > 1048576:
        raise Error("Modelfiles require Compose Ollama and a file under 1 MiB")
    text = path.read_text()
    bases = re.findall(r"^\s*FROM[ \t]+(\S+)", text, re.I | re.M)
    if len(bases) != 1 or re.search(r"^\s*ADAPTER\s", text, re.I | re.M):
        raise Error("Use one installed FROM tag and no adapter paths")
    base = bases[0] if ":" in bases[0] else bases[0] + ":latest"
    installed = runtime.discover("ollama", spec, stack.services())
    match = next((r for r in installed if r["model"] == base), None)
    if not match:
        raise Error("Install the Modelfile base tag first")
    return dict(item, size=0, weights=(match.get("size") or 0) / fit.GIB, base=base)


def plan(data, current):
    spec, container = inputs(data, current)
    source = data["source"]
    context = int(data["context"])
    if context not in (2048, 4096, 8192, 16384, 32768, 65536, 131072, 262144):
        raise Error("Unsupported context length")
    folder = config() / "stack"
    edits = {}
    if spec["kind"] == "strata":
        family = data["name"].split(" · ")[0]
        item = next((r for r in catalog.strata(container)
                     if r["family"] == family and r["variant"] == data["variant"]), None)
        if not item:
            raise Error("Strata no longer offers this variant")
        if context not in item["contexts"]:
            choices = ", ".join(f"{n // 1024}K" for n in item["contexts"] if n <= 262144 and not n & (n - 1))
            raise Error("Choose a supported Strata context: " + choices)
        original = (folder / "compose.yaml").read_text()
        changed = reconfigure.select(original, family, item["variant"], context)
        edits["strata"] = (original, changed, item["model"], container)
    elif source in ("ollama", "hf"):
        item = catalog.remote(source, data["name"], data["variant"])
    else:
        item = local(data, spec)
    model = item["model"]
    alias = ""
    if data.get("webui"):
        if not container:
            raise Error("WebUI routes require a Compose runtime")
        alias = "kiln-" + re.sub(r"[^a-z0-9.-]", "-", model.lower())
        original = (folder / "litellm.yaml").read_text()
        changed = reconfigure.add_route(original, alias, spec["kind"], model)
        edits["litellm"] = (original, changed, alias, spec["container"])
    if edits:
        stack.manifest(folder)
    details = fit.estimate(item, context, fit.capacity(spec["kind"], container))
    fingerprint = json.dumps([data, spec, container, item, edits], sort_keys=True)
    summary = dict(details, model=model, alias=alias, base=item.get("base", ""),
                   token=hashlib.sha256(fingerprint.encode()).hexdigest())
    return summary, spec, edits


def install(data, token, current):
    summary, spec, edits = plan(data, current)
    if token != summary["token"] or inputs(data, current) != inputs(data, stack.services()):
        raise Error("Selection or deployment changed. Review it again.")
    if summary["verdict"] == "diskLow":
        raise Error("Not enough disk space for this variant")
    model = summary["model"]
    transfer.report("processing")
    if spec["kind"] == "ollama":
        if data["source"] == "gguf":
            transfer.import_gguf(spec, model, Path(data["path"]).expanduser())
        elif data["source"] == "file":
            runtime.manage("create", "ollama/" + model, Path(data["path"]).expanduser())
        else:
            transfer.stream(spec, "/api/pull", {"model": model, "stream": True})
    for name, change in edits.items():
        try:
            reconfigure.apply(name, *change)
        except (Error, KeyboardInterrupt) as exc:
            if name == "litellm":
                raise Error("Model installed. WebUI setup did not finish. Check LiteLLM and its routes.") from exc
            raise
    transfer.report("complete")


def run(operation, data):
    if operation != "install":
        current = stack.services()
        result = plan(data, current)[0] if operation == "preview" else browse(data, operation, current)
        print(json.dumps(result))
        return
    token = data.pop("token")
    config().mkdir(parents=True, mode=0o700, exist_ok=True)
    with (config() / "install.lock").open("a") as lock:
        try:
            fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise Error("Another Kiln installation is in progress") from exc
        previous = signal.signal(signal.SIGTERM, signal.default_int_handler)
        try:
            install(data, token, stack.services())
        except KeyboardInterrupt as exc:
            raise Error("Installation canceled") from exc
        finally:
            signal.signal(signal.SIGTERM, previous)

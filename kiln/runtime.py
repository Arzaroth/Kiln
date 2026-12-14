import json
import os
from pathlib import Path
import re
import subprocess
import sys

from kiln import config
from kiln.stack import Error, output, routes, services

WIRE = Path(__file__).resolve().parents[1] / "crates/kiln-core/helpers/wire.py"
MODEL = re.compile(r"[a-zA-Z0-9][a-zA-Z0-9_./:+-]{0,199}")


def profiles():
    path = config() / "profiles.json"
    return json.loads(path.read_text()) if path.exists() else {}


def endpoints(current):
    result = {}
    if current.get("litellm", {}).get("running"):
        for name in ("ollama", "strata"):
            if current.get(name, {}).get("running"):
                result[name] = dict(kind=name, container=current["litellm"]["id"])
    path = config() / "endpoints.json"
    if path.exists():
        for name, spec in json.loads(path.read_text()).items():
            if (not re.fullmatch("[a-z][a-z0-9-]{0,30}", name) or name in ("ollama", "strata", "service", "omarchy")
                    or spec["kind"] not in ("ollama", "llama.cpp", "lmstudio", "openai")
                    or not 1 <= int(spec["port"]) <= 65535):
                raise Error("Invalid endpoint in endpoints.json")
            result[name] = dict(kind=spec["kind"], port=int(spec["port"]),
                                key_env=spec.get("key_env"), context=spec.get("context"))
    return result


def transport(spec, path, *options):
    if "container" in spec:
        cmd = ["docker", "exec", "-i", spec["container"], "python", "-c",
               WIRE.read_text(), spec["kind"], path]
        env = None
    else:
        cmd = [sys.executable, "-I", str(WIRE), str(spec["port"]), path]
        env = {"KILN_UPSTREAM_KEY": os.getenv(spec.get("key_env") or "", "")}
    return subprocess.Popen([*cmd, *options], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                            stderr=subprocess.DEVNULL, env=env)


def query(spec, path, data=None, timeout=10):
    with transport(spec, path) as proc:
        try:
            raw = proc.communicate(json.dumps(data).encode() if data else b"", timeout=timeout)[0]
        except subprocess.TimeoutExpired as exc:
            proc.kill()
            raise Error("Runtime timed out") from exc
    status, _, body = raw.partition(b"\n")
    if status == b"409" and spec.get("kind") == "strata":
        raise Error("Strata is busy. Retry when outstanding requests finish.")
    if proc.returncode or status != b"200" or len(body) > 4_194_304:
        raise Error("Runtime API unavailable")
    return json.loads(body or b"{}")


def local_name(name):
    return (isinstance(name, str) and MODEL.fullmatch(name) and ".." not in name
            and not name.lower().endswith((":cloud", "-cloud")))


def discover(name, spec, current):
    kind = spec["kind"]
    if kind == "strata":
        raw = output("docker", "exec", current[name]["id"], "strata", "status", "--json")
        data = json.loads(raw)["snapshot"]["model"]
        entries = [dict(id=data["id"], loaded=data["loaded"], context=data["context"])]
    elif kind == "ollama":
        active = {item["name"]: item for item in query(spec, "/api/ps")["models"]}
        entries = []
        for model in query(spec, "/api/tags")["models"]:
            if model.get("remote_host") or model.get("remote_model"):
                continue
            tag = model["name"]
            live = active.get(tag, {})
            entries.append(dict(id=tag, loaded=tag in active, context=live.get("context_length"),
                                vram=live.get("size_vram"), size=model.get("size"),
                                quant=model.get("details", {}).get("quantization_level")))
    else:
        entries = [dict(id=m["id"], loaded=None, context=spec.get("context"))
                   for m in query(spec, "/v1/models")["data"]]
    result = []
    presets = profiles()
    for item in entries:
        model = item["id"]
        if not local_name(model):
            continue
        actions = ["opencode", "pi"]
        if kind in ("ollama", "strata") and isinstance(item["loaded"], bool):
            actions.append("unload" if item["loaded"] else "load")
        if kind == "ollama":
            actions.append("remove")
        identity = name + "/" + model
        preset = presets.get(identity, {})
        item["context"] = item.get("context") or preset.get("context")
        result.append(dict(item, id=identity, model=model, runtime=name, label=preset.get("label"),
                           vram_gib=preset.get("vram_gib"), ram_gib=preset.get("ram_gib"),
                           kind=kind, actions=actions))
    return result


def inventory():
    current = services()
    configured = endpoints(current)
    rows = []
    errors = [name for name in ("ollama", "strata") if current.get(name, {}).get("running") and name not in configured]
    for name, spec in configured.items():
        try:
            rows.extend(discover(name, spec, current))
        except (Error, ValueError, KeyError, TypeError, OSError):
            errors.append(name)
    loaded = {r["runtime"] for r in rows if r["loaded"]}
    for row in rows:
        row["contention"] = bool(loaded - {row["runtime"]})
    return dict(models=rows, services=current, errors=errors, routes=routes())


def target(identity, action):
    source, _, model = identity.partition("/")
    current = services()
    spec = endpoints(current).get(source)
    if not spec or not local_name(model):
        raise Error("Unknown runtime or model")
    if action in ("pull", "create") and spec["kind"] == "ollama":
        return spec, {"model": model}
    for item in discover(source, spec, current):
        if item["id"] == identity and action in item["actions"]:
            return spec, item
    raise Error("Model unavailable or action no longer allowed")


def manage(action, identity, modelfile=None, quantize=None):
    spec, item = target(identity, action)
    model = item["model"]
    if spec["kind"] == "strata":
        if action not in ("load", "unload"):
            raise Error("Strata only supports loading and unloading its configured model")
        reply = query(spec, "/v1/" + action, {"model": model}, timeout=600)
        expected = action == "load"
        if not isinstance(reply, dict) or reply.get("model") != model or reply.get("loaded") is not expected:
            raise Error("Strata did not confirm the requested model state")
    elif action == "create":
        if not modelfile:
            filename = profiles().get(identity, {}).get("modelfile", "")
            if re.fullmatch(r"Modelfile[.a-zA-Z0-9_-]*", filename):
                modelfile = config() / "models" / filename
        if "container" not in spec or not modelfile:
            raise Error("Creation requires a Compose Ollama service and a Modelfile")
        create = """set -eu
file=$(mktemp)
trap 'rm -f "$file"' EXIT
cat > "$file"
ollama create "$@" -f "$file"
"""
        argv = ["docker", "exec", "-i", services()["ollama"]["id"], "sh", "-c", create, "kiln", model]
        if quantize:
            argv += ["--quantize", quantize]
        output(*argv, data=Path(modelfile).read_bytes(), timeout=3600)
    elif action == "remove":
        query(spec, "/api/delete", {"model": model})
    elif action == "pull":
        query(spec, "/api/pull", {"model": model, "stream": False}, timeout=7200)
    else:
        query(spec, "/api/generate", {"model": model, "keep_alive": "10m" if action == "load" else 0,
                                      "stream": False}, timeout=600)

import json
import os
import tempfile
import time
from pathlib import Path

import yaml

from kiln import config, runtime, stack
from kiln.stack import Error
from kiln.transfer import report


def select(text, family, variant, context):
    def child(node, key):
        return next((v for k, v in node.value if k.value == key), None) if isinstance(node, yaml.MappingNode) else None

    env = child(child(child(yaml.compose(text), "services"), "strata"), "environment")
    values = {"MODEL": variant, "FAMILY": family, "CONTEXT": str(context)}
    edits = []
    for key, value in values.items():
        node = child(env, key)
        if not isinstance(node, yaml.ScalarNode) or node.style in ("|", ">"):
            raise Error("Strata requires explicit FAMILY, MODEL and CONTEXT settings")
        edits.append((node.start_mark.index, node.end_mark.index, json.dumps(value)))
    before = yaml.safe_load(text)
    settings = before["services"]["strata"]["environment"]
    if settings.get("MODEL_PATH") or settings.get("GGUF_DIR"):
        raise Error("Cannot replace a mounted Strata model")
    settings.update(values)
    for start, end, new in sorted(edits, reverse=True):
        text = text[:start] + new + text[end:]
    if yaml.safe_load(text) != before:
        raise Error("Cannot safely change shared Compose settings")
    return text


def add_route(text, alias, engine, model):
    data = yaml.safe_load(text)
    if any(entry["model_name"] == alias for entry in data["model_list"]):
        raise Error("WebUI alias already exists")
    params = dict(model="ollama_chat/" + model, api_base="http://ollama:11434")
    if engine == "strata":
        params = dict(model="openai/" + model, api_base="http://strata:8080/v1",
                      api_key="os.environ/STRATA_API_KEY")
    entry = dict(model_name=alias, litellm_params=params)
    seq = next(v for k, v in yaml.compose(text).value if k.value == "model_list")
    if not isinstance(seq, yaml.SequenceNode) or seq.flow_style:
        raise Error("Expected a block list of LiteLLM routes")
    at = seq.start_mark.index
    result = text[:at] + "- " + json.dumps(entry) + "\n" + " " * seq.start_mark.column + text[at:]
    data["model_list"].insert(0, entry)
    if yaml.safe_load(result) != data:
        raise Error("Cannot safely add a LiteLLM route")
    return result


def write(path, text):
    with tempfile.TemporaryDirectory(dir=path.parent) as temp:
        file = Path(temp) / path.name
        file.touch(mode=0o600)
        file.write_text(text)
        os.replace(file, path)


CHECK_ROUTE = """
import http.client,json,os,sys
c=http.client.HTTPConnection("127.0.0.1",4000,timeout=4)
c.request("GET","/v1/models",headers={"Authorization":"Bearer "+os.environ["LITELLM_MASTER_KEY"]})
sys.exit(0 if any(x["id"]==sys.argv[1] for x in json.load(c.getresponse())["data"]) else 1)
"""


def ready(name, target):
    current = stack.services()
    service = current[name]
    if not service["running"] or service["health"] == "unhealthy":
        raise Error("Service failed its startup check")
    try:
        if name == "litellm":
            stack.output("docker", "exec", service["id"], "python", "-c", CHECK_ROUTE, target)
            return True
        spec = runtime.endpoints(current)["strata"]
        return runtime.query(spec, "/v1/status").get("model") == target
    except (Error, KeyError):
        return False


def apply(name, original, changed, target, identity):
    folder = config() / "stack"
    path = folder / ("compose.yaml" if name == "strata" else "litellm.yaml")
    if path.read_text() != original or path.is_symlink() or stack.services()[name]["id"] != identity:
        raise Error("Deployment changed. Review it again.")

    def deploy():
        stack.compose(folder, "up", "-d", "--no-deps", "--force-recreate", "--pull", "never", name, timeout=300)

    report("replacing" if name == "strata" else "routing")
    write(path.with_suffix(".yaml.kiln-backup"), original)
    try:
        write(path, changed)
        deploy()
        for _ in range(3600 if name == "strata" else 60):
            if ready(name, target):
                return
            time.sleep(2)
        raise Error("Service did not become ready")
    except (Exception, KeyboardInterrupt):
        try:
            report("restoring")
        except BrokenPipeError:
            pass
        if path.read_text() != changed:
            raise Error("Configuration changed during setup. Inspect the Kiln backup.")
        write(path, original)
        deploy()
        raise

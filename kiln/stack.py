import json
import os
from pathlib import Path
import re
import secrets
import shutil
import subprocess
import tempfile

import yaml

from kiln import config


SERVICES = ("ollama", "strata", "litellm", "open-webui")
FILES = ("compose.yaml", "litellm.yaml", ".env", ".env.example")


class Error(Exception):
    pass


def output(*args, timeout=12, data=None):
    try:
        return subprocess.run(args, input=data, capture_output=True, check=True,
                              timeout=timeout).stdout.decode()
    except (OSError, subprocess.SubprocessError) as exc:
        raise Error(f"{args[0]} {args[1]} failed or timed out") from exc


def compose(directory, *args, timeout=15):
    return output("docker", "compose", "--project-directory", str(directory),
                  "-f", str(directory / "compose.yaml"), "--profile", "*", *args, timeout=timeout)


def manifest(directory):
    data = json.loads(compose(directory, "config", "--format", "json"))
    for service in data["services"].values():
        for volume in service.get("volumes", []):
            if volume["type"] == "bind":
                source = Path(volume["source"])
                if source.parent != directory or source.name != "litellm.yaml":
                    raise Error("Unexpected bind mount in deployment")
                volume["source"] = source.name
    return data


def initialize():
    target = config() / "stack"
    config().mkdir(parents=True, mode=0o700, exist_ok=True)
    if target.exists():
        raise Error("A Kiln deployment already exists")
    with tempfile.TemporaryDirectory(dir=config()) as temp:
        stage = Path(temp)
        for template in (Path(__file__).resolve().parents[1] / "crates/kiln-core/templates").glob("*.yaml"):
            shutil.copyfile(template, stage / template.name)
        env = stage / ".env"
        env.touch(mode=0o600)
        env.write_text(f"LITELLM_MASTER_KEY=sk-{secrets.token_hex(32)}\nSTRATA_API_KEY={secrets.token_hex(32)}\n")
        stage.rename(target)
    return target


def adopt(directory):
    source = directory.resolve(strict=True)
    target = config() / "stack"
    if target.exists():
        raise Error("A Kiln deployment already exists")
    original = manifest(source)
    if not set(original["services"]) <= set(SERVICES):
        raise Error("Unexpected service in Compose project")
    config().mkdir(mode=0o700, parents=True, exist_ok=True)
    files = [source / name for name in FILES if (source / name).is_file()]
    with tempfile.TemporaryDirectory(dir=config()) as temp:
        stage = Path(temp)
        for path in files:
            if path.is_symlink():
                raise Error("Expected ordinary deployment files")
            os.link(path, stage / path.name)
        if manifest(stage) != original:
            raise Error("Moving the deployment would change the Compose configuration")
        stage.rename(target)
    moved = []
    try:
        for path in files:
            with tempfile.TemporaryDirectory(dir=source) as temp:
                link = Path(temp) / path.name
                link.symlink_to(target / path.name)
                link.replace(path)
                moved.append(path)
        if manifest(source) != original:
            raise Error("Original Compose commands would change")
    except BaseException:
        for path in moved:
            (target / path.name).replace(path)
        for path in files:
            (target / path.name).unlink(missing_ok=True)
        target.rmdir()
        raise
    return target


def routes():
    path = config() / "stack/litellm.yaml"
    if not path.exists():
        return []
    data = yaml.safe_load(path.read_text())
    settings = data.get("router_settings", {})
    fallback = {}
    for entry in settings.get("fallbacks", []):
        fallback.update(entry)
    result = []
    for item in data["model_list"]:
        name = item["model_name"]
        if item.get("model_info", {}).get("hidden"):
            continue
        model = item["litellm_params"]["model"]
        result.append(dict(name=name, model=model, fallbacks=fallback.get(name, [])))
    return result


def services():
    directory = config() / "stack"
    if not directory.exists():
        return {}
    result = {}
    for line in compose(directory, "ps", "-a", "--format", "json").splitlines():
        item = json.loads(line)
        name = item["Service"]
        if name not in SERVICES or not re.fullmatch("[a-f0-9]{12,64}", item["ID"]):
            continue
        running = item["State"] == "running"
        row = dict(id=item["ID"], running=running, image=item.get("Image", ""), health=item["Health"] or item["State"])
        for port in item.get("Publishers") or []:
            if name == "open-webui" and port["TargetPort"] == 8080 and port["PublishedPort"]:
                host = port["URL"]
                if host in ("0.0.0.0", "::", ""):
                    host = "127.0.0.1"
                row["url"] = f"http://{host}:{int(port['PublishedPort'])}"
        result[name] = row
    return result


def control(action, name, current):
    if name not in current or action not in ("start", "stop"):
        raise Error("Unknown service or action")
    output("docker", action, current[name]["id"], timeout=150)


def switch(name, current):
    other = "ollama" if name == "strata" else "strata"
    if name not in current:
        raise Error("Target is not deployed")
    paused = current.get(other, {}).get("running")
    if paused:
        control("stop", other, current)
    if not current[name]["running"]:
        try:
            control("start", name, current)
        except Error:
            if paused:
                control("start", other, current)
            raise


def gaming(mode, current):
    path = config() / "paused.json"
    if mode == "on":
        if path.exists():
            raise Error("Gaming mode is already active")
        paused = {}
        for name in ("strata", "ollama"):
            if current.get(name, {}).get("running"):
                paused[name] = current[name]["id"]
                path.write_text(json.dumps(paused))
                control("stop", name, current)
    elif path.exists():
        for name, identity in json.loads(path.read_text()).items():
            if current.get(name, {}).get("id") == identity and not current[name]["running"]:
                control("start", name, current)
        path.unlink()

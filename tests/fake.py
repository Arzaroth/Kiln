#!/usr/bin/env python3
import hashlib
import json
import os
import re
from pathlib import Path
import sys
import time

if not __debug__:
    raise RuntimeError("Tests require Python assertions")

home = Path(os.environ["HOME"])
cmd = Path(sys.argv[0]).name
args = sys.argv[1:]
mode = os.environ.get("MODE", "")
ids = {name: str(digit) * 12 for digit, name in enumerate(("ollama", "strata", "litellm", "open-webui"), 1)}
with (home / "calls").open("a") as log:
    print(cmd, *[x for x in args if "\n" not in x], file=log)


def emit(value):
    print(json.dumps(value))


def session(options):
    from urllib.request import build_opener, ProxyHandler, Request
    from urllib.parse import urlsplit
    from urllib.error import HTTPError
    url = options.get("baseURL") or options["baseUrl"]

    assert urlsplit(url).hostname == "127.0.0.1"
    if mode == "key":
        assert "KILN_KEY" not in os.environ
        return
    opener = build_opener(ProxyHandler({}))

    def post(path="/chat/completions", model="selected", token=options["apiKey"], stream=False):
        data = json.dumps(dict(model=model, stream=stream)).encode()
        request = Request(url + path, data=data, headers={"Authorization": "Bearer " + token})
        try:
            with opener.open(request, timeout=5) as response:
                assert response.headers["Content-Type"] == ("text/event-stream" if stream else "application/json")
                if stream:
                    assert response.read().splitlines() == [b'data: demo:latest', b'', b'data: second', b'', b'data: [DONE]', b'']
                else:
                    assert json.load(response)["model"] == "demo:latest"
                return response.status
        except HTTPError as e:
            return e.code
    assert post("/models") == 404
    assert post(model="other") == 400
    assert post(token="other") == 401
    assert post() == (502 if mode == "busy" else 200)
    if not mode:
        assert post(stream=True) == 200


def image_command():
    folder = home / ".config/kiln/stack"
    containers = home / "containers"
    current = json.loads(containers.read_text())
    source = (folder / "compose.yaml").read_text()
    versions = dict(re.findall(r"^  ([a-z-]+):\n    image: (.*)$", source, re.M))

    def digest(image):
        return "sha256:" + hashlib.sha256(image.encode()).hexdigest()

    if args[0] == "compose":
        assert args[:7] == ["compose", "--project-directory", str(folder), "-f", str(folder / "compose.yaml"),
                           "--profile", "*"]
    tags = home / "tags"
    local = json.loads(tags.read_text())
    if args[:2] == ["image", "pull"]:
        assert len(args) == 4 and args[2] == "--quiet"
        if mode == "pull-failed" or (mode == "strata-pull-failed" and "/strata:" in args[3]):
            sys.exit(1)
        local[args[3]] = digest(args[3])
        if mode == "retag-during-pull":
            local[versions["ollama"]] = digest("different")
        tags.write_text(json.dumps(local))
        if mode == "stopped-during-pull":
            current["ollama"]["State"] = "exited"
            containers.write_text(json.dumps(current))
        if mode == "replaced":
            current["ollama"]["ID"] = "e" * 12
            containers.write_text(json.dumps(current))
    elif args[0] == "image":
        assert args[1:4] == ["inspect", "--format", "{{.Id}}"]
        if mode == "bad-id":
            print("invalid")
        else:
            print(digest("different") if mode == "retagged" else local[args[4]])
    elif args[:2] == ["container", "start"]:
        assert len(args) == 3
        target = next(item for item in current.values() if item["ID"] == args[2])
        assert target["State"] == "created"
        target["State"] = "running"
        target["Health"] = "unhealthy" if mode == "unhealthy" else "healthy"
        containers.write_text(json.dumps(current))
    elif args[0] == "container":
        assert args[1:4] == ["inspect", "--format", "{{.Image}}"]
        print(next(item["ImageID"] for item in current.values() if item["ID"] == args[4]))
    elif "config" in args:
        if mode == "drift" and "ollama/ollama:0.41.0" in source:
            versions["strata"] = "other"
        emit({"name": "kiln", "services": {k: {"image": v} for k, v in versions.items()}})
    elif "ps" in args:
        if (home / "inspect-once").exists():
            (home / "inspect-once").unlink()
            sys.exit(1)
        for item in current.values():
            if mode == "offline":
                item["Image"] = "custom"
            if mode == "stopped":
                item["State"] = "exited"
            emit(item)
    else:
        assert args[7:-1] == ["up", "--no-start", "--no-deps", "--no-build", "--force-recreate", "--pull", "never"]
        name = args[-1]
        if mode.startswith("inspect-"):
            (home / "inspect-once").touch()
        if mode in ["start-failed", "inspect-missing"]:
            current.pop(name)
            containers.write_text(json.dumps(current))
            sys.exit(1)
        if mode == "inspect-old":
            sys.exit(1)
        if mode == "retag-at-create":
            local[versions[name]] = digest("unexpected")
            tags.write_text(json.dumps(local))
        current[name] = dict(Service=name, ID=digest(versions[name])[-12:], Image=versions[name], ImageID=local[versions[name]],
                             Health="", State="created")
        containers.write_text(json.dumps(current))


if cmd == "nvidia-smi":
    print("4096\n8192")
elif cmd == "omarchy-models":
    print("overlay.json\nprovider\nmodel")
elif cmd == "opencode":
    assert args == ["--standalone"]
    config = json.loads(os.environ["OPENCODE_CONFIG_CONTENT"])
    if "provider" in config:
        session(config["provider"]["kiln"]["options"])
    else:
        assert config["model"] == "provider/model" and os.environ["OPENCODE_CONFIG"] == "overlay.json"
elif cmd == "pi":
    src = Path(args[1]).read_text()
    session(json.loads(src.split('registerProvider("kiln", ')[1].split('); }')[0]))
elif cmd == "docker":
    if os.environ.get("CATALOG") and args[0] != "context":
        assert os.environ["DOCKER_HOST"] == "unix:///test.sock"
        assert "DOCKER_CONTEXT" not in os.environ and "COMPOSE_PROJECT_NAME" not in os.environ
        assert os.environ["COMPOSE_REMOVE_ORPHANS"] == "false"
    if args[:2] == ["compose", "version"]:
        sys.exit(int(mode == "no-compose"))
    if args[0] == "context":
        print("unix:///test.sock")
    elif args[0] == "info":
        if args[-1] == "{{.ID}}":
            print("other" if mode == "daemon" else "test")
        else:
            if mode == "no-devices":
                sys.exit(1)
            devices = [] if mode == "cpu" else [{"ID": "nvidia.com/gpu=all"}]
            if mode == "malformed":
                devices = [{}]
            assert args[-1] == "{{json .}}"
            info = {"ID": "other" if mode == "daemon" else "test"}
            if mode != "legacy":
                info["DiscoveredDevices"] = devices
            emit(info)
    elif os.environ.get("IMAGE_TEST"):
        image_command()
    elif args[0] in ("container", "network", "volume"):
        assert "label=com.docker.compose.project=kiln" in args
        if mode == "collision" and args[0] == "volume":
            print("existing")
    elif args[0] == "compose" and os.environ.get("CATALOG"):
        folder = Path(args[2])
        if "config" in args:
            source = (folder / "compose.yaml").read_text()
            services = {k: {"image": "test/" + k, "environment": {"TOKEN": "private"}}
                        for k in ids if mode != "subset" or k == "ollama"}
            if "strata" in services:
                services["strata"]["environment"].update(re.findall(r"^      (CONTEXT|FAMILY|MODEL|PRESET): (\S+)", source, re.M))
                port = re.search(r"127.0.0.1:(\d+):8080", source)[1]
                services["open-webui"]["ports"] = [{"published": port}]
            if source.count("nvidia.com/gpu=all") == 2:
                services["ollama"]["devices"] = [dict(source="nvidia.com/gpu=all", target="nvidia.com/gpu=all",
                                                      permissions="rwm")]
            if "CONTEXT: 8k" in source:
                if mode == "routes-edited":
                    (folder / "litellm.yaml").write_text("private")
                if mode == "manifest-edited":
                    services["ollama"]["image"] = "other"
            project = source.splitlines()[0].split()[1]
            if project == "${STACK_NAME}":
                project = re.search(r"STACK_NAME=(\w+)", (folder / ".env").read_text())[1]
            emit({"name": project, "services": services})
        elif "ps" in args:
            for name, identity in ids.items():
                flag = folder / name
                if flag.exists():
                    health = flag.read_text()
                    if health == "starting":
                        flag.write_text("healthy")
                    emit(dict(Service=name, ID=identity, Health=health,
                              State="exited" if health == "stopped" else "running"))
        elif "pull" in args:
            assert args[7:-1] == ["pull", "--quiet", "--policy", "missing"] and args[-1] in ids
            if mode == "pull-failed":
                sys.exit(1)
            if mode == "edit":
                (folder / ".env").write_text("private")
            if mode == "race":
                (folder / args[-1]).touch()
        elif "up" in args:
            assert args[7:-1] == ["up", "-d", "--no-deps", "--no-build", "--no-recreate", "--pull", "never"]
            assert args[-1] in ids
            if mode == "start-failed":
                sys.exit(1)
            (folder / args[-1]).write_text(mode if mode in ["starting", "unhealthy", "running"] else "healthy")
        else:
            sys.exit(1)
    elif args[0] == "compose":
        folder = Path(args[2])
        if "config" in args:
            source = folder / "litellm.yaml"
            if mode == "rollback" and source.is_symlink():
                sys.exit(1)
            if mode == "mount":
                source = folder / "unsafe"
            emit({"services": {"ollama": {"volumes": [{"type": "bind", "source": str(source)}]},
                               "strata": {}, "litellm": {"changed": (home / "changed").exists()}}})
        elif "ps" in args:
            emit(dict(Service="unknown", ID="bad"))
            emit(dict(Service="ollama", ID="a"*12, Labels="com.docker.compose.oneoff=True"))
            if mode == "duplicate":
                emit(dict(Service="ollama", ID="b"*12))
            for k, id in ids.items():
                state = "exited" if k in os.environ.get("OFF", "").split() else "running"
                health = "unhealthy" if mode == "unhealthy" else ""
                emit(dict(Service=k, ID=id, State=state, Health=health, Image="fake",
                          Publishers=[dict(TargetPort=8080, PublishedPort=3456, URL=os.environ.get("BIND", "0.0.0.0"))]))
        elif "up" in args and mode == "deploying":
            if (home / "started").exists():
                assert (home / "completed").exists()
            else:
                (home / "started").touch()
                time.sleep(.45)
                (home / "completed").touch()
        elif "up" in args and mode == "fail" and not (home / "failed").exists():
            (home / "failed").touch()
            sys.exit(1)
    elif args[0] == "start" and args[1] == ids["strata"] and mode == "fail":
        sys.exit(1)
    elif args[0] == "top":
        assert args == ["top", ids["strata"], "-eo", "pid,rss,comm"]
        print("PID RSS COMMAND\n10 9000 python3\n11 1024 strata-vision\n12 2048 strata\n13 512 strata-split-2-\n")
    elif "--query-compute-apps=pid,used_gpu_memory" in args:
        assert args[1] == ids["strata"]
        if mode == "cpu":
            sys.exit(1)
        print("10, 500\n12, 72\n12, 8\n11, 24\n999, 177")
        if mode == "unsupported":
            print("13, [N/A]")
    elif "status" in args:
        emit(dict(snapshot=dict(model=dict(id="demo-q", loaded=mode != "idle", context=8192))))
    elif "nvidia-smi" in args:
        if mode == "cpu":
            sys.exit(1)
        print("6144")
    elif "df" in args:
        if mode == "swap":
            (home / "demo.gguf").unlink()
            (home / "demo.gguf").write_bytes(b"ADAPTER unsafe")
        if mode == "nodf":
            sys.exit(1)
        print("vol 1 1", 0 if mode == "full" else 83886080, "5% /data")
    elif "-w" in args:
        row = dict(family="demo", variant="Q2", title="Coding", contexts=[8192], model="demo-q",
                   size=5, disk=6, weights=5, kv=1234, installed=False)
        emit([row, dict(row, family="kept", title="Kept", variant="Q4", model="kept-q", disk=0, installed=True,
                        contexts=[1024, 8192, 204800, 262144, 524288]),
              dict(row, family="qwen4-35b-a3b", title="Qwen4 35B", variant="Compact",
                   model="qwen4-35b-a3b-compact", contexts=[8192, 524288, 1048576])])
    elif "sh" in args:
        assert sys.stdin.read().startswith("FROM demo")
        if mode == "env":
            (home / "changed").touch()
        if mode == "creating":
            (home / "started").touch()
            time.sleep(.45)
            (home / "completed").touch()
    elif "-i" in args:
        path, wire = args[-2:]
        data = sys.stdin.buffer.readline() if wire == "live" else sys.stdin.buffer.read()
        if path.startswith("/api/blobs"):
            assert data.startswith(b"GGUF") and int(wire) == len(data)
            print("201")
            sys.exit()
        if mode == "busy" and path in ("/v1/chat/completions", "/v1/unload"):
            print("409")
            sys.exit()
        print("200")
        if mode == "broken" and path in ("/api/generate", "/api/pull"):
            sys.exit(1)
        if mode == "huge":
            print("x" * (2 << 20))
            sys.exit()
        if path == "/api/ps":
            emit(dict(models=[dict(name="demo:latest", size=512 if mode == "unsupported" else 4096, size_vram=1024, context_length=8192)]))
        elif path == "/api/tags":
            emit(dict(models=[dict(name="demo:latest", size=2**31), dict(name="idle:2"),
                              dict(name="skip:cloud"), dict(name="remote", remote_host="remote")]))
        elif path in ["/api/create", "/api/pull"]:
            if mode == "error":
                emit(dict(error="private"))
            elif mode != "short":
                emit(dict(total=20, completed=5))
                emit(dict(status="success"))
        elif path == "/v1/chat/completions":
            body = json.loads(data)
            if body.get("stream"):
                print("data: " + body["model"] + "\n\ndata: second\n\ndata: [DONE]\n")
            else:
                emit(body)
        elif path.startswith("/v1/"):
            emit(dict(model="wrong" if mode == "wait" else "demo-q", loaded=path == "/v1/load"))
        else:
            emit({})

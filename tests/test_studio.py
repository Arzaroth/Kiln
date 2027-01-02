#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler, HTTPServer
import http.client
import json
import signal
import os
import shutil
from pathlib import Path
import socket
import subprocess
import sys
import time
import threading
import unittest

import test_binary

ASSETS = json.loads((Path(__file__).resolve().parents[1] / "crates/kiln-core/src/studio/assets.json").read_text())
LLAMA = json.loads((Path(__file__).resolve().parents[1] / "crates/kiln-core/src/studio/llama.json").read_text())
ABILITIES = json.loads((Path(__file__).resolve().parents[1] / "crates/kiln-core/src/studio/abilities.json").read_text())
ROUTER = ABILITIES["route"]["x86_64"][2]
PACK = os.environ.get("TEST_PACK", "Qwen4-35B-A3B-NVFP4")
EXTRA = ["https://huggingface.co/example/weights/resolve/main/new-model.basalt", 1234, "a" * 64]
ENGINE = "basalt-rtx40"
HUB = "https://huggingface.co"
COMMIT = "c" * 40


def blob(path, size, digit):
    return dict(rfilename=path, size=size, lfs=dict(sha256=digit * 64))


REPOS = {
    "one/Packs-Basalt": [blob("Tiny-NVFP4.basalt", 5001, "1"), blob(PACK + ".basalt", 5002, "2"), dict(rfilename="README.md", size=3)],
    "two/Tiny-GGUF": [blob("Q4/tiny-00001-of-00002.gguf", 6001, "3"), blob("Q4/tiny-00002-of-00002.gguf", 6002, "4"),
                      blob("Q8/half-00001-of-00002.gguf", 6003, "5"), blob("mmproj-BF16.gguf", 6005, "6"),
                      blob("mmproj-F16.gguf", 6004, "7"), blob("imatrix.gguf", 6006, "8"), blob("../evil.gguf", 6007, "9")],
    "four/Plain-GGUF": [blob("tiny.gguf", 8001, "c")],
    "three/Other-GGUF": [blob("other.gguf", 7001, "a"), blob("mmproj-other.gguf", 6004, "7"), blob("lora.gguf", 7002, "b")],
}
ROWS = [dict(id=name, gated=False) for name in REPOS] + [dict(id="locked/model", gated="manual"), dict(id="bad name")]


def header(**changes):
    fields = dict({"block_count": 32, "attention.head_count": 32, "attention.head_count_kv": 16,
                   "embedding_length": 4096, "context_length": 131072}, **changes)
    return b"GGUF" + b"".join(b"test." + name.encode() + b"\x04\0\0\0" + value.to_bytes(4, "little")
                              for name, value in fields.items())


def port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


class Server(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def begin(self):
        assert self.headers["Authorization"] == "Bearer " + self.server.key
        self.send_response(200)
        self.end_headers()

    def do_GET(self):
        assert self.path == "/v1/models"
        self.begin()
        loading = Path.home() / "loading"
        state = "loading" if loading.exists() else "loaded"
        loading.unlink(missing_ok=True)
        self.wfile.write(json.dumps(dict(data=[dict(id=PACK, context_length=8192, status=state)])).encode())

    def do_POST(self):
        (Path.home() / "received").touch()
        assert self.path == "/v1/chat/completions"
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert request["model"] == PACK
        self.begin()
        if request.get("stream"):
            for delta in ("reasoning_content", "content"):
                frame = {"choices": [{"delta": {delta: "test"}}]}
                self.wfile.write(b"data: " + json.dumps(frame).encode() + b"\n\n")
                time.sleep(0.005)
            self.wfile.write(b'data: {"usage":{"prompt_tokens":250,"completion_tokens":8}}\n\n')
            if (Path.home() / "event").exists():
                self.wfile.write(b'event: error\n')
            if (Path.home() / "error").exists():
                self.wfile.write(b'data: {"error":{"message":"private"}}\n\n')
            if not (Path.home() / "eof").exists():
                self.wfile.write(b'data: [DONE]\n')
        else:
            self.wfile.write(b'{"ok":true}')


def simulate():
    program = Path(sys.argv[0]).name
    home = Path.home()
    args = sys.argv[1:]
    mode = os.getenv("MODE")
    ASSETS["new-model"] = EXTRA
    ASSETS.update(LLAMA["files"])
    ASSETS.update({str(i): a for i, a in enumerate(LLAMA["runtime"])})
    for name, ability in ABILITIES.items():
        ASSETS.update({f"{name}/{part}": asset for part, asset in
                       (ability["parts"] | {k: v for k, v in ability.items() if k != "parts"}).items()})
    for repo, files in REPOS.items():
        for item in (f for f in files if "lfs" in f):
            ASSETS[repo + item["rfilename"]] = [f"{HUB}/{repo}/resolve/{COMMIT}/{item['rfilename']}", item["size"], item["lfs"]["sha256"]]
    if program == "opencode":
        store = home / ".config/kiln/studio"
        cfg = json.loads(os.environ["OPENCODE_CONFIG_CONTENT"])["provider"]["kiln"]["options"]
        state = json.loads((store / "active").read_text())
        if mode != "key-only":
            state["id"] = "0" * 32
            state["request"]["port"] = port()
            (store / "active").write_text(json.dumps(state))
        if mode != "unit-only":
            (store / "key").write_text("replacement")
        connection = http.client.HTTPConnection(cfg["baseURL"].split("/")[2], timeout=3)
        connection.request("POST", "/v1/chat/completions", '{"model":"selected"}',
                           {"Authorization": "Bearer " + cfg["apiKey"]})
        assert connection.getresponse().status == 502
        return
    if program == "nvidia-smi" and mode == "cpu":
        return
    if program == "nvidia-smi" and "compute-apps" in args[0] and (home / "stuck").exists():
        time.sleep(10)
    if program == "nvidia-smi":
        print(f"RTX 4080 SUPER, {os.getenv('CAP', '8.9')}, GPU-1, 16384, {os.getenv('FREE', '15000')}")
    elif program == "df":
        print("fs 1 1", 42 if mode == "full" else 123456789, "1% /")
    elif program == "curl" and args[-1].startswith(HUB + "/api/models"):
        path = args[-1].removeprefix(HUB + "/api/models")
        if mode == "offline":
            sys.exit(6)
        repo = path[1:].removesuffix("?blobs=true")
        if "NEAR" in os.environ:
            REPOS["one/Packs-Basalt"][0]["size"] = int(os.environ["NEAR"])
        print(json.dumps(dict(sha=COMMIT, siblings=REPOS[repo]) if repo in REPOS else ROWS))
    elif program == "curl" and "--range" in args:
        Path(args[args.index("--output") + 1]).write_bytes(header())
    elif program == "curl":
        size = next(v[1] for v in ASSETS.values() if v[0] == args[-1])
        with open(args[args.index("--output") + 1], "wb") as file:
            file.truncate(size)
            digests = home / "digests"
            digests.mkdir(exist_ok=True)
            (digests / str(os.fstat(file.fileno()).st_ino)).write_text(next(v[2] for v in ASSETS.values() if v[0] == args[-1]))
    elif program == "sha256sum":
        size = Path(args[0]).stat().st_size
        with Path(args[0]).open("rb") as file:
            damaged = file.read(1) != bytes(1)
        known = [v[2] for v in ASSETS.values() if v[1] == size]
        if len(known) > 1:
            known = [(home / "digests" / str(Path(args[0]).stat().st_ino)).read_text()]
        print("wrong" if mode == "checksum" or damaged else known[0])
    elif program == "tar" and "-xf" in args:
        if mode == "unpack":
            sys.exit(1)
        folder = Path(args[-1])
        tests = Path(__file__).resolve().parent
        (folder / "lib").mkdir()
        for name in ("llama-server", "whisper-server"):
            (folder / name).symlink_to(tests / "test_abilities.py")
        subprocess.run(["cc", "-shared", "-fPIC", "-o", folder / "lib/libsherpa-onnx-c-api.so", tests / "voice.c"],
                       check=True, env=dict(os.environ, PATH=os.defpath))
    elif program == "tar":
        if "--strip-components=1" in args:
            (Path(args[-1]) / "llama-server").touch()
            return
        root = Path(args[-1]) / "release"
        (root / "bin").mkdir(parents=True)
        (root / "bin/basalt").symlink_to(Path(__file__).resolve())
        (root / "pyproject.toml").touch()
    elif program == "git":
        assert args[:2] == ["-c", "core.hooksPath=/dev/null"]
        if args[2] == "fetch":
            assert args[-2:] == ["https://github.com/firelex/jeff", ROUTER]
        elif args[2] == "rev-parse":
            print("f" * 40 if mode == "moved" else ROUTER)
    elif program == "uv" and "--no-editable" in args:
        assert args[:2] == ["sync", "--frozen"] and args[-4:] == ["--extra", "lora", "--extra", "cuda"]
        Path(".venv/bin").mkdir(parents=True)
        Path(".venv/bin/python").symlink_to(Path(__file__).resolve().with_name("test_abilities.py"))
    elif program == "uv":
        assert args == ["sync", "--frozen"]
    elif program == "basalt":
        assert args == ["doctor", "--port", "0"]
        sys.exit(mode == "cuda")
    elif program == "systemd-run":
        if "relay" in args:
            if (home / ".config/kiln/stack").exists():
                assert "--setenv=DOCKER_HOST=unix:///test" in args
                assert "--property=UnsetEnvironment=DOCKER_CONTEXT" in args
            if mode == "relay":
                sys.exit(1)
            (home / "link").touch()
            return
        if mode == "dead":
            return
        (home / "launch").write_text(json.dumps(args))
        assert mode in ("reject", "start") or args[args.index("--alias") + 1] == PACK
        assert args[args.index("--host") + 1] == "127.0.0.1"
        if mode == "start" or mode == "reject" and "other-pack" in args:
            sys.exit(1)
        with socket.socket() as listener:
            listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
            listener.bind(("127.0.0.1", int(args[args.index("--port") + 1])))
            listener.listen()
            child = subprocess.Popen([sys.executable, str(Path(__file__).resolve()), str(listener.fileno()),
                                      args[args.index("--api-key-file") + 1]], pass_fds=(listener.fileno(),),
                                     stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            (home / "pid").write_text(str(child.pid))
    elif program == "systemctl":
        if "show" in args:
            print("failed" if mode == "dead" or (home / "exited").exists() else "active" if "--property=ActiveState" in args else "loaded")
        elif "gateway" in args[-1] or "daemon-reload" in args:
            sys.exit(mode == "unit" and "restart" in args)
        elif "-link.service" in args[-1]:
            (home / "link").unlink(missing_ok=True)
        elif (home / "pid").exists():
            (home / "stopped").write_text(args[-1])
            os.kill(int((home / "pid").read_text()), 15)
            (home / "pid").unlink()
    elif program == "docker":
        if args[0] == "exec":
            assert args[1:] == ["b" * 12, "strata", "status", "--json"]
            print(json.dumps(dict(snapshot=dict(model=dict(id=PACK, loaded=True, context=8192)))))
        elif "ps" in args:
            identifier = "c" if mode == "daemon" and os.environ.get("DOCKER_HOST") == "unix:///test" else "a"
            for name, part in [("strata", "b"), ("litellm", identifier)]:
                print(json.dumps(dict(Service=name, ID=part * 12, State="running", Health="healthy")))
        elif args[0] == "inspect":
            print(os.getppid())
        elif args[0] == "context":
            print("unix:///test")
        elif args[0] == "info":
            print((home / "daemon").read_text() if (home / "daemon").exists() else "test")
        else:
            assert args[0] == "compose" and "--project-name" in args and "-v" not in args
            doc = json.load(sys.stdin)
            services = doc["services"]
            assert all("@sha256:" in s["image"] for s in services.values())
            assert services["chat"]["ports"][0].startswith("127.0.0.1:")
            assert "ports" not in services["link"]
            if "chromadb" in services:
                env = services["chat"]["environment"]
                assert env["APP_BIND"] == env["LLM_HOST"] == "127.0.0.1"
                assert env["AUTH_ENABLED"] == "true" and env["LOCALHOST_BYPASS"] == "false"
                assert "ports" not in services["chromadb"]
                assert services["link"]["network_mode"] == "service:chat"
                assert services["chat"]["depends_on"] == ["chromadb"]
                if "ODYSSEUS_SPEC_ROUTER_URL" in env:
                    assert env["ODYSSEUS_SPEC_ROUTER_URL"] == "http://127.0.0.1:8000"
                    assert env["ODYSSEUS_SPEC_ROUTER_MODEL"] == "ajax-router"
            if "up" in args:
                (home / "deployment").touch()
                if mode in ("pull", "cleanup"):
                    sys.exit(1)
            else:
                if mode == "cleanup":
                    sys.exit(1)
                (home / "deployment").unlink(missing_ok=True)
    else:
        with HTTPServer(("127.0.0.1", 0), Server, bind_and_activate=False) as server:
            server.socket.close()
            server.socket = socket.socket(fileno=int(args[0]))
            server.key = Path(args[1]).read_text()
            server.timeout = 20
            server.handle_timeout = lambda: sys.exit(0)
            while True:
                server.handle_request()


class Studio(unittest.TestCase):
    cli = test_binary.Kiln.cli

    def setUp(self):
        test_binary.Kiln.setUp(self)
        self.addCleanup(self.cleanup)
        for cmd in "opencode df curl sha256sum tar uv git systemd-run systemctl nvidia-smi docker".split():
            path = self.home / cmd
            path.unlink(missing_ok=True)
            path.symlink_to(Path(__file__).resolve())
        (self.home / "cp").symlink_to(shutil.which("cp"))
        for key in ("HF_HOME", "HF_HUB_CACHE"):
            self.env.pop(key, None)
        self.store = self.root / "studio"
        self.settings = dict(engine=ENGINE, model=PACK, profile="balanced", port=port(), context=8192,
                             kv="int8", reserve=1024, ram=4096)

    def cleanup(self):
        pid = self.home / "pid"
        if pid.exists():
            os.kill(int(pid.read_text()), 15)

    def status(self, **env):
        return json.loads(self.cli("studio", "status", **env))

    def preview(self, action, error=False, **settings):
        raw = self.cli("studio", "preview", "--data", json.dumps(dict(action=action, **settings)), error=error)
        return raw if error else json.loads(raw)

    def apply(self, action, failure="", **settings):
        token = self.preview(action, **settings)["token"]
        data = dict(settings, action=action, token=token)
        result = self.cli("studio", "apply", "--data", json.dumps(data), error=bool(failure), MODE=failure)
        if not failure:
            self.assertIn('"stage":"done"', result)
        return result

    @unittest.skipIf(os.geteuid() == 0, "root can bypass directory permissions")
    def test_gaming_requires_writable_marker_before_stop(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        active = (self.store / "active").read_bytes()
        self.root.chmod(0o500)
        try:
            self.cli("gaming", "on", error=True)
        finally:
            self.root.chmod(0o700)
        self.assertFalse((self.home / "stopped").exists())
        self.assertEqual((self.store / "active").read_bytes(), active)
        self.assertFalse((self.root / "paused.json").exists())
        self.apply("stop")

    def test_stock_speculation(self):
        self.apply("install", engine=ENGINE, model=PACK)
        custom = dict(self.settings, spec=4)
        for override in [dict(spec=3), dict(spec=16), dict(cuda=True), dict(model="Qwen3.8-FN-UD-IQ2_XS")]:
            self.preview("start", error=True, **{**custom, **override})
        self.preview("compile", error=True, **custom)
        self.apply("start", **custom)
        args = json.loads((self.home / "launch").read_text())
        binary = next(self.store.glob("*/bin/basalt"))
        self.assertIn(str(binary), args)
        self.assertNotIn("cuda", self.status())
        active = json.loads((self.store / "active").read_text())
        active["request"]["cuda"] = True
        (self.store / "active").write_text(json.dumps(active))
        self.assertIn(PACK, self.cli("list", "--json"))
        self.assertEqual(args[args.index("--spec") + 1], "4")
        self.assertEqual(self.status()["active"]["spec"], 4)
        self.cli("gaming", "on")
        self.assertIsNone(self.status()["active"])
        self.preview("start", error=True, **custom)
        self.cli("gaming", "off")
        self.assertEqual(self.status()["active"]["spec"], 4)
        self.apply("stop")
        self.apply("start", **self.settings, spec=0)
        args = json.loads((self.home / "launch").read_text())
        self.assertEqual(args[args.index("--spec") + 1], "0")
        self.assertIn(str(binary), args)
        self.apply("stop")

    def test_gaming_restores_only_the_same_model(self):
        self.cli("gaming", "on")
        self.cli("gaming", "off")
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.cli("gaming", "on")
        self.assertTrue((self.store / "resume").exists())
        pack = self.store / (PACK + ".basalt")
        pack.rename(self.home / "old")
        with pack.open("wb") as file:
            file.truncate(ASSETS[PACK][1])
        self.assertIn("did not restart", self.cli("gaming", "off", error=True))
        self.assertIsNone(self.status()["active"])
        self.cli("gaming", "off")
        self.apply("start", **self.settings)
        self.cli("gaming", "on")
        self.cli("gaming", "off", MODE="start", error=True)
        self.assertFalse((self.root / "paused.json").exists())
        self.assertFalse((self.store / "resume").exists())
        self.assertEqual(self.status()["profiles"][f"GPU-1/{ENGINE}/{PACK}"]["profile"], "balanced")

    def test_slow_memory_query_does_not_delay_readiness(self):
        self.apply("install", **self.settings)
        (self.home / "loading").touch()
        (self.home / "stuck").touch()
        token = self.preview("start", **self.settings)["token"]
        start = time.monotonic()
        self.cli("studio", "apply", "--data", json.dumps(dict(self.settings, action="start", token=token)))
        self.assertLess(time.monotonic() - start, 6)
        (self.home / "stuck").unlink()
        self.apply("stop")

    def test_loading_reports_progress(self):
        self.apply("install", **self.settings)
        (self.home / "loading").touch()
        output = self.apply("start", **self.settings)
        self.assertIn(json.dumps(dict(stage="load", completed=0, total=ASSETS[PACK][1]), separators=(",", ":"), sort_keys=True),
                      [json.dumps(json.loads(line), separators=(",", ":"), sort_keys=True) for line in output.splitlines()])
        self.apply("stop")

    def test_gaming_leaves_an_exited_engine_stopped(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.cli("gaming", "on", MODE="dead")
        self.assertFalse((self.store / "resume").exists())
        self.assertIsNone(self.status()["active"])
        (self.home / "launch").unlink()
        self.cli("gaming", "off")
        self.assertFalse((self.home / "launch").exists())

    def tune(self, error=False, **settings):
        raw = self.cli("studio", "tune", "--data", json.dumps(settings), error=error)
        return raw if error else json.loads(raw)

    def test_tuning_uses_matching_measurements(self):
        args = dict(engine=ENGINE, model=PACK)
        for context, cache in [(0, "int8"), (131072, "int8-stream"), (1048576, "q4_0-stream")]:
            result = self.tune(**args, context=context)
            self.assertEqual((result["settings"]["kv"], result["measured"]), (cache, False))
        plain = self.tune(engine="basalt-ada", model="Qwen3.8-FN-UD-IQ2_XS", context=1048576)["settings"]
        self.assertEqual((plain["kv"], plain["context"]), ("k8v4", 262144))
        self.tune(engine="other", model=PACK, error=True)
        self.tune(**args, context=5000, error=True)
        self.store.mkdir(parents=True)
        run = dict(id=f"kiln-basalt/{PACK}", gpu_id="GPU-1", rate=90,
                   settings=dict(self.settings, kv="q4_0", spec=8))
        slower = dict(run, rate=50, settings=dict(self.settings, kv="fp16"))
        other = dict(run, rate=900, gpu_id="GPU-2")
        (self.store / "history").write_text(json.dumps([slower, other, run]))
        result = self.tune(**args, context=8192)
        self.assertTrue(result["measured"])
        self.assertEqual((result["settings"]["kv"], result["settings"]["spec"]), ("q4_0", 8))
        self.apply("install", **self.settings)
        tuned = dict(result["settings"], port=self.settings["port"])
        self.assertEqual(tuned.pop("action"), "start")
        self.apply("start", **tuned)
        self.assertEqual(self.status()["active"]["profile"], "auto")
        self.apply("stop")

    def test_tuning_fits_gguf_context_in_video_memory(self):
        folder = self.store / "gguf"
        folder.mkdir(parents=True)
        with (folder / "large.gguf").open("wb") as file:
            file.write(header())
            file.truncate(6 << 30)
        for asked, expected in [(0, 16384), (262144, 16384), (8192, 8192)]:
            settings = self.tune(engine="llama.cpp", model="large", context=asked)["settings"]
            self.assertEqual(settings["context"], expected)
        self.tune(engine="llama.cpp", model="missing", error=True)
        (folder / "small.gguf").write_bytes(header(context_length=4096))
        self.assertIn("8192", self.tune(engine="llama.cpp", model="small", context=0, error=True))

    def catalog(self, operation, error=False, mode="", **data):
        raw = self.cli("catalog", operation, "--data", json.dumps(data), error=error, MODE=mode)
        return raw if error or operation == "install" else json.loads(raw)

    def acquire(self, **choice):
        plan = self.catalog("preview", **choice)
        self.assertIn('"stage":"complete"', self.catalog("install", token=plan["token"], **choice))
        return plan

    def test_library_finds_basalt_packs(self):
        self.assertEqual(self.catalog("engines")[-2:], ["kiln-basalt", "kiln-llama"])
        self.assertNotIn("kiln-llama", self.catalog("engines", mode="cpu"))
        kind = dict(runtime="kiln-basalt", context=8192)
        self.assertEqual(self.catalog("search", query="tiny", **kind), list(REPOS))
        self.catalog("search", query="a&b", error=True, **kind)
        self.assertIn("unavailable", self.catalog("search", query="", error=True, mode="offline", **kind))
        kind["name"] = "one/Packs-Basalt"
        self.assertEqual(self.catalog("variants", **kind), ["Tiny-NVFP4.basalt", PACK + ".basalt"])
        self.catalog("preview", variant="absent.basalt", error=True, **kind)
        choice = dict(kind, variant="Tiny-NVFP4.basalt")
        token = self.catalog("preview", **choice)["token"]
        self.catalog("install", token=token, error=True, **dict(choice, context=16384))
        self.assertIn("disk space", self.catalog("install", token=token, error=True, mode="full", **choice))
        self.assertIn("checksum", self.catalog("install", token=token, error=True, mode="checksum", **choice))
        self.assertNotIn("Tiny-NVFP4", (self.store / "library").read_text())
        self.acquire(**choice)
        pack = self.store / "Tiny-NVFP4.basalt"
        self.assertEqual(pack.stat().st_size, 5001)
        self.assertEqual(self.catalog("preview", **choice)["disk"], 0)
        pack.write_bytes(b"x")
        self.assertEqual(self.acquire(**choice)["damaged"], ["Tiny-NVFP4.basalt"])
        self.assertEqual(pack.stat().st_size, 5001)
        with pack.open("r+b") as file:
            file.write(b"x")
        plan = self.catalog("preview", **choice)
        self.assertIn("does not match", self.catalog("install", token=plan["token"], error=True, **choice))
        self.assertEqual(pack.read_bytes()[:1], b"x")
        pack.unlink()
        self.acquire(**choice)
        row = next(p for p in self.status()["packs"] if p["name"] == "Tiny-NVFP4")
        self.assertTrue(row["installed"] and row["downloadable"])
        self.assertEqual(self.catalog("preview", variant=PACK + ".basalt", **kind)["model"], "22222222-" + PACK)
        prefixed = self.store / f"22222222-{PACK}.basalt"
        prefixed.write_bytes(b"mine")
        self.assertIn("did not download", self.catalog("preview", variant=PACK + ".basalt", error=True, **kind))
        self.assertEqual(prefixed.read_bytes(), b"mine")
        prefixed.unlink()
        plan = self.preview("delete", engine=ENGINE, model="Tiny-NVFP4")
        self.assertEqual(plan["size"], 5001)
        self.apply("delete", engine=ENGINE, model="Tiny-NVFP4")
        self.assertFalse(pack.exists())
        self.assertNotIn("Tiny-NVFP4", [p["name"] for p in self.status()["packs"]])
        self.preview("delete", engine=ENGINE, model="Tiny-NVFP4", error=True)

    def test_library_groups_gguf_files_and_shares_projectors(self):
        tiny = dict(runtime="kiln-llama", context=8192, name="two/Tiny-GGUF")
        self.assertEqual(self.catalog("variants", **tiny), ["Q4/tiny-00001-of-00002.gguf"])
        self.catalog("preview", variant="Q8/half-00001-of-00002.gguf", error=True, **tiny)
        cache = self.home / ".cache/huggingface/hub/models--two--Tiny-GGUF/blobs"
        cache.mkdir(parents=True)
        with (cache / ("4" * 64)).open("wb") as file:
            file.truncate(6002)
        plan = self.acquire(variant="Q4/tiny-00001-of-00002.gguf", **tiny)
        self.assertEqual(plan["parts"], ["projector"])
        self.assertEqual(plan["fit"], "gpu")
        self.assertFalse(plan["heuristic"])
        self.assertAlmostEqual(plan["reused"] * 2**30, 6002, 3)
        self.assertAlmostEqual(plan["disk"] * 2**30, 6001 + 6002 + 6004, 3)
        projector = "mmproj-" + "7" * 12 + ".gguf"
        folder = self.store / "gguf"
        files = {"tiny-00001-of-00002.gguf", "tiny-00002-of-00002.gguf", projector}
        self.assertEqual({f.name for f in folder.iterdir()}, files)
        plain = self.acquire(**dict(tiny, name="four/Plain-GGUF", variant="tiny.gguf"))
        self.assertEqual(plain["model"], "cccccccc-tiny")
        self.assertEqual(self.acquire(variant="Q4/tiny-00001-of-00002.gguf", **tiny)["model"], "tiny")
        self.apply("delete", engine="llama.cpp", model="cccccccc-tiny")
        (folder / "other.gguf").write_bytes(b"mine")
        other = dict(tiny, name="three/Other-GGUF", variant="other.gguf")
        prefixed = folder / "aaaaaaaa-other.gguf"
        prefixed.write_bytes(b"also mine")
        self.assertIn("did not download", self.catalog("preview", error=True, **other))
        self.assertEqual(prefixed.read_bytes(), b"also mine")
        prefixed.unlink()
        plan = self.acquire(**other)
        self.assertEqual((plan["model"], plan["parts"]), ("aaaaaaaa-other", ["adapter", "projector"]))
        self.assertEqual((folder / "other.gguf").read_bytes(), b"mine")
        rows = {row["name"]: row for row in self.status()["gguf"]}
        self.assertTrue(rows["tiny"]["installed"] and rows["aaaaaaaa-other"]["installed"])
        self.apply("delete", engine="llama.cpp", model="tiny")
        self.assertEqual({f.name for f in folder.iterdir()},
                         {projector, "other.gguf", "aaaaaaaa-other.gguf", "adapter-" + "b" * 12 + ".gguf"})

    def test_library_cites_the_closest_measurement(self):
        self.apply("install", **self.settings)
        runs = [dict(id="kiln-basalt/" + PACK, gpu_id="GPU-1", rate=41.5), dict(id="kiln-basalt/gone", gpu_id="GPU-1", rate=90)]
        (self.store / "history").write_text(json.dumps(runs))
        choice = dict(runtime="kiln-basalt", context=8192, name="one/Packs-Basalt", variant="Tiny-NVFP4.basalt")
        self.assertIsNone(self.catalog("preview", **choice)["similar"])
        self.env["NEAR"] = str(ASSETS[PACK][1])
        self.assertEqual(self.catalog("preview", **choice)["similar"], dict(name=PACK, rate=41.5))

    def test_memory_status(self):
        self.stack.mkdir(parents=True)
        status = self.status()
        self.assertGreater(status["memory"]["system"]["total"], 0)
        self.assertEqual(status["memory"]["engines"], [])
        self.assertTrue(all(row["fit"] in ("gpu", "split", "tight", "disk") for row in status["packs"]))
        self.assertEqual(status["gguf"][0]["fit"], "gpu")
        self.assertNotIn("fit", self.status(MODE="cpu")["packs"][0])

    def test_local_pack_refresh_and_confirmation(self):
        self.store.mkdir(parents=True)
        for invalid in ("-wrong.basalt", "bad name.basalt", "other.gguf", "model.basalt.part"):
            (self.store / invalid).write_bytes(b"ignored")
        (self.store / "folder.basalt").mkdir()
        (self.store / "empty.basalt").touch()
        (self.store / "missing.basalt").symlink_to(self.home / "missing")
        names = {p["name"] for p in self.status()["packs"]}
        self.assertEqual(names, {name for name in ASSETS if name.startswith("Qwen")})
        self.assertIn(PACK, names)
        pack = self.store / "my-local.basalt"
        pack.write_bytes(b"first")
        args = dict(self.settings, model=pack.stem)
        row = next(p for p in self.status()["packs"] if p["name"] == pack.stem)
        self.assertTrue(row["installed"])
        self.assertFalse(row["downloadable"])
        self.assertEqual(self.preview("install", **args)["download"], ASSETS[ENGINE][1])
        self.apply("install", **args)
        self.assertEqual(pack.read_bytes(), b"first")
        self.preview("start", error=True, **dict(args, spec=4))
        token = self.preview("start", **args)["token"]
        pack.rename(self.home / "old")
        pack.write_bytes(b"other")
        self.cli("studio", "apply", "--data", json.dumps(dict(args, action="start", token=token)), error=True)
        self.assertFalse((self.home / "launch").exists())
        self.env["TEST_PACK"] = pack.stem
        self.apply("start", **args)
        launch = json.loads((self.home / "launch").read_text())
        self.assertEqual(launch[launch.index("serve") + 1], str(pack))
        self.assertIn("kiln-basalt/my-local", self.cli("list", "--json"))
        (self.root / "models.json").write_text("{")
        self.assertTrue(self.status()["problem"])
        self.apply("stop")
        (self.root / "models.json").unlink()
        pack.unlink()
        self.assertNotIn(pack.stem, [p["name"] for p in self.status()["packs"]])
        self.preview("start", error=True, **args)

    def test_looping_pack_links_do_not_block_other_models(self):
        self.apply("install", **self.settings)
        good = self.store / "linked.basalt"
        good.symlink_to(PACK + ".basalt")
        for name in ("Broken", "Qwen4-35B-A3B-MXFP8"):
            link = self.store / (name + ".basalt")
            link.symlink_to(link.name)
            status = self.status()
            self.assertIsNone(status["problem"])
            rows = {p["name"]: p for p in status["packs"]}
            self.assertNotIn(name, rows)
            self.assertTrue(rows[PACK]["installed"] and rows[good.stem]["installed"])
            for action in ("install", "start"):
                self.preview(action, error=True, **dict(self.settings, model=name))
            self.assertTrue(link.is_symlink())
        self.apply("start", **self.settings)
        self.assertEqual(self.status()["active"]["model"], PACK)
        self.apply("stop")
        link.unlink()
        self.assertIn(name, [p["name"] for p in self.status()["packs"]])

    def test_runtime_download_catalog(self):
        self.root.mkdir(parents=True)
        path = self.root / "models.json"
        args = dict(self.settings, model="new-model")
        entry = dict(repo="example/weights", size=EXTRA[1], sha256=EXTRA[2])
        for name, changes in [(PACK, {}), ("../escape", {}), ("bad", dict(repo="../repo")),
                              ("bad", dict(size=0)), ("bad", dict(sha256="z" * 64))]:
            path.write_text(json.dumps({"basalt": {name: dict(entry, **changes)}}))
            self.assertTrue(self.status()["problem"])
            self.preview("install", error=True, **args)
        path.write_text(json.dumps({"basalt": {"new-model": entry}}))
        self.assertTrue(self.status()["packs"][0]["downloadable"])
        plan = self.preview("install", **args)
        self.assertEqual(plan["download"], ASSETS[ENGINE][1] + EXTRA[1])
        path.write_text(json.dumps({"basalt": {"new-model": dict(entry, repo="other/repo")}}))
        self.cli("studio", "apply", "--data", json.dumps(dict(args, action="install", token=plan["token"])), error=True)
        self.assertFalse(self.store.exists())
        path.write_text(json.dumps({"basalt": {"new-model": entry}}))
        self.apply("install", **args)
        self.assertEqual(self.preview("install", **args)["download"], 0)
        self.assertEqual((self.store / "new-model.basalt").stat().st_size, EXTRA[1])
        self.assertEqual([p["name"] for p in self.status()["packs"]].count("new-model"), 1)

    def test_streamed_cache(self):
        self.apply("install", **self.settings)
        args = dict(self.settings, context=1048576, kv="q4_0-stream", spec=8)
        self.preview("start", error=True, **dict(args, context=32768))
        self.preview("start", error=True, **dict(args, engine="basalt-ada"))
        self.preview("start", **dict(args, kv="int8-stream"))
        self.apply("start", **args)
        launch = json.loads((self.home / "launch").read_text())
        for key, value in [("--spec", "8"), ("--kv", "q4_0"), ("--kv-resident", "32768")]:
            self.assertEqual(launch[launch.index(key) + 1], value)
        self.apply("stop")

    def test_setup(self):
        for cap, builds in [("8.9", [ENGINE, "basalt-ada"]), ("8.6", ["basalt-ampere"]),
                            ("8.0", ["basalt-ampere-sm80"]), ("12.0", ["basalt"]), ("7.0", [])]:
            self.assertEqual(self.status(CAP=cap)["gpu"]["engines"], builds)
        self.assertEqual(self.status(MODE="cpu")["gpu"]["engines"], [])
        self.assertFalse(self.root.exists())
        self.preview("install", error=True, engine="basalt", model=PACK)
        self.preview("install", error=True, engine=ENGINE, model="../pack")
        args = dict(engine=ENGINE, model=PACK)
        self.assertGreater(self.preview("install", **args)["download"], ASSETS[PACK][1])
        for failure in ("full", "checksum", "cuda"):
            self.apply("install", failure=failure, **args)
            self.assertFalse(self.status()["installed"])
        self.apply("install", **args)
        self.assertEqual(self.preview("install", **args)["download"], 0)
        self.assertTrue(self.status()["packs"][0]["installed"])
        for change in [dict(kv="wrong"), dict(context=1), dict(port=80), dict(reserve=0), dict(ram=1),
                       dict(context=1048576, model="Qwen3.8-FN-UD-IQ2_XS")]:
            self.preview("start", error=True, **{**self.settings, **change})
        self.apply("start", failure="start", **self.settings)
        self.assertIsNone(self.status()["active"])
        self.apply("optimize", **self.settings)
        state = self.status()
        self.assertEqual(len(state["history"]), 3)
        best = max(state["history"], key=lambda h: h["rate"])
        self.assertEqual(best["gpu_id"], "GPU-1")
        self.assertEqual(best["settings"], state["profiles"][f"GPU-1/{ENGINE}/{PACK}"])
        self.assertIsNone(state["active"])
        self.apply("start", **self.settings)
        row = json.loads(self.cli("list", "--json"))["models"][0]
        self.assertEqual(row["console"], self.settings["port"])
        self.assertNotIn("--spec", json.loads((self.home / "launch").read_text()))
        self.apply("benchmark", model=row["id"])
        self.assertEqual(self.status()["history"][0]["tokens"], 8)
        self.apply("connect", client="webui", model=row["id"], port=port())
        self.preview("stop", error=True)
        before = self.link("webui")
        self.cli("gaming", "on")
        self.cli("gaming", "off")
        after = self.link("webui")
        self.assertNotEqual(before["active"], after["active"])
        self.check_relay()
        self.apply("disconnect", client="webui")
        self.apply("stop")
        self.assertIsNone(self.status()["active"])

    def link(self, client):
        return json.loads((self.store / "frontends").read_text())[client]

    def second_pack(self):
        name = "other-pack"
        (self.store / (name + ".basalt")).write_bytes(b"weights")
        return dict(self.settings, model=name, port=port())

    def test_switch_keeps_frontends(self):
        self.apply("install", **self.settings)
        self.preview("switch", error=True, **self.settings)
        self.apply("start", **self.settings)
        other = self.second_pack()
        self.preview("start", error=True, **other)
        self.preview("install", error=True, **self.settings)
        model = f"kiln-basalt/{PACK}"
        for client in ("webui", "odysseus"):
            self.apply("connect", client=client, model=model, port=port())
        keys = [json.loads((self.store / c / "session").read_text())["key"] for c in ("webui", "odysseus")]
        plan = self.preview("switch", **other)
        self.assertEqual(plan["links"], ["odysseus", "webui"])
        self.env["TEST_PACK"] = other["model"]
        self.apply("switch", **other)
        self.assertEqual(self.status()["active"]["model"], other["model"])
        self.assertEqual(self.status()["active"]["action"], "start")
        for client, key in zip(("webui", "odysseus"), keys):
            self.assertEqual(self.link(client)["model"], "kiln-basalt/" + other["model"])
            self.assertFalse(self.link(client)["pending"])
            self.assertEqual(json.loads((self.store / client / "session").read_text())["key"], key)
        self.check_relay("odysseus", other["model"])
        self.check_relay("odysseus", PACK, listed=other["model"])
        self.check_relay()
        for client in ("webui", "odysseus"):
            self.apply("disconnect", client=client)
        self.env["TEST_PACK"] = PACK
        self.apply("switch", **self.settings)
        self.apply("switch", **dict(self.settings, context=16384))
        self.assertEqual(self.status()["active"]["context"], 16384)
        self.apply("stop")

    def test_switch_rolls_back(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.apply("connect", client="webui", model=f"kiln-basalt/{PACK}", port=port())
        other = self.second_pack()
        message = self.apply("switch", failure="reject", **other)
        self.assertIn("Restored the previous engine", message)
        self.assertEqual(self.status()["active"]["model"], PACK)
        self.assertFalse(self.link("webui")["pending"])
        self.check_relay()
        self.assertIn("did not restart", self.apply("switch", failure="start", **other))
        self.assertIsNone(self.status()["active"])
        self.assertTrue((self.home / "deployment").exists())
        self.apply("disconnect", client="webui")
        self.apply("start", **self.settings)
        (self.home / "exited").touch()
        self.assertNotIn("Restored", self.apply("switch", failure="reject", **other))
        self.assertIsNone(self.status()["active"])

    def test_switch_reports_a_broken_link(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.apply("connect", client="webui", model=f"kiln-basalt/{PACK}", port=port())
        (self.store / "webui/session").write_text("{}")
        message = self.apply("switch", failure="link", **self.settings)
        self.assertIn("webui did not reconnect", message)
        self.assertEqual(self.status()["active"]["model"], PACK)
        self.assertTrue(self.link("webui")["pending"])
        self.apply("disconnect", client="webui")
        self.apply("stop")

    def test_switch_leaves_a_link_on_another_daemon_alone(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.apply("connect", client="webui", model=f"kiln-basalt/{PACK}", port=port())
        before = self.link("webui")
        (self.home / "daemon").write_text("other")
        (self.home / "deployment").unlink()
        self.assertIn("webui did not reconnect", self.apply("switch", failure="daemon-changed", **self.settings))
        self.assertEqual(self.link("webui"), before)
        self.assertFalse((self.home / "deployment").exists())
        (self.home / "daemon").unlink()
        self.apply("disconnect", client="webui")
        self.apply("stop")

    def test_launch_makes_room_and_reloads_on_failure(self):
        calls, refuse = [], []

        class Other(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def reply(self, **data):
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps(data).encode())

            def do_GET(self):
                loaded = not calls or calls[-1] == "load"
                self.reply(data=[dict(id="big", status="loaded" if loaded else "unloaded")])

            def do_POST(self):
                if refuse and self.path.endswith("/load"):
                    return self.send_error(500)
                calls.append(self.path.split("/")[-1])
                self.reply(model="big", loaded=calls[-1] == "load")

        with HTTPServer(("127.0.0.1", 0), Other) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            self.addCleanup(server.shutdown)
            self.apply("install", **self.settings)
            (self.root / "endpoints.json").write_text(json.dumps({"local": {"kind": "strata", "port": server.server_port}}))
            plan = self.preview("start", **self.settings)
            self.assertEqual(plan["loaded"], ["local/big"])
            data = dict(self.settings, action="start", token=plan["token"], unload=True)
            self.cli("studio", "apply", "--data", json.dumps(data), MODE="start", error=True)
            self.assertEqual(calls, ["unload", "load"])
            self.cli("studio", "apply", "--data", json.dumps(data))
            self.assertEqual(calls[2:], ["unload"])
            self.assertEqual(self.preview("switch", **self.settings)["loaded"], [])
            calls.append("load")
            refuse.append(True)
            other = self.second_pack()
            data = dict(other, action="switch", token=self.preview("switch", **other)["token"], unload=True)
            message = self.cli("studio", "apply", "--data", json.dumps(data), MODE="reject", error=True)
            self.assertIn("Could not reload local/big", message)
            self.assertIn("Restored the previous engine", message)
            self.assertEqual(self.status()["active"]["model"], PACK)
            self.apply("stop")

    def test_gguf(self):
        self.env["TEST_PACK"] = "Ajax-9B"
        settings = dict(engine="llama.cpp", model="Ajax-9B", context=32768, port=port())
        model = self.status()["gguf"][0]
        self.assertTrue(model["downloadable"])
        self.assertEqual(model["mtp"], 3)
        self.preview("start", error=True, **settings)
        expected = sum(a[1] for a in LLAMA["runtime"] + list(LLAMA["files"].values()))
        self.assertEqual(self.preview("install", **settings)["download"], expected)
        self.apply("install", failure="checksum", **settings)
        component = self.store / "gguf" / LLAMA["models"]["Ajax-9B"]["base"]
        component.parent.mkdir(exist_ok=True)
        component.symlink_to("missing")
        self.preview("install", error=True, **settings)
        component.unlink()
        self.apply("install", **settings)
        self.assertEqual(self.preview("install", **settings)["download"], 0)
        self.assertIn("llama.cpp", self.status()["installed"])
        self.preview("start", error=True, spec=8, **settings)
        self.preview("optimize", error=True, **settings)
        self.apply("start", **settings)
        args = json.loads((self.home / "launch").read_text())
        for flag, kind in [("-m", "base"), ("--lora", "adapter"), ("--mmproj", "projector")]:
            self.assertEqual(Path(args[args.index(flag) + 1]).name, LLAMA["models"]["Ajax-9B"][kind])
        self.assertEqual(args[args.index("--spec-draft-n-max")+1], "3")
        self.assertIn("draft-mtp", args)
        row = json.loads(self.cli("list", "--json"))["models"][0]
        self.assertEqual((row["id"], row["context"]), ("kiln-llama/Ajax-9B", 32768))
        self.apply("benchmark", model=row["id"])
        self.apply("stop")
        self.assertTrue((self.home / "stopped").read_text().startswith("kiln-llama-"))
        self.apply("start", spec=0, **settings)
        self.assertNotIn("--spec-type", json.loads((self.home / "launch").read_text()))
        self.apply("stop")
        with (self.store / "gguf" / LLAMA["models"]["Ajax-9B"]["adapter"]).open("r+b") as f:
            f.write(b"x")
        self.preview("install", error=True, **settings)

    def test_gguf_discovery(self):
        folder = self.store / "gguf"
        folder.mkdir(parents=True)
        for file in ("custom", "standalone", "mmproj-test", "adapter", "addon"):
            (folder / (file + ".gguf")).write_bytes(b"test")
        (folder / "loop.gguf").symlink_to("loop.gguf")
        config = self.root / "models.json"
        config.write_text(json.dumps({"llama.cpp": {PACK: dict(base="../bad.gguf")}}))
        self.assertIn("Invalid", self.status()["problem"])
        config.write_text(json.dumps({"llama.cpp": {PACK: dict(base="custom.gguf", adapter="addon.gguf")}}))
        self.assertEqual({r["name"] for r in self.status()["gguf"]}, {"Ajax-9B", PACK, "standalone"})
        args = dict(self.settings, engine="llama.cpp")
        self.apply("install", **args)
        token = self.preview("start", **args)["token"]
        (folder / "addon.gguf").write_bytes(b"diff")
        self.cli("studio", "apply", "--data", json.dumps(dict(args, action="start", token=token)), error=True)
        self.apply("start", **args)
        self.apply("stop")
        (folder / "addon.gguf").unlink()
        self.preview("start", error=True, **args)

    def test_split_gguf(self):
        folder = self.store / "gguf"
        folder.mkdir(parents=True)
        first, second = [folder / f"Example-{i:05}-of-00002.gguf" for i in (1, 2)]
        first.write_bytes(b"first")
        second.write_bytes(b"second")
        (folder / "Empty-00001-of-00000.gguf").write_bytes(b"bad")
        args = dict(self.settings, engine="llama.cpp", model=first.stem)

        def rows():
            return {r["name"]: r["size"] for r in self.status()["gguf"] if r["installed"]}

        self.assertEqual(rows(), {first.stem: 11})
        self.preview("install", error=True, **dict(args, model=second.stem))
        self.apply("install", **args)
        token = self.preview("start", **args)["token"]
        second.unlink()
        self.assertEqual(rows(), {})
        self.cli("studio", "apply", "--data", json.dumps(dict(args, action="start", token=token)), error=True)
        self.assertFalse((self.home / "launch").exists())

        config = self.root / "models.json"
        config.write_text(json.dumps({"llama.cpp": {PACK: dict(base=first.name), "Later": dict(base=second.name)}}))
        args["model"] = PACK
        self.preview("start", error=True, **args)
        second.write_bytes(b"second")
        self.assertEqual(rows(), {PACK: 11})
        self.preview("start", error=True, **dict(args, model="Later"))
        token = self.preview("start", **args)["token"]
        replacement = folder / "replacement"
        replacement.write_bytes(b"edited")
        replacement.replace(second)
        self.cli("studio", "apply", "--data", json.dumps(dict(args, action="start", token=token)), error=True)
        self.assertFalse((self.home / "launch").exists())
        self.apply("start", **args)
        launch = json.loads((self.home / "launch").read_text())
        self.assertEqual(launch[launch.index("-m") + 1], str(first))
        self.assertNotIn(str(second), launch)
        self.apply("stop")

    def test_router(self):
        class Jeff(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                assert self.path == "/v1/models"
                self.send_response(200)
                self.end_headers()
                self.wfile.write(b'{"models":[{"name":"ajax-router"},{"name":"think"}]}')

            def do_POST(self):
                assert self.path == "/v1/systemone" and "Authorization" not in self.headers
                self.send_response(200)
                self.end_headers()
                self.wfile.write(b'{"answers":{}}')

        with HTTPServer(("127.0.0.1", 0), Jeff) as server:
            threading.Thread(target=server.serve_forever, daemon=True).start()
            self.addCleanup(server.shutdown)
            self.apply("install", **self.settings)
            self.apply("start", **self.settings)
            model = f"kiln-basalt/{PACK}"
            settings = dict(client="odysseus", model=model, port=port())
            config = self.root / "models.json"
            for name in ("bad*id", "missing", "ajax-router"):
                router = dict(port=server.server_port, model=name, think="think")
                config.write_text(json.dumps({"routers": {model: router}}))
                if name != "ajax-router":
                    self.preview("connect", error=True, **settings)
            self.apply("connect", **settings)
            self.check_relay("odysseus", PACK, True)
            self.preview("stop", error=True)
            self.apply("disconnect", client="odysseus")
            for router in (dict(model="ajax-router", think="other"), dict(model="ajax-router", think="ajax-think-router")):
                config.write_text(json.dumps({"routers": {model: router}}))
                self.preview("connect", error=True, **settings)
            self.apply("enable", engine="route")
            (self.home / "starts").unlink()
            self.apply("connect", **settings)
            self.assertNotIn("port", json.loads((self.store / "frontends").read_text())["odysseus"]["router"])
            self.check_relay("odysseus", PACK, True)
            self.assertEqual((self.home / "starts").read_text(), "x")
            (self.root / "paused.json").write_text("{}")
            self.check_relay("odysseus", PACK, True, decided=b"502")
            (self.root / "paused.json").unlink()
            self.assertEqual((self.home / "starts").read_text(), "x")

            def stops(change):
                def after(children):
                    self.assertTrue(children.read_text().strip())
                    change()
                    for _ in range(100):
                        if not children.read_text().strip():
                            return
                        time.sleep(0.1)
                    self.fail("the router kept running")
                return after

            self.check_relay("odysseus", PACK, True, after=stops((self.root / "paused.json").touch))
            (self.root / "paused.json").unlink()
            self.check_relay("odysseus", PACK, True, after=stops(lambda: self.apply("disable", engine="route")))
            config.unlink()
            self.apply("disconnect", client="odysseus")
            self.apply("stop")

    def test_frontends(self):
        self.preview("disconnect", client="webui", error=True)
        self.preview("connect", client="../bad", error=True)
        self.preview("bookmark", client="custom", port=80, error=True)
        token = self.preview("bookmark", client="custom", port=3000)["token"]
        self.cli("studio", "apply", "--data", json.dumps(dict(action="bookmark", token=token, client="custom",
                                                              port=3001)), error=True)
        self.apply("bookmark", client="custom", port=3000)
        self.assertEqual(self.status()["frontends"]["custom"]["port"], 3000)
        self.apply("install", **self.settings)
        reserved = self.root / "endpoints.json"
        reserved.write_text(json.dumps({"kiln-basalt":{"kind":"strata","port":1234}}))
        self.preview("start", error=True, **self.settings)
        reserved.unlink()
        self.apply("start", **self.settings)
        external = {"kind": "strata", "port": self.settings["port"], "key_env": "KILN_KEY"}
        (self.root / "endpoints.json").write_text(json.dumps({"local": external}))
        self.env["KILN_KEY"] = (self.store / "key").read_text()
        for client in ("librechat", "anythingllm", "lobehub", "odysseus", "webui"):
            settings = dict(client=client, model=f"local/{PACK}", port=port())
            if client == "webui":
                self.apply("benchmark", model=settings["model"])
                self.assertEqual(self.status()["history"][0]["settings"]["engine"], "strata")
            self.apply("connect", **settings)
            self.assertNotIn("key", json.dumps(self.status()["frontends"]))
            self.preview("connect", error=True, **settings)
            if client == "webui":
                self.check_relay()
                secret = self.store / client / "secret"
                saved = secret.read_bytes()
                secret.write_text("0" * 64)
                self.assertIn("identity changed", self.apply("disconnect", client=client, failure="identity"))
                secret.write_bytes(saved)
            self.apply("disconnect", client=client)
            self.assertNotIn(client, self.status()["frontends"])
        self.apply("stop")

    def test_compose_frontend(self):
        self.stack.mkdir(parents=True)
        self.env.pop("DOCKER_HOST", None)
        self.env.pop("DOCKER_CONTEXT", None)
        settings = dict(client="webui", model=f"strata/{PACK}", port=port())
        self.apply("connect", failure="daemon", **settings)
        self.apply("connect", **settings)
        self.apply("disconnect", client="webui")

    def test_legacy_registration(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        active = self.store / "active"
        key = self.store / "key"
        original_key = key.read_bytes()
        original_pid = (self.home / "pid").read_bytes()
        state = json.loads(active.read_text())
        state.pop("key_fingerprint", None)
        state["id"] = "c" * 32
        legacy = json.dumps(state)
        active.write_text(legacy)
        identity = f"kiln-basalt/{PACK}"
        inventory = json.loads(self.cli("list", "--json"))
        self.assertEqual([m["id"] for m in inventory["models"]], [identity])
        self.assertEqual(active.read_text(), legacy)
        self.assertEqual((self.home / "pid").read_bytes(), original_pid)
        self.apply("connect", client="webui", model=identity, port=port())
        self.preview("stop", error=True)
        self.apply("disconnect", client="webui")
        for mode in ("key-only", "unit-only"):
            self.cli("opencode", identity, MODE=mode)
            self.assertFalse((self.home / "received").exists())
            key.write_bytes(original_key)
            active.write_text(legacy)
        self.apply("stop")
        self.assertEqual((self.home / "stopped").read_text(), "kiln-basalt-" + state["id"] + ".service")

    def test_expired_bridge(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.cli("opencode", f"kiln-basalt/{PACK}")
        self.assertFalse((self.home / "received").exists())

    def test_failed_start(self):
        self.apply("install", **self.settings)
        self.apply("start", failure="dead", **self.settings)
        self.assertIsNone(self.status()["active"])
        self.preview("start", **self.settings)

    def test_frontend_rollback(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        settings = dict(client="webui", model=f"kiln-basalt/{PACK}", port=port())
        for failure in ("pull", "relay"):
            self.apply("connect", failure=failure, **settings)
            self.assertNotIn("webui", self.status()["frontends"] or {})
            self.assertFalse((self.store / "webui/session").exists())
            self.assertFalse((self.home / "link").exists())
            self.assertFalse((self.home / "deployment").exists())
            self.preview("stop")
        self.apply("connect", failure="cleanup", **settings)
        self.assertTrue(self.status()["frontends"]["webui"]["pending"])
        self.apply("disconnect", client="webui")
        self.apply("stop")

    def test_retry_disconnect(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.apply("connect", client="webui", model=f"kiln-basalt/{PACK}", port=port())
        session = self.store / "webui/session"
        session.unlink()
        session.mkdir()
        self.apply("disconnect", client="webui", failure="directory")
        session.rmdir()
        self.apply("disconnect", client="webui")
        self.apply("stop")

    def test_damaged_pack(self):
        self.apply("install", **self.settings)
        pack = self.store / (PACK + ".basalt")
        with pack.open("r+b") as out:
            out.write(b"!")
        plan = self.preview("install", **self.settings)
        self.assertEqual(plan["download"], ASSETS[PACK][1])
        self.assertTrue(plan["replace"])
        self.apply("install", failure="checksum", **self.settings)
        self.assertTrue(self.preview("install", **self.settings)["replace"])
        self.apply("install", **self.settings)
        self.assertEqual(self.preview("install", **self.settings)["download"], 0)

    def test_failed_stream(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        for marker in ("error", "event", "eof"):
            (self.home / marker).touch()
            self.apply("benchmark", failure=marker, model=f"kiln-basalt/{PACK}")
            self.assertFalse(self.status()["history"])
            (self.home / marker).unlink()
        self.apply("stop")

    def test_interrupted_trial(self):
        self.apply("install", **self.settings)
        for sig in (signal.SIGINT, signal.SIGTERM):
            token = self.preview("optimize", **self.settings)["token"]
            data = dict(self.settings, action="optimize", token=token)
            with subprocess.Popen([test_binary.BIN, "studio", "apply", "--data", json.dumps(data)], env=self.env,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as proc:
                self.assertEqual(json.loads(proc.stdout.readline())["stage"], "int8")
                self.assertEqual(json.loads(proc.stdout.readline())["stage"], "measure")
                proc.send_signal(sig)
                self.assertNotEqual(proc.wait(timeout=5), 0)
            self.assertIsNone(self.status()["active"])
            self.assertFalse((self.home / "pid").exists())

    def check_relay(self, client="webui", alias="selected", router=False, listed=None, decided=b'"answers"', after=None):
        folder = self.store / client
        key = json.loads((folder / "session").read_text())["key"]
        with subprocess.Popen([test_binary.BIN, "studio", "relay", "--data", client], env=self.env) as proc:
            try:
                path = folder / "socket/api"
                for _ in range(100):
                    if path.exists() or proc.poll() is not None:
                        break
                    time.sleep(0.02)
                requests = [
                    ("GET", "models", "wrong", "", b"401"),
                    ("GET", "models", key, "", (listed or alias).encode()),
                    ("POST", "chat/completions", key, '{"model":"other"}', b"400"),
                    ("POST", "chat/completions", key, json.dumps(dict(model=alias)), b'"ok":true')]
                if router:
                    requests.extend([
                        ("POST", "systemone", "wrong", "{}", b"401"),
                        ("POST", "systemone", key, "{}", b"400"),
                        ("POST", "systemone", key, '{"model":"ajax-router"}', decided)])
                else:
                    requests.append(("POST", "systemone", key, "{}", b"404"))
                for method, route, token, body, expected in requests:
                    with socket.socket(socket.AF_UNIX) as sock:
                        sock.settimeout(3)
                        sock.connect(str(path))
                        sock.sendall((f"{method} /v1/{route} HTTP/1.0\r\nAuthorization: Bearer {token}\r\n"
                                      f"Content-Length: {len(body)}\r\n\r\n{body}").encode())
                        self.assertIn(expected, sock.makefile("rb").read())
                if after:
                    after(Path(f"/proc/{proc.pid}/task/{proc.pid}/children"))
            finally:
                proc.terminate()
            self.assertEqual(proc.wait(timeout=5), 0)
            self.assertFalse(path.exists())


if __name__ == "__main__":
    simulate()

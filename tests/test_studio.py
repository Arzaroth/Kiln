#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler, HTTPServer
import http.client
import json
import signal
import os
from pathlib import Path
import socket
import subprocess
import sys
import time
import unittest

import test_binary

ASSETS = json.loads((Path(__file__).resolve().parents[1] / "crates/kiln-core/src/studio/assets.json").read_text())
PACK = "Qwen4-35B-A3B-NVFP4"
ENGINE = "basalt-rtx40"
ASSETS["source"] = ["https://codeload.github.com/FahadAlAlawi/Basalt-RTX40/tar.gz/1ed0b395ed711d4e206f1166fa55d2c88d2397e6",
                    16945196, "c4ccf7fea05684e4a41f174f519c0771aa1302d8c2652bb53b195adf749e57f3"]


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
        self.wfile.write(json.dumps(dict(data=[dict(id=PACK, context_length=8192, status="loaded")])).encode())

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
    if program == "nvidia-smi":
        print(f"RTX 4080 SUPER, {os.getenv('CAP', '8.9')}, GPU-1, 16384, 15000")
    elif program == "df":
        print("fs 1 1", 42 if mode == "full" else 123456789, "1% /")
    elif program == "curl":
        size = next(v[1] for v in ASSETS.values() if v[0] == args[-1])
        with open(args[args.index("--output") + 1], "wb") as file:
            file.truncate(size)
    elif program == "sha256sum":
        if Path(args[0]).name.startswith("kiln-"):
            print(Path(args[0]).read_text())
            return
        size = Path(args[0]).stat().st_size
        with Path(args[0]).open("rb") as file:
            damaged = file.read(1) != bytes(1)
        print("wrong" if mode == "checksum" or damaged else next(v[2] for v in ASSETS.values() if v[1] == size))
    elif program == "tar":
        if "--strip-components=1" in args:
            return
        root = Path(args[-1]) / "release"
        (root / "bin").mkdir(parents=True)
        (root / "bin/basalt").symlink_to(Path(__file__).resolve())
        (root / "pyproject.toml").touch()
    elif program == "patch":
        assert "kiln_pick" in sys.stdin.read()
    elif program == "nvcc":
        assert "-arch=sm_89" in args and "kiln_pick" in Path("kiln_pick.cu").read_text()
        Path("parity").symlink_to(Path(__file__).resolve())
    elif program == "parity":
        sys.exit(mode == "mismatch")
    elif program == "cmake":
        if "--build" in args:
            Path("bin").mkdir()
            Path("bin/basalt").write_text("compiled")
        else:
            assert "-DBASALT_MODELS=qwen4exp" in args and "-DCMAKE_CUDA_ARCHITECTURES=89" in args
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
        assert args[args.index("--alias") + 1] == PACK
        assert args[args.index("--host") + 1] == "127.0.0.1"
        if mode == "start":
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
            print("failed" if mode == "dead" else "active" if "--property=ActiveState" in args else "loaded")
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
        elif args[0] == "context":
            print("unix:///test")
        elif args[0] == "info":
            print("test")
        else:
            assert args[0] == "compose" and "--project-name" in args and "-v" not in args
            doc = json.load(sys.stdin)
            services = doc["services"]
            assert all("@sha256:" in s["image"] for s in services.values())
            assert services["chat"]["ports"][0].startswith("127.0.0.1:")
            assert "ports" not in services["link"]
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
        for cmd in "opencode df curl sha256sum tar patch nvcc cmake uv systemd-run systemctl nvidia-smi docker".split():
            path = self.home / cmd
            path.unlink(missing_ok=True)
            path.symlink_to(Path(__file__).resolve())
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

    def test_speculative_verifier(self):
        self.apply("install", engine=ENGINE, model=PACK)
        custom = dict(self.settings, spec=4, cuda=True)
        for override in [dict(spec=3), dict(spec=16), dict(engine="basalt-ada"), dict(model="Qwen3.8-FN-UD-IQ2_XS")]:
            self.preview("start", error=True, **{**custom, **override})
        self.preview("start", error=True, **custom)
        self.apply("compile", failure="mismatch", **custom)
        self.assertFalse(self.status()["cuda"])
        self.apply("compile", **custom)
        self.assertTrue(self.status()["cuda"])
        self.preview("compile", error=True, **custom)
        binary = next(self.store.glob("*/bin/kiln-*"))
        token = self.preview("start", **custom)["token"]
        binary.write_text("changed")
        self.cli("studio", "apply", "--data", json.dumps(dict(custom, action="start", token=token)), error=True)
        binary.write_text("compiled")
        self.apply("start", **custom)
        args = json.loads((self.home / "launch").read_text())
        self.assertIn(str(binary), args)
        self.assertEqual(args[args.index("--spec") + 1], "4")
        self.assertEqual(self.status()["active"]["spec"], 4)
        self.cli("gaming", "on")
        self.assertIsNone(self.status()["active"])
        self.preview("start", error=True, **custom)
        self.cli("gaming", "off")
        self.apply("start", **self.settings, spec=0)
        args = json.loads((self.home / "launch").read_text())
        self.assertEqual(args[args.index("--spec") + 1], "0")
        self.assertIn(str(binary.with_name("basalt")), args)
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
        self.cli("gaming", "on", error=True)
        self.assertFalse((self.root / "paused.json").exists())
        self.apply("disconnect", client="webui")
        self.apply("stop")
        self.assertIsNone(self.status()["active"])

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
        for client in ("librechat", "anythingllm", "lobehub", "webui"):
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

    def check_relay(self):
        folder = self.store / "webui"
        key = json.loads((folder / "session").read_text())["key"]
        with subprocess.Popen([test_binary.BIN, "studio", "relay", "--data", "webui"], env=self.env) as proc:
            try:
                path = folder / "socket/api"
                for _ in range(100):
                    if path.exists() or proc.poll() is not None:
                        break
                    time.sleep(0.02)
                for method, route, token, body, expected in [
                    ("GET", "models", "wrong", "", b"401"),
                    ("GET", "models", key, "", b"selected"),
                    ("POST", "chat/completions", key, '{"model":"other"}', b"400"),
                    ("POST", "chat/completions", key, '{"model":"selected"}', b'"ok":true')]:
                    with socket.socket(socket.AF_UNIX) as sock:
                        sock.settimeout(3)
                        sock.connect(str(path))
                        sock.sendall((f"{method} /v1/{route} HTTP/1.0\r\nAuthorization: Bearer {token}\r\n"
                                      f"Content-Length: {len(body)}\r\n\r\n{body}").encode())
                        self.assertIn(expected, sock.makefile("rb").read())
            finally:
                proc.terminate()
            self.assertEqual(proc.wait(timeout=5), 0)
            self.assertFalse(path.exists())


if __name__ == "__main__":
    simulate()

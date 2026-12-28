#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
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
        assert self.path == "/v1/chat/completions"
        request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        assert request["model"] == PACK
        self.begin()
        if request.get("stream"):
            for delta in ("reasoning_content", "content"):
                frame = {"choices": [{"delta": {delta: "test"}}]}
                self.wfile.write(b"data: " + json.dumps(frame).encode() + b"\n\n")
                time.sleep(0.005)
            self.wfile.write(b'data: {"usage":{"prompt_tokens":250,"completion_tokens":8}}\n\ndata: [DONE]\n')
        else:
            self.wfile.write(b'{"ok":true}')


def simulate():
    program = Path(sys.argv[0]).name
    home = Path.home()
    args = sys.argv[1:]
    mode = os.getenv("MODE")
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
        size = Path(args[0]).stat().st_size
        print("wrong" if mode == "checksum" else next(v[2] for v in ASSETS.values() if v[1] == size))
    elif program == "tar":
        root = Path(args[-1]) / "release"
        (root / "bin").mkdir(parents=True)
        (root / "bin/basalt").symlink_to(Path(__file__).resolve())
        (root / "pyproject.toml").touch()
    elif program == "uv":
        assert args == ["sync", "--frozen"]
    elif program == "basalt":
        assert args == ["doctor"]
        sys.exit(mode == "cuda")
    elif program == "systemd-run":
        if "relay" in args:
            return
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
            print("loaded")
        elif "-link.service" not in args[-1]:
            os.kill(int((home / "pid").read_text()), 15)
            (home / "pid").unlink()
    elif program == "docker":
        if args[0] == "context":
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
            if mode == "pull" and "up" in args:
                sys.exit(1)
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
        for cmd in "df curl sha256sum tar uv systemd-run systemctl nvidia-smi docker".split():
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
        self.apply("benchmark", model=row["id"])
        self.assertEqual(self.status()["history"][0]["tokens"], 8)
        self.apply("connect", client="webui", model=row["id"], port=port())
        self.preview("stop", error=True)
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
        self.apply("connect", failure="pull", **settings)
        self.apply("disconnect", client="webui")
        self.apply("stop")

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

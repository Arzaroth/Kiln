#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import http.client
import json
from pathlib import Path
import socket
import subprocess
import threading
import time
import unittest

import test_binary
import test_studio


class Runtime(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def answer(self, data):
        self.send_response(200)
        self.end_headers()
        self.wfile.write(data if isinstance(data, bytes) else json.dumps(data).encode())

    def do_GET(self):
        self.answer(dict(data=[dict(id=self.server.model, context_length=self.server.context, status="loaded" if self.server.loaded else "unloaded")]))

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path.endswith("/load"):
            self.server.loaded = True
            return self.answer(dict(model=self.server.model, loaded=True))
        self.server.seen.append(body)
        if self.server.broken:
            return self.send_error(500)
        if not body.get("stream"):
            return self.answer(dict(model=self.server.model, text="x" * self.server.padding))
        self.send_response(200)
        self.end_headers()
        for _ in range(20):
            self.wfile.write(b'data: {"choices":[{"delta":{"content":"x"}}]}\n\n')
            self.wfile.flush()
            time.sleep(0.002)
        self.wfile.write(b"data: [DONE]\n\n")


class Gateway(unittest.TestCase):
    cli = test_binary.Kiln.cli
    status = test_studio.Studio.status
    preview = test_studio.Studio.preview
    apply = test_studio.Studio.apply
    cleanup = test_studio.Studio.cleanup

    def setUp(self):
        test_studio.Studio.setUp(self)
        self.folder = self.root / "gateway"
        self.unit = self.home / ".config/systemd/user/kiln-gateway.service"
        self.port = test_studio.port()

    def runtime(self, model, context=32768, loaded=True):
        server = ThreadingHTTPServer(("127.0.0.1", 0), Runtime)
        server.model, server.context, server.loaded, server.broken, server.seen = model, context, loaded, False, []
        server.padding = 0
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server

    def serve(self, switch=False, extra=None, **servers):
        self.root.mkdir(parents=True, exist_ok=True)
        specs = {name: dict(kind="strata", port=server.server_port) for name, server in servers.items()}
        specs.update(extra or {})
        (self.root / "endpoints.json").write_text(json.dumps(specs))
        self.apply("gateway", port=self.port, switch=switch)
        self.key = self.cli("gateway", "key").strip()
        process = subprocess.Popen([test_binary.BIN, "gateway", "serve"], env=self.env)
        self.addCleanup(process.wait)
        self.addCleanup(process.terminate)
        for _ in range(200):
            try:
                socket.create_connection(("127.0.0.1", self.port), 1).close()
                return
            except OSError:
                time.sleep(0.02)
        self.fail("gateway did not start")

    def call(self, path="/v1/chat/completions", key=None, **data):
        connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=15)
        connection.request("POST" if data else "GET", path, json.dumps(data) if data else None,
                           {"Authorization": "Bearer " + (key or self.key)})
        reply = connection.getresponse()
        body = reply.read()
        connection.close()
        return reply, body

    def ask(self, text, model="kiln/auto", **data):
        reply, _ = self.call(model=model, messages=[dict(role="user", content=text)], **data)
        return reply.status, reply.getheader("x-kiln-model"), reply.getheader("x-kiln-reason")

    def learned(self):
        return json.loads(self.cli("gateway", "learned"))

    def test_service_lifecycle(self):
        self.cli("gateway", "key", error=True)
        self.preview("gateway", port=self.port)
        self.assertFalse(self.status()["gateway"]["enabled"])
        self.apply("gateway", port=self.port)
        text = self.unit.read_text()
        self.assertIn(" gateway serve\n", text)
        key = self.cli("gateway", "key").strip()
        self.assertNotIn(key, text + self.cli("studio", "status"))
        self.assertEqual((self.folder / "key").stat().st_mode & 0o077, 0)
        self.apply("gateway", port=self.port, switch=True)
        self.assertEqual(self.cli("gateway", "key").strip(), key)
        state = self.status()["gateway"]
        self.assertTrue(state["enabled"] and state["switch"])
        self.cli("gateway", "avoid", "--data", json.dumps(dict(task="code", model="a/b")))
        self.assertEqual(self.learned()["tasks"]["code"]["a/b"]["disliked"], 5)
        self.apply("ungateway")
        self.assertFalse(self.unit.exists())
        self.apply("gateway", failure="unit", port=self.port)
        self.assertFalse(self.unit.exists())
        self.apply("gateway", failure="any", port=80)

    def test_routes_by_context_choice_and_failure(self):
        small, large = self.runtime("small"), self.runtime("large", 262144, loaded=False)
        self.serve(small=small, large=large)
        reply, body = self.call("/v1/models")
        self.assertEqual([m["id"] for m in json.loads(body)["data"]], ["kiln/auto", "large/large", "small/small"])
        self.assertEqual(self.call("/v1/models", key="wrong")[0].status, 401)
        self.assertEqual(self.call(key="wrong", messages=[])[0].status, 401)
        self.assertEqual(self.call(model="kiln/auto")[0].status, 400)
        self.assertEqual(self.ask("hello", model="absent/model")[0], 404)
        self.assertEqual(self.ask("hello"), (200, "small/small", "ready"))
        self.assertEqual(small.seen[0]["model"], "small")
        self.assertEqual(self.ask("word " * 40000), (200, "large/large", "context"))
        self.assertTrue(large.loaded)
        self.assertGreater(self.learned()["pace"]["large/large"]["load"], 0)
        self.assertEqual(self.ask("hello there", model="large/large")[2], "requested")
        self.cli("gateway", "prefer", "--data", json.dumps(dict(task="chat", model="small/small")))
        small.broken = True
        self.assertEqual(self.ask("second try")[1], "large/large")
        self.assertEqual(self.learned()["tasks"]["chat"]["small/small"]["failed"], 1)
        large.broken = True
        self.assertEqual(self.ask("third try")[0], 502)
        self.assertEqual(json.loads((self.folder / "last").read_text())["task"], "chat")

    def test_generic_endpoints_need_an_explicit_choice(self):
        proxy = self.runtime("remote")
        self.serve(extra=dict(proxy=dict(kind="openai", port=proxy.server_port)))
        self.assertEqual(self.ask("hello")[0], 502)
        self.assertEqual(proxy.seen, [])
        self.assertEqual(self.ask("hello", model="proxy/remote")[2], "requested")

    def test_benchmarks_guide_the_first_choice(self):
        store = self.root / "studio"
        store.mkdir(parents=True)
        runs = [dict(id="one/one", rate=5, prompt_rate=100), dict(id="two/two", rate=90, prompt_rate=4000)]
        (store / "history").write_text(json.dumps(runs))
        self.serve(one=self.runtime("one"), two=self.runtime("two"))
        self.assertEqual(self.ask("hello")[1:], ("two/two", "fastest"))
        status = json.loads(self.cli("gateway", "status"))
        self.assertEqual((status["enabled"], status["last"]["model"]), (True, "two/two"))

    def test_reads_requests_made_of_parts(self):
        small, large = self.runtime("small"), self.runtime("large", 262144)
        self.serve(small=small, large=large)
        task = lambda: self.status()["gateway"]["last"]["task"]
        part = lambda text: dict(type="text", text=text)
        self.assertEqual(self.ask([part("word " * 40000)])[1:], ("large/large", "context"))
        self.assertEqual(task(), "long")
        self.ask([part("fix this"), part("def main(): pass")])
        self.assertEqual(task(), "code")
        self.ask([part("describe"), dict(type="image_url", image_url=dict(url="data:,"))])
        self.assertEqual(task(), "vision")
        self.assertEqual(self.ask(None)[0], 200)
        self.assertEqual(task(), "chat")

    def test_reports_refused_feedback(self):
        self.serve(one=self.runtime("one"))
        (self.folder / "key").write_text("outdated")
        problem = self.cli("gateway", "prefer", "--data", json.dumps(dict(task="chat", model="one/one")), error=True)
        self.assertIn("refused the feedback", problem)
        self.assertEqual(self.learned()["tasks"], {})

    def test_learns_speed_and_preferences_without_content(self):
        one, two = self.runtime("one"), self.runtime("two")
        self.serve(one=one, two=two)
        self.assertEqual(self.ask("private question", stream=True)[1], "one/one")
        for _ in range(100):
            if self.learned()["pace"].get("one/one", {}).get("rate"):
                break
            time.sleep(0.02)
        self.assertGreater(self.learned()["pace"]["one/one"]["rate"], 20)
        self.ask("private question")
        self.assertGreater(self.learned()["tasks"]["chat"]["one/one"]["disliked"], 0)
        self.assertEqual(self.status()["gateway"]["last"]["model"], "two/two")
        for path in self.folder.iterdir():
            self.assertNotIn("private", path.read_text())
        self.cli("gateway", "prefer", "--data", json.dumps(dict(task="poetry", model="two/two")), error=True)
        self.cli("gateway", "prefer", "--data", json.dumps(dict(task="chat", model="two/two")))
        self.assertGreater(self.learned()["tasks"]["chat"]["two/two"]["liked"], 4)
        self.ask("long question " * 200)
        self.assertEqual(self.learned()["tasks"]["chat"]["two/two"]["ok"], 2)
        self.cli("gateway", "forget")
        self.assertEqual(self.learned()["tasks"], {})
        chosen = self.ask("long question " * 200)[1]
        self.assertEqual(self.learned()["tasks"]["chat"][chosen]["disliked"], 0)
        one.padding = two.padding = 33 << 20
        self.assertEqual(self.ask("hello again")[0], 502)
        token = self.preview("ungateway")["token"]
        one.padding = two.padding = 0
        self.ask("write code", model="one/one")
        self.cli("studio", "apply", "--data", json.dumps(dict(action="ungateway", token=token)))
        self.assertEqual(self.call("/kiln/feedback", operation="prefer", task="chat", model="../x")[0].status, 400)

    def test_switch_candidates_keep_their_saved_context(self):
        self.apply("install", **self.settings)
        self.apply("start", **self.settings)
        self.apply("stop")
        self.serve(switch=True, roomy=self.runtime("roomy", 16384))
        self.assertEqual(self.ask("word " * 9600), (200, "roomy/roomy", "context"))
        self.assertIsNone(self.status()["active"])
        self.assertEqual(self.ask("hello", model=f"kiln-basalt/{test_studio.PACK}")[0], 200)
        self.assertEqual(self.status()["active"]["context"], self.settings["context"])
        self.apply("stop")

    def test_switches_engines_when_allowed(self):
        settings = self.settings
        self.apply("install", **settings)
        model = f"kiln-basalt/{test_studio.PACK}"
        self.serve(switch=True)
        reply, body = self.call("/v1/models")
        self.assertIn(model, [m["id"] for m in json.loads(body)["data"]])
        status, chosen, _ = self.ask("hello")
        self.assertEqual((status, chosen), (200, model))
        self.assertEqual(self.status()["active"]["model"], test_studio.PACK)
        self.assertEqual(self.status()["active"]["profile"], "auto")
        self.apply("stop")


if __name__ == "__main__":
    unittest.main()

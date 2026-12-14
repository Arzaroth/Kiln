import io
import json
import subprocess
from unittest.mock import patch

import test_core
from kiln import config, runtime as rt, wire

CURRENT = {name: dict(id="123456789abc", running=True) for name in ("ollama", "litellm", "strata")}


class RuntimeTests(test_core.Sandbox):
    def setUp(self):
        super().setUp()
        config().mkdir(parents=True)
        self.enterContext(patch.object(rt, "services", return_value=CURRENT))
        self.output = self.enterContext(patch.object(rt, "output", return_value=json.dumps({
            "snapshot": {"model": {"id": "test-q", "loaded": True, "context": 8192}}
        })))

    @staticmethod
    def answer(spec, path, *args, **kwargs):
        return {
            "/api/tags": {"models": [{"name": "a:latest"}, {"name": "b:2"}, {"name": "hosted", "remote_host": "external"},
                                      {"name": "m:cloud"}, {"name": "--help"}]},
            "/api/ps": {"models": [{"name": "a:latest", "size_vram": 2048}]},
            "/v1/models": {"data": [{"id": "local"}]}
        }.get(path, {})

    @patch.object(rt, "query", side_effect=answer)
    def test_inventory(self, query):
        (config() / "endpoints.json").write_text(json.dumps({"studio": {"kind": "lmstudio", "port": 1234}}))
        result = rt.inventory()
        self.assertEqual([x["id"] for x in result["models"]],
                         ["ollama/a:latest", "ollama/b:2", "strata/test-q", "studio/local"])
        first = result["models"][0]
        self.assertTrue(first["contention"])
        self.assertEqual(first["vram"], 2048)
        self.assertNotIn("remove", result["models"][-1]["actions"])
        query.side_effect = ValueError()
        self.assertEqual(rt.inventory()["errors"], ["ollama", "studio"])
        (config() / "endpoints.json").write_text('{"bad":{"kind":"external"}}')
        with self.assertRaises(rt.Error):
            rt.inventory()

    @patch.object(rt, "query", side_effect=answer)
    def test_mutations(self, query):
        for action, model, route in [
                ("unload", "a:latest", "/api/generate"), ("load", "b:2", "/api/generate"),
                ("pull", "new:q4", "/api/pull"), ("remove", "a:latest", "/api/delete")]:
            rt.manage(action, "ollama/" + model)
            self.assertEqual(query.call_args.args[1], route)
            self.assertEqual(query.call_args.args[2]["model"], model)
        path = self.home / "Modelfile"
        path.write_text("FROM local")
        rt.manage("create", "ollama/demo", path, "q4_0")
        self.assertEqual(self.output.call_args.kwargs["data"], b"FROM local")
        for action, name in [("load", "ollama/a:latest"), ("create", "ollama/demo"),
                             ("remove", "strata/test-q"), ("pull", "ollama/../a"), ("pull", "fake/a")]:
            with self.assertRaises(rt.Error):
                rt.manage(action, name)

    @patch.object(rt, "query")
    def test_strata_controls(self, query):
        for loaded, action in [(False, "load"), (True, "unload")]:
            model = {"id": "test-q", "loaded": loaded, "context": 8192}
            self.output.return_value = json.dumps({"snapshot": {"model": model}})
            query.return_value = {"model": "test-q", "loaded": not loaded}
            rt.manage(action, "strata/test-q")
            query.assert_called_once_with({"kind": "strata", "container": CURRENT["litellm"]["id"]},
                                          "/v1/" + action, {"model": "test-q"}, timeout=600)
            query.reset_mock()
        for action, target in [("load", "test-q"), ("remove", "test-q"), ("unload", "stale"), ("pi", "test-q")]:
            with self.assertRaises(rt.Error):
                rt.manage(action, "strata/" + target)
        query.assert_not_called()
        for reply in [{"model": "other", "loaded": False}, {"model": "test-q", "loaded": True}, None]:
            query.return_value = reply
            with self.assertRaisesRegex(rt.Error, "did not confirm"):
                rt.manage("unload", "strata/test-q")

    def test_transport(self):
        with patch.object(subprocess, "Popen") as start:
            proc = start.return_value.__enter__.return_value
            proc.returncode = 0
            proc.communicate.return_value = b'200\n{"ok":1}', None
            self.assertEqual(rt.query({"kind": "ollama", "container": "instance"}, "/api/tags"), {"ok": 1})
            self.assertEqual(start.call_args.args[0][:4], ["docker", "exec", "-i", "instance"])
            proc.communicate.return_value = b'409\n{"error":{"type":"model_busy"}}', None
            with self.assertRaisesRegex(rt.Error, "Strata is busy"):
                rt.query(dict(kind="strata", container="instance"), "/v1/unload", {"model": "test-q"})
            proc.communicate.return_value = b"503\nunavailable", None
            with self.assertRaises(rt.Error):
                rt.query(dict(port=1234), "/api/ps", {"model": "a"})
            proc.communicate.side_effect = subprocess.TimeoutExpired("docker", 3)
            with self.assertRaises(rt.Error):
                rt.query(dict(port=1234), "/api/ps")
            proc.kill.assert_called_once()

    @patch("http.client.HTTPConnection")
    def test_methods(self, http):
        connection = http.return_value
        response = connection.getresponse.return_value
        response.status = 200
        for method, path, body in [("GET", "/api/tags", b""), ("DELETE", "/api/delete", b"{}"),
                                   ("POST", "/v1/chat/completions", b"{}")]:
            response.read1.side_effect = [b"a", b"b", b""]
            stream = io.BytesIO()
            with patch.dict("os.environ", STRATA_API_KEY="test"):
                wire.request("strata", path, body, stream)
            self.assertEqual(stream.getvalue(), b"200\nab")
            self.assertEqual(connection.request.call_args.args[0], method)
            self.assertEqual(connection.request.call_args.args[3]["Authorization"], "Bearer test")

    @patch.object(rt, "query", side_effect=answer)
    def test_profile(self, query):
        path = config() / "models"
        path.mkdir()
        (path / "Modelfile.demo").write_text("FROM local")
        (config() / "profiles.json").write_text(json.dumps({
            "ollama/a:latest": {"context": 8192, "modelfile": "Modelfile.demo", "label": "Custom"},
            "ollama/b:2": {"modelfile": "../.env"}
        }))
        spec, item = rt.target("ollama/a:latest", "opencode")
        self.assertEqual((item["context"], item["label"]), (8192, "Custom"))
        rt.manage("create", "ollama/a:latest")
        self.assertEqual(self.output.call_args.kwargs["data"], b"FROM local")
        with self.assertRaises(rt.Error):
            rt.manage("create", "ollama/b:2")

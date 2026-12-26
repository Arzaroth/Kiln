from contextlib import redirect_stdout
import io
from http.client import IncompleteRead
import json
from pathlib import Path
import runpy
import sys
from types import SimpleNamespace
import unittest
from unittest.mock import patch, MagicMock

HELPERS = Path(__file__).resolve().parents[1] / "crates/kiln-core/helpers"


class Helpers(unittest.TestCase):
    @patch("http.client.HTTPConnection")
    def test_wire(self, http):
        connection = http.return_value
        response = connection.getresponse.return_value
        response.status = 200
        response.length = 0
        for method, path, body, mode in [("GET", "/api/tags", b"", ""),
                                         ("DELETE", "/api/delete", b"{}", ""),
                                         ("POST", "/v1/chat/completions", b"{}", ""),
                                         ("POST", "/api/blobs/digest", b"GGUF", "4"),
                                         ("POST", "/api/pull", b"{}\n", "live")]:
            response.read1.side_effect = [b"a", b"b", b""]
            stream = io.BytesIO()
            with patch.dict("os.environ", STRATA_API_KEY="test"), patch("threading.Thread") as thread, \
                    patch("sys.stdin", SimpleNamespace(buffer=io.BytesIO(body))), \
                    patch("sys.stdout", SimpleNamespace(buffer=stream)), \
                    patch("sys.argv", ["wire", "strata", path, mode]):
                runpy.run_path(str(HELPERS / "wire.py"), run_name="__main__")
                if mode == "live":
                    thread.return_value.start.assert_called_once()
                    with patch("os.read", return_value=b""), patch("os._exit") as stop:
                        thread.call_args.kwargs["target"]()
                        stop.assert_called_with(1)
            self.assertEqual(stream.getvalue(), b"200\nab")
            self.assertEqual(connection.request.call_args.args[0], method)
            self.assertEqual(connection.request.call_args.args[3]["Authorization"], "Bearer test")

    @patch("http.client.HTTPConnection")
    def test_ollama_does_not_receive_a_strata_key(self, http):
        http.return_value.getresponse.return_value.read1.return_value = b""
        http.return_value.getresponse.return_value.length = 0
        wire = runpy.run_path(str(HELPERS / "wire.py"))
        with patch.dict("os.environ", STRATA_API_KEY="test"):
            wire["request"]("ollama", "/api/tags", b"", io.BytesIO())
        self.assertNotIn("Authorization", http.return_value.request.call_args.args[3])
        http.return_value.getresponse.return_value.length = 5
        with self.assertRaises(IncompleteRead):
            wire["request"]("ollama", "/api/tags", b"", io.BytesIO())
        with self.assertRaises(KeyError):
            wire["request"]("1234", "/v1/models", b"", io.BytesIO())

    @patch("http.client.HTTPConnection")
    def test_route(self, http):
        for expected, name in [(0, "demo"), (1, "other")]:
            http.return_value.getresponse.return_value = io.BytesIO(b'{"data":[{"id":"demo"}]}')
            with patch.dict("os.environ", LITELLM_MASTER_KEY="test"), patch("sys.argv", ["route", name]), \
                    self.assertRaises(SystemExit) as result:
                runpy.run_path(str(HELPERS / "route.py"))
            self.assertEqual(result.exception.code, expected)

    def test_catalog(self):
        module = MagicMock()
        catalog = module.Catalog.return_value
        catalog.rows.return_value = [SimpleNamespace(family="demo", family_title="Demo", model="Q2", download_gb=8,
            installed=False, disk_need_gb=9, memory_gb=8, offered=True, custom=False)]
        catalog.model_name_of.return_value = "demo-q"
        catalog.kv_gb.return_value = 1
        catalog.contexts_for.return_value = [4096]
        with patch.dict(sys.modules, {"strata_cli.launch.catalog": module}), redirect_stdout(io.StringIO()) as out:
            runpy.run_path(str(HELPERS / "strata.py"))
        row = json.loads(out.getvalue())[0]
        self.assertEqual((row["model"], row["installed"]), ("demo-q", False))

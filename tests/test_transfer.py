import io
import json
from types import SimpleNamespace
from unittest.mock import patch, MagicMock

from kiln import transfer as t, wire
from test_core import Sandbox


class TransferTests(Sandbox):
    def setUp(self):
        super().setUp()
        self.log = self.enterContext(patch("sys.stdout", new_callable=io.StringIO))
        self.start = self.enterContext(patch.object(t.runtime, "transport"))
        self.proc = self.start.return_value.__enter__.return_value
        self.proc.poll.return_value = None

    def test_pull(self):
        self.proc.stdout = io.BytesIO(b'200\n{"total":20,"completed":5}\n{"status":"success"}\n')
        t.stream({}, "/api/pull", {"model": "q"})
        self.assertEqual(json.loads(self.log.getvalue())["completed"], 5)
        for data in [b"500\n", b'200\n{"error":"private"}\n', b"200\n"]:
            self.proc.stdout = io.BytesIO(data)
            with self.assertRaises(t.Error):
                t.stream({}, "/api/pull", {})
            self.proc.kill.assert_called()

    def test_file(self):
        path = self.home / "a.gguf"
        path.write_bytes(b"GGUF")
        self.proc.stdout = io.BytesIO(b'201\n200\n{"status":"success"}\n')
        t.import_gguf({}, "test", path)
        self.assertEqual(self.start.call_args_list[0].args[2], "4")
        self.assertEqual(self.start.call_args.args[1], "/api/create")
        self.assertIn(b"model.gguf", self.proc.stdin.write.call_args.args[0])

    @patch.object(wire, "request")
    @patch.object(wire.threading, "Thread")
    def test_modes(self, thread, request):
        with patch("sys.stdin", SimpleNamespace(buffer=io.BytesIO(b"payload\n"))), patch("sys.stdout"):
            wire.main("ollama", "/api/pull", "live")
            thread.return_value.start.assert_called_once()
            wire.main("ollama", "/api/blobs/sha", "10")
            self.assertEqual(request.call_args.args[-1], "10")
        with patch("os.read", return_value=b""), patch("os._exit") as stop:
            wire.watch_parent()
            stop.assert_called_with(1)

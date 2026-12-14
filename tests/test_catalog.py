import io
import json
import struct
from unittest.mock import patch

from kiln import catalog as cat, fit
from test_core import Sandbox


class CatalogTests(Sandbox):
    @patch.object(cat, "urlopen")
    def test_search(self, get):
        get.return_value = io.BytesIO(b'<a href="/library/demo"><a href="/library/demo"><a href="/library/../x">')
        self.assertEqual(cat.search("ollama", "a b"), ["demo"])
        self.assertTrue(get.call_args.args[0].endswith("a%20b"))
        get.return_value = io.BytesIO(b'[{"id":"test/q"},{"id":"a/b","gated":"manual"}]')
        self.assertEqual(cat.search("hf", ""), ["test/q"])
        get.side_effect = OSError()
        with self.assertRaisesRegex(cat.Error, "connectivity"):
            cat.search("ollama", "demo")
        get.side_effect = None
        get.return_value = io.BytesIO(bytes(4194305))
        for source, term in [("hf", "test"), ("local", "demo"), ("hf", "a\n")]:
            with self.assertRaises(cat.Error):
                cat.search(source, term)

    @patch.object(cat, "fetch")
    def test_variants(self, fetch):
        links = '<a href="/library/demo:4b"><a href="/library/demo:4b-cloud">'
        files = json.dumps({"siblings": [{"rfilename": name} for name in
            ["mmproj.gguf", "q.gguf", "../x.gguf", "q-00001-of-00002.gguf", "README"]]})
        manifest = json.dumps({"layers": [{"size": fit.GIB, "digest": "a",
                                          "mediaType": "application/vnd.ollama.image.model"}]})
        for source, name, tag, page in [("ollama", "demo", "4b", links), ("hf", "a/b", "q.gguf", files)]:
            fetch.side_effect = [page, page, manifest] + (["{}"] if source == "hf" else []) + [page, page, '{"layers":[]}']
            self.assertEqual(cat.variants(source, name), [tag])
            self.assertEqual(cat.remote(source, name, tag)["size"], 1)
            for value in ["gone", tag]:
                with self.assertRaises(cat.Error):
                    cat.remote(source, name, value)
        with self.assertRaises(cat.Error):
            cat.variants("hf", "a/../b")

    @patch.object(cat.stack, "output")
    def test_strata(self, output):
        output.return_value = json.dumps([dict(family="qwen", variant="Q2_0", model="qwen-q2_0",
                                              size=10, disk=11, weights=5)])
        self.assertEqual(cat.strata("abc")[0]["disk"], 11e9 / fit.GIB)

    def test_context_and_limits(self):
        path = self.home / "demo.gguf"
        path.write_bytes(b"bad")
        with self.assertRaises(cat.Error):
            fit.gguf_metadata(path)["kv"]
        fields = {"block_count": 32, "attention.head_count": 32, "attention.head_count_kv": 8, "embedding_length": 4096}
        path.write_bytes(b"GGUF" + b"".join(b"." + name.encode() + struct.pack("<II", 4, n) for name, n in fields.items()))
        rate = fit.gguf_metadata(path)["kv"]
        self.assertEqual(rate, 131072)
        with patch.object(fit, "output", side_effect=["1234\n8192", "fs 1 2 10485760 10% /data"]):
            free = fit.capacity("strata", "abc")
        self.assertEqual((free["gpu"], free["disk"]), (8, 10))
        with patch.object(fit, "output", side_effect=cat.Error()):
            self.assertIsNone(fit.capacity("ollama", "abc")["disk"])
        def plan(size, ctx=8192, **kw):
            return fit.estimate(dict(size=size, **kw), ctx, dict(free, ram=12))
        self.assertEqual(plan(3, kv=rate)["cache"], 1)
        self.assertEqual(plan(3, limit=4096)["verdict"], "contextHigh")
        self.assertEqual(plan(3)["verdict"], "gpuFit")
        self.assertEqual(plan(3, 65536)["verdict"], "splitFit")
        self.assertEqual(plan(3, 262144)["verdict"], "memoryLow")
        self.assertEqual(plan(11)["verdict"], "diskLow")
        self.assertEqual(plan(None)["verdict"], "unknownFit")
        self.assertEqual(fit.estimate({"size": 2}, 8192, dict(free, ram=10, gpu=None))["verdict"], "ramFit")

    @patch.object(cat, "fetch")
    def test_published_dimensions(self, fetch):
        model = dict(num_hidden_layers=34, num_attention_heads=8, num_key_value_heads=4,
                     hidden_size=2560, head_dim=256, max_position_embeddings=131072)
        fetch.return_value = json.dumps({"text_config": model})
        expected = cat.metadata("user/demo", "q.gguf", "", True)
        self.assertEqual(expected, {"kv": 139264, "limit": 131072})
        fields = {"general.architecture":"demo", "general.file_type":"Q4_K_M", "demo.block_count":34,
                  "demo.attention.head_count_kv":4, "demo.attention.key_length":256,
                  "demo.attention.value_length":256, "demo.context_length":131072}
        fetch.return_value = "".join(f'<div>{k}</div> <div class="v">{v}</div>' for k, v in fields.items())
        data = cat.metadata("demo", "4b", "sha256:" + "a" * 64, False)
        self.assertEqual(data, dict(expected, quant="Q4_K_M"))
        fetch.side_effect = OSError()
        self.assertEqual(cat.metadata("a/b", "q.gguf", "", True), {})

import io
import json
from unittest.mock import patch

from kiln import acquire as ac, cli, config
from test_core import Sandbox
from test_reconfigure import COMPOSE, ROUTES

CURRENT = {k: dict(id=k, running=True) for k in ("strata", "ollama", "litellm")}
STRATA = dict(family="q", title="Qwen", variant="Q2", model="q-q2", size=6, contexts=[8192])
DATA = dict(runtime="ollama", name="demo", variant="4b", source="ollama", context=8192)


class AcquireTests(Sandbox):
    def setUp(self):
        super().setUp()
        folder = config() / "stack"
        folder.mkdir(parents=True)
        (folder / "compose.yaml").write_text(COMPOSE)
        (folder / "litellm.yaml").write_text(ROUTES)
        self.file = self.home / "Modelfile"
        self.log = self.enterContext(patch("sys.stdout", new_callable=io.StringIO))
        self.enterContext(patch.object(ac.stack, "services", return_value=CURRENT))
        self.enterContext(patch.object(ac.stack, "manifest"))
        self.free = self.enterContext(patch.object(ac.fit, "capacity", return_value=dict(ram=10, gpu=6, disk=20)))
        self.enterContext(patch.object(ac.catalog, "strata", return_value=[STRATA]))
        self.enterContext(patch.object(ac.catalog, "remote", return_value={"model":"demo:4b","size":3}))
        self.apply = self.enterContext(patch.object(ac.reconfigure, "apply"))
        self.stream = self.enterContext(patch.object(ac.transfer, "stream"))

    def test_browse(self):
        cli.main(["catalog", "engines"])
        self.assertEqual(json.loads(self.log.getvalue()), ["ollama", "strata"])
        data = dict(DATA, runtime="strata", source="strata", query="we", name="q · Qwen")
        self.assertEqual(ac.browse(data, "search", CURRENT), [data["name"]])
        self.assertEqual(ac.browse(data, "variants", CURRENT), ["Q2"])
        with patch.object(ac.catalog, "search"), patch.object(ac.catalog, "variants"):
            ac.browse(dict(DATA, query="a"), "search", CURRENT)
            ac.browse(DATA, "variants", CURRENT)
        for key in [dict(runtime="litellm"), dict(context=1), dict(runtime="strata", variant="bad")]:
            with self.assertRaises(ac.Error):
                ac.plan(dict(DATA, **key), CURRENT)

    def test_install(self):
        ac.run("preview", DATA)
        token = json.loads(self.log.getvalue())["token"]
        ac.run("install", dict(DATA, token=token))
        self.stream.assert_called_once()
        self.apply.assert_not_called()
        with self.assertRaisesRegex(ac.Error, "changed"):
            ac.run("install", dict(DATA, token=token, context=32768))
        self.free.return_value["disk"] = 1
        with self.assertRaisesRegex(ac.Error, "disk"):
            ac.install(DATA, token, CURRENT)
        with patch.object(ac.fcntl, "flock", side_effect=BlockingIOError()), self.assertRaises(ac.Error):
            ac.run("install", dict(DATA, token=token))
        with patch.object(ac, "install", side_effect=KeyboardInterrupt), self.assertRaises(ac.Error):
            ac.run("install", dict(DATA, token=token))

    def test_strata(self):
        data = dict(DATA, runtime="strata", source="strata", name="q", variant="Q2", webui=True)
        summary, spec, edits = ac.plan(data, CURRENT)
        self.assertEqual(summary["alias"], "kiln-q-q2")
        ac.install(data, summary["token"], CURRENT)
        self.assertEqual([x.args[0] for x in self.apply.call_args_list], ["strata", "litellm"])
        self.stream.assert_not_called()
        self.apply.side_effect = [None, ac.Error()]
        with self.assertRaisesRegex(ac.Error, "Model installed"):
            ac.install(data, summary["token"], CURRENT)
        with self.assertRaisesRegex(ac.Error, "8K"):
            ac.plan(dict(data, context=16384), CURRENT)
        with patch.object(ac.runtime, "endpoints", return_value={"other":dict(kind="ollama",port=1122)}):
            with self.assertRaises(ac.Error):
                ac.plan(dict(DATA, runtime="other", webui=True), CURRENT)

    @patch.object(ac.runtime, "manage")
    @patch.object(ac.runtime, "discover")
    @patch.object(ac.transfer, "import_gguf")
    def test_import(self, upload, discover, manage):
        data = dict(DATA, path=str(self.file), source="file")
        with self.assertRaises(ac.Error):
            ac.plan(data, CURRENT)
        self.file.write_text("FROM local\nSYSTEM test")
        for spec in [{}, dict(container="ollama")]:
            with self.assertRaises(ac.Error):
                ac.local(data, spec)
        discover.return_value = [dict(model="local:latest", size=1024)]
        preview = ac.plan(data, CURRENT)[0]
        self.assertEqual(preview["base"], "local:latest")
        ac.install(data, preview["token"], CURRENT)
        manage.assert_called_once_with("create", "ollama/demo:latest", self.file)
        self.file.write_text("FROM local\nADAPTER /etc/passwd")
        with self.assertRaises(ac.Error):
            ac.plan(data, CURRENT)
        self.file.write_bytes(b"GGUF")
        data["source"] = "gguf"
        preview = ac.plan(data, CURRENT)[0]
        ac.install(data, preview["token"], CURRENT)
        upload.assert_called_once()

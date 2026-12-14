from unittest.mock import patch
import yaml

from kiln import config, reconfigure as rc
from test_core import Sandbox

COMPOSE = """services:
  strata:
    environment:
      FAMILY: qwen
      MODEL: old
      CONTEXT: 8k
      API_KEY: ${STRATA_API_KEY:?}
"""
ROUTES = """model_list:
  - model_name: existing
    litellm_params: {model: original}
"""
CURRENT = {k: dict(id="instance", running=True, health="running") for k in ("strata", "litellm")}


@patch.object(rc.stack, "services", return_value=CURRENT)
class ChangeTests(Sandbox):
    def test_select(self, services):
        result = rc.select(COMPOSE, "coder", "IQ2", 8192)
        self.assertIn('MODEL: "IQ2"', result)
        self.assertIn('API_KEY: ${STRATA_API_KEY:?}', result)
        for text in ["{}", COMPOSE + "      MODEL_PATH: /data/model\n"]:
            with self.assertRaises(rc.Error):
                rc.select(text, "q", "test", 8192)

    def test_routes(self, services):
        for engine in ("strata", "ollama"):
            added = rc.add_route(ROUTES, "new", engine, "q")
            self.assertEqual(len(yaml.safe_load(added)["model_list"]), 2)
            self.assertIn("http://" + engine, added)
        for text in (added, "model_list: []"):
            with self.assertRaises(rc.Error):
                rc.add_route(text, "new", "ollama", "q")

    def test_ready(self, services):
        with patch.object(rc.stack, "output"), patch.object(rc.runtime, "query", return_value={"model":"demo"}):
            self.assertTrue(rc.ready("litellm", "demo"))
            self.assertTrue(rc.ready("strata", "demo"))
        with patch.object(rc.stack, "output", side_effect=rc.Error()):
            self.assertFalse(rc.ready("litellm", "demo"))
        services.return_value = {"strata": dict(running=False)}
        with self.assertRaises(rc.Error):
            rc.ready("strata", "demo")

    @patch.object(rc, "report")
    @patch.object(rc.stack, "compose")
    @patch.object(rc, "ready")
    def test_replacement(self, ready, compose, report, services):
        path = config() / "stack/compose.yaml"
        path.parent.mkdir(parents=True)
        path.write_text("before")
        def apply():
            rc.apply("strata", "before", "after", "model", "instance")
        with patch("time.sleep"):
            ready.return_value = False
            with self.assertRaises(rc.Error):
                apply()
        self.assertEqual(path.read_text(), "before")
        self.assertEqual(compose.call_count, 2)
        ready.return_value = True
        apply()
        self.assertEqual(path.read_text(), "after")
        self.assertEqual(path.with_suffix(".yaml.kiln-backup").read_text(), "before")
        with self.assertRaises(rc.Error):
            apply()
        path.write_text("before")
        ready.side_effect = KeyboardInterrupt
        with self.assertRaises(KeyboardInterrupt):
            apply()
        self.assertEqual(path.read_text(), "before")

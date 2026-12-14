import json
from pathlib import Path
import subprocess
from unittest.mock import patch

import test_core
from kiln import config, stack


class StackTests(test_core.Sandbox):
    def setUp(self):
        super().setUp()
        self.source = self.home / "original"
        self.source.mkdir()
        (self.source / "compose.yaml").write_text("name: test")
        (self.source / ".env").write_text("TEST=private")
        (self.source / "litellm.yaml").write_text("""
model_list:
  - model_name: fast
    litellm_params: {model: ollama_chat/demo, api_key: private}
  - model_name: backup
    model_info: {hidden: true}
router_settings:
  fallbacks: [{fast: [backup]}]
""")

    def compose(self, directory, *args):
        return json.dumps({"services": {"litellm": {"volumes": [
            {"type": "bind", "source": str(directory / "litellm.yaml")}]}}})

    def test_move(self):
        self.assertEqual(stack.routes(), [])
        before = (self.source / "litellm.yaml").stat().st_ino
        with patch.object(stack, "compose", self.compose):
            path = stack.adopt(self.source)
            self.assertEqual((path / "litellm.yaml").stat().st_ino, before)
            self.assertEqual((self.source / ".env").read_text(), "TEST=private")
            self.assertEqual(stack.routes(), [{"name": "fast", "model": "ollama_chat/demo", "fallbacks": ["backup"]}])
            with self.assertRaises(stack.Error):
                stack.adopt(self.source)

    def test_invalid_moves(self):
        good = {"services": {}}
        for replies in [[{"services": {"unknown": {}}}], [good, {}], [good, good, {}]]:
            with patch.object(stack, "manifest", side_effect=replies), self.assertRaises(stack.Error):
                stack.adopt(self.source)
            self.assertFalse((config() / "stack").exists())
            self.assertFalse((self.source / ".env").is_symlink())
        (self.source / ".env.example").symlink_to(".env")
        with patch.object(stack, "compose", self.compose), self.assertRaises(stack.Error):
            stack.adopt(self.source)
        with patch.object(stack, "compose", return_value=self.compose(Path("/other"))), self.assertRaises(stack.Error):
            stack.adopt(self.source)

    def test_command(self):
        self.assertEqual(stack.output("printf", "hello"), "hello")
        with self.assertRaises(stack.Error):
            stack.output("false", "secret")
        with patch("subprocess.run", side_effect=subprocess.TimeoutExpired("docker", 3)), self.assertRaises(stack.Error):
            stack.output("docker", "ps")

    def test_inventory_and_gaming(self):
        self.assertEqual(stack.services(), {})
        (config() / "stack").mkdir(parents=True)
        items = [dict(ID=str(i)*12, Service=name, Health="healthy", State="running")
                 for i, name in enumerate(["ollama", "strata", "litellm", "open-webui", "other"])]
        items[3]["Publishers"] = [dict(TargetPort=8080, PublishedPort=8081, URL="0.0.0.0")]
        with patch.object(stack, "output", return_value="\n".join(map(json.dumps, items))) as run:
            current = stack.services()
            self.assertEqual(current["open-webui"]["url"], "http://127.0.0.1:8081")
            self.assertNotIn("other", current)
            stack.gaming("on", current)
            self.assertEqual(run.call_count, 3)
            with self.assertRaises(stack.Error):
                stack.gaming("on", current)
            current["ollama"]["running"] = False
            current["strata"]["id"] = "changed"
            stack.gaming("off", current)
            run.assert_called_with("docker", "start", "0"*12, timeout=150)
            self.assertEqual(run.call_count, 4)
            with self.assertRaises(stack.Error):
                stack.control("stop", "other", current)

    def test_failed_switch_restores_previous_service(self):
        current = {"ollama": {"running": True}, "strata": {"running": False}}
        with patch.object(stack, "control", side_effect=[None, stack.Error("failed"), None]) as run:
            with self.assertRaises(stack.Error):
                stack.switch("strata", current)
            self.assertEqual([x.args[:2] for x in run.call_args_list],
                             [("stop", "ollama"), ("start", "strata"), ("start", "ollama")])

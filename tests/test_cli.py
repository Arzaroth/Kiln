import io
import json
from unittest.mock import patch

import test_core
from kiln import cli


class Commands(test_core.Sandbox):
    def setUp(self):
        super().setUp()
        self.out = self.enterContext(patch("sys.stdout", new_callable=io.StringIO))
        self.err = self.enterContext(patch("sys.stderr", new_callable=io.StringIO))

    def test_idle(self):
        self.assertEqual(cli.main(["list", "--json"]), 0)
        self.assertEqual(json.loads(self.out.getvalue())["services"], {})
        self.assertEqual(cli.main(["routes"]), 0)
        self.assertEqual(cli.main(["webui"]), 1)
        self.assertEqual(cli.main(["switch", "strata"]), 1)
        self.assertEqual(cli.main(["adopt", "/missing"]), 1)
        self.assertEqual(cli.main(["stop", "ollama", "--expected-id", "old"]), 1)
        with self.assertRaises(SystemExit):
            cli.main(["remove", "ollama/demo"])
        with self.assertRaises(SystemExit):
            cli.main(["deploy", "ollama"])

    def test_actions(self):
        with patch.object(cli, "stack") as stack:
            stack.SERVICES = ("ollama", "strata", "open-webui", "litellm")
            stack.services.return_value = {"ollama": {"running": True}, "strata": {"running": False},
                                           "open-webui": {"url": "http://127.0.0.1:8080"}}
            for command in ["switch strata", "stop ollama", "gaming on", "update ollama --apply", "adopt ."]:
                self.assertEqual(cli.main(command.split()), 0)
            stack.switch.assert_called_once()
            self.assertEqual(stack.control.call_count, 1)
            self.assertIn("--no-deps", stack.compose.call_args.args)
            stack.adopt.assert_called_once()
            with patch("subprocess.call", return_value=0) as browser:
                self.assertEqual(cli.main(["webui"]), 0)
                browser.assert_called_once_with(["xdg-open", "http://127.0.0.1:8080"])
        with patch.object(cli.runtime, "manage") as manage:
            self.assertEqual(cli.main(["load", "ollama/a"]), 0)
            manage.assert_called_once_with("load", "ollama/a", None, None)
        with patch.object(cli.clients, "launch", return_value=0) as launch:
            self.assertEqual(cli.main(["opencode", "strata/demo"]), 0)
            launch.assert_called_once_with("opencode", "strata/demo")

    def test_listing(self):
        with patch.object(cli.runtime, "inventory", return_value=dict(services={"test": {"health": "healthy"}},
                models=[dict(id="demo/q", loaded=False)], errors=["down"])):
            self.assertEqual(cli.main(["list"]), 0)
            self.assertIn("demo/q idle", self.out.getvalue())
            self.assertIn("down unreachable", self.err.getvalue())

    def test_initialization(self):
        self.assertEqual(cli.main(["init"]), 0)
        stack = cli.config() / "stack"
        self.assertEqual((stack / ".env").stat().st_mode & 0o777, 0o600)
        self.assertEqual(len(cli.stack.routes()), 2)
        self.assertIn("127.0.0.1:8080", (stack / "compose.yaml").read_text())
        self.assertEqual(cli.main(["init"]), 1)

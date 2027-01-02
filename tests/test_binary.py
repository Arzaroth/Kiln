from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import fcntl
import hashlib
import json
import os
import re
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
from threading import Thread
import unittest

BIN = Path(os.environ.get("KILN_BIN", "target/debug/kiln")).resolve()
TEMPLATE = (Path(__file__).parents[1] / "crates/kiln-core/templates/compose.yaml").read_text()
OLLAMA_TAG, STRATA_TAG = (re.search(rf"image: {image}:(\S+)", TEMPLATE)[1] for image in ("ollama/ollama", "ghcr.io/niko1221/strata"))
NEXT_STRATA = "0.3.31-cuda13"
STRATA = dict(runtime="strata", source="strata", name="demo · Coding", context=8192, variant="Q2")
LOCAL = dict(runtime="ollama", source="gguf", name="local", context=8192, path="~/demo.gguf")


class Kiln(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.home = Path(temp.name)
        self.root = self.home / ".config/kiln"
        self.stack = self.root / "stack"
        self.calls = self.home / "calls"
        self.env = dict(os.environ, HOME=temp.name, PATH=temp.name,
                        XDG_CONFIG_HOME=str(self.home / ".config"), XDG_CACHE_HOME=str(self.home / ".cache"),
                        MODE="", OFF="", KILN_KEY="secret")
        for cmd in "docker nvidia-smi xdg-open opencode pi omarchy-agent omarchy-models".split():
            (self.home / cmd).symlink_to(Path(__file__).with_name("fake.py").resolve())
        (self.home / "python3").symlink_to(sys.executable)

    def cli(self, *args, error=False, stdin=None, **env):
        result = subprocess.run([BIN, *args], input=stdin, env={**self.env, **env}, capture_output=True, text=True, timeout=15)
        self.assertEqual(result.returncode != 0, error, (args, result.stderr, result.stdout))
        self.assertNotIn("private", result.stderr)
        return result.stderr if error else result.stdout

    def catalog(self, operation, data, **kw):
        raw = self.cli("catalog", operation, "--data", json.dumps(data), **kw)
        return raw if kw.get("error") or operation == "install" else json.loads(raw)

    def test_idle_and_updates(self):
        self.assertEqual(self.cli("list"), "")
        self.assertFalse(self.root.exists())
        path = self.home / ".cache/kiln/update.json"
        path.parent.mkdir(parents=True)
        path.write_text('{"latest":"9.0.0"}')
        status = json.loads(self.cli("list", "--json"))["update"]
        self.assertTrue(status["available"])
        self.assertEqual(self.cli("--version").strip(), "Kiln " + status["current"])
        plugin = self.home / ".config/omarchy/plugins/arzaroth.kiln"
        legacy = plugin.with_name("arzaroth.local-models")
        legacy.mkdir(parents=True)
        self.assertIn("Migrate the widget", self.cli("--update", error=True))
        self.assertIn("Migrate the widget", json.loads(self.cli("list", "--json"))["update"]["owner"])
        legacy.rmdir()
        plugin.mkdir()
        (plugin / ".kiln-install").symlink_to(path)
        self.assertIn("managed separately", self.cli("--update", error=True))
        (plugin / ".kiln-install").unlink()
        (plugin / ".kiln-install").touch()
        (plugin / ".git").symlink_to(self.home / "missing")
        self.assertIn("managed separately", self.cli("--update", error=True))
        (plugin / ".git").unlink()
        (plugin / ".git").mkdir()
        self.assertIn("managed separately", self.cli("--update", error=True))
        self.cli("remove", "ollama/demo", error=True)
        self.cli("deploy", "ollama", error=True)
        self.cli("webui", error=True)

    def test_update_status_survives_inaccessible_plugin_directory(self):
        cache = self.home / ".cache/kiln/update.json"
        cache.parent.mkdir(parents=True)
        cache.write_text('{"latest":"9.0.0"}')
        plugins = self.home / ".config/omarchy/plugins"
        plugins.mkdir(parents=True, mode=0o600)
        if os.access(plugins, os.X_OK):
            plugins.rmdir()
            plugins.symlink_to(plugins)
        status = json.loads(self.cli("list", "--json"))["update"]
        self.assertTrue(status["available"])
        self.assertEqual(status["latest"], "9.0.0")
        self.assertIn("Cannot verify update ownership", status["owner"])
        with self.assertRaises(OSError) as failure:
            (plugins / "arzaroth.kiln").stat()
        self.assertIn(f"os error {failure.exception.errno}", self.cli("--update", error=True))

    def test_widget_update_ownership(self):
        plugins = self.home / "xdg/omarchy/plugins"
        self.env["XDG_CONFIG_HOME"] = str(self.home / "xdg")
        current = plugins / "arzaroth.kiln"
        legacy = plugins / "arzaroth.local-models"

        def owner():
            return json.loads(self.cli("list", "--json"))["update"]["owner"]

        self.assertIsNone(owner())
        for widget in (legacy, current):
            widget.mkdir(parents=True)
            marker = widget / ".kiln-install"
            marker.touch()
            self.assertIsNone(owner())
            (widget / ".git").mkdir()
            self.assertIn("managed separately", self.cli("--update", error=True))
            (widget / ".git").rmdir()
            marker.unlink()
            widget.rmdir()
            widget.symlink_to(self.home / "missing")
            self.assertIn("managed separately", owner())
            widget.unlink()
        for widget in (legacy, current):
            widget.mkdir()
            (widget / ".kiln-install").touch()
        self.assertIn("Both Kiln plugin directories", owner())
        self.assertIn("Both Kiln plugin directories", self.cli("--update", error=True))
        self.assertEqual(set(plugins.iterdir()), {current, legacy})

    def test_private_directory(self):
        for home in ("", "relative"):
            self.assertIn("absolute", self.cli("init", HOME=home, error=True))
        self.root.mkdir(parents=True)
        self.root.chmod(0o775)
        self.assertIn("writable", self.cli("init", error=True))
        self.assertFalse(self.stack.exists())

    def test_adopt(self):
        source = self.home / "old"
        source.mkdir()
        for name in (".env", "compose.yaml", "litellm.yaml"):
            (source / name).write_text("private")
        for mode in ("mount", "rollback"):
            self.cli("adopt", source, MODE=mode, error=True)
            self.assertFalse((source / ".env").is_symlink())
            self.assertFalse(self.stack.exists())
        self.cli("adopt", source)
        self.assertEqual((source / ".env").resolve(), self.stack / ".env")
        self.cli("adopt", source, error=True)

    def services(self, **env):
        self.env["CATALOG"] = "1"
        for key in ["DOCKER_HOST", "DOCKER_CONTEXT", "COMPOSE_PROJECT_NAME"]:
            self.env.pop(key, None)
        response = self.cli("services", "list", **env)
        self.assertNotIn("private", response)
        return json.loads(response)

    def deploy(self, catalog, name, mode="", error=False, **settings):
        data = dict(settings, token=catalog["token"], service=name)
        text = self.cli("services", "install", "--data", json.dumps(data), MODE=mode, error=error)
        return text if error else [json.loads(line) for line in text.splitlines()]

    def test_new_stack_from_bar(self):
        plan = self.services()
        self.assertFalse(self.root.exists())
        self.assertTrue(plan["fresh"] and plan["nvidia"])
        self.assertEqual(len(plan["rows"]), 4)
        self.assertTrue(plan["rows"][0]["router"])
        for name, options in [("bad", {}), ("strata", dict(context="3k")), ("open-webui", dict(port=22))]:
            self.deploy(plan, name, error=True, **options)
        self.deploy(plan, "ollama", mode="daemon", error=True, nvidia=True)
        self.assertFalse(self.stack.exists())
        events = self.deploy(plan, "ollama", nvidia=True)
        self.assertEqual([x["service"] for x in events if x["stage"] == "healthy"], ["litellm", "ollama"])
        self.assertIn("pullImage", [x["stage"] for x in events])
        self.assertEqual((self.stack / ".env").stat().st_mode & 0o777, 0o600)
        self.deploy(plan, "ollama", error=True, nvidia=True)
        second = self.services()
        self.assertTrue(second["settings"]["nvidia"])
        self.assertFalse(second["rows"][1]["router"])
        self.deploy(second, "ollama", error=True, nvidia=False)
        self.deploy(second, "strata", context="32k")
        with socket.socket() as sock:
            sock.bind(("127.0.0.1", 0))
            port = sock.getsockname()[1]
            self.deploy(self.services(), "open-webui", port=port, error=True)
        self.deploy(self.services(), "open-webui", port=port)
        source = (self.stack / "compose.yaml").read_text()
        self.assertIn(f"127.0.0.1:{port}:8080", source)
        self.assertIn("CONTEXT: 32k", source)
        self.assertEqual(source.count("nvidia.com/gpu=all"), 2)
        self.assertEqual(self.calls.read_text().count("--no-recreate"), 4)

    def test_strata_first_model(self):
        plan = self.services()
        self.deploy(plan, "ollama", nvidia=True, qwen4=True, error=True)
        self.deploy(plan, "strata", context="128k", qwen4=True)
        self.assertTrue(self.services()["settings"]["qwen4"])
        source = (self.stack / "compose.yaml").read_text()
        self.assertIn("FAMILY: qwen4-35b-a3b", source)
        self.assertIn("MODEL: Compact", source)
        self.assertIn("PRESET: kiln-qwen4-35b-a3b-compact", source)
        self.assertIn("openai/qwen4-35b-a3b-compact", (self.stack / "litellm.yaml").read_text())
        self.deploy(self.services(), "ollama", nvidia=False)
        self.assertTrue(self.services()["settings"]["qwen4"])

    def test_strata_catalog_refresh(self):
        plan = self.services()
        self.assertIn("qwen4-35b-a3b-compact", [row["id"] for row in plan["strata"]])
        self.root.mkdir(parents=True)
        path = self.root / "models.json"
        for name, family in [("bad", "bad\nline"), ("bad", "qwen4-35b-a3b"), ("../bad", "test")]:
            path.write_text(json.dumps({"strata": {name: dict(family=family, variant="Compact")}}))
            self.cli("services", "list", error=True)
        path.write_text(json.dumps({"strata": {"other-compact": dict(family="other", variant="Compact")}}))
        self.deploy(plan, "strata", context="32k", model="other-compact", error=True)
        plan = self.services()
        self.assertEqual(plan["strata"][-1]["id"], "other-compact")
        self.deploy(plan, "strata", context="32k", model="unknown", error=True)
        self.deploy(plan, "strata", context="32k", model="other-compact", qwen4=True, error=True)
        self.deploy(plan, "ollama", model="other-compact", nvidia=True, error=True)
        self.deploy(plan, "strata", context="32k", model="other-compact")
        self.assertEqual(self.services()["settings"]["model"], "other-compact")
        source = (self.stack / "compose.yaml").read_text()
        self.assertIn('FAMILY: "other"', source)
        self.assertIn('MODEL: "Compact"', source)
        self.assertIn("PRESET: kiln-other-compact", source)
        self.assertIn("openai/other-compact", (self.stack / "litellm.yaml").read_text())
        self.deploy(self.services(), "ollama", nvidia=False)
        self.assertEqual(self.services()["settings"]["model"], "other-compact")

    def test_strata_after_init(self):
        self.cli("init")
        route = self.stack / "litellm.yaml"
        original = route.read_bytes()
        self.deploy(self.services(), "strata", context="32k", qwen4=True)
        self.assertEqual(route.read_bytes(), original)
        self.assertTrue(self.services()["settings"]["qwen4"])

    def image_fixture(self, extra=""):
        self.cli("init")
        self.env.update(CATALOG="1", IMAGE_TEST="1")
        for key in ["DOCKER_HOST", "DOCKER_CONTEXT", "COMPOSE_PROJECT_NAME"]:
            self.env.pop(key, None)
        self.compose = self.stack / "compose.yaml"
        if extra:
            self.compose.write_text(self.compose.read_text() + extra)
        self.original = self.compose.read_text()
        self.image_state = self.root / "image-updates.json"
        services = {}
        for index, (name, image) in enumerate(re.findall(r"^  ([a-z-]+):\n    image: (.*)$", self.original, re.M)):
            services[name] = dict(Service=name, ID=str(index + 1) * 12, Image=image, State="running",
                                  ImageID="sha256:" + hashlib.sha256(image.encode()).hexdigest(), Health="healthy")
        tags = {s["Image"]: s["ImageID"] for s in services.values()}
        (self.home / "tags").write_text(json.dumps(tags))
        (self.home / "containers").write_text(json.dumps(services))
        data = json.loads(self.cli("images", "check", MODE="offline"))
        for name, row in data["offers"].items():
            self.assertEqual(row["problem"], "unsupportedImage")
            row.update(problem=None, image=services[name]["Image"], versions=["0.41.0", "0.41.0-cuda13"])
        self.image_state.write_text(json.dumps(data))
        return data["offers"]["ollama"]["token"]

    def image_job(self, op="update", name="ollama", tag="0.41.0", **options):
        state = json.loads(self.cli("images", "status"))
        token = state["offers" if op == "update" else "rollbacks"][name]["token"]
        return self.cli("images", op, name, tag, "--apply", "--token", token, **options)

    def batch_fixture(self, extra=""):
        self.image_fixture(extra)
        state = json.loads(self.image_state.read_text())
        state["offers"]["strata"]["versions"] = [NEXT_STRATA]
        state["offers"]["litellm"]["versions"] = ["v1.106.0"]
        state["offers"]["open-webui"]["versions"] = ["v0.14.1", "v0.14.0"]
        state["skipped"]["open-webui"] = "v0.14.1"
        self.image_state.write_text(json.dumps(state))
        return json.loads(self.cli("images", "update-all"))

    def test_image_batch_review(self):
        plan = self.batch_fixture()
        self.assertEqual([u["service"] for u in plan], ["ollama", "strata", "litellm"])
        self.assertEqual(plan[1]["tag"], NEXT_STRATA)
        self.assertEqual(json.loads(self.cli("images", "update-all", MODE="stopped")), [])
        args = ["images", "update-all"]
        self.cli(*args, "--apply", error=True)
        self.cli(*args, "--data", json.dumps(plan), error=True)
        self.cli("images", "check", "--data", "[]", error=True)
        for stale in ([], plan[:-1], plan + plan, [*plan[:-1], dict(plan[-1], tag="v1.107.0")]):
            self.cli(*args, "--apply", "--data", json.dumps(stale), error=True)
        confirmed = [*args, "--apply", "--data", json.dumps(plan)]
        for mode in ("daemon", "stopped", "retagged"):
            self.cli(*confirmed, MODE=mode, error=True)
        self.cli("images", "skip", "strata", plan[1]["tag"], "--token", plan[1]["token"])
        self.cli(*confirmed, error=True)
        self.assertNotIn("image pull", self.calls.read_text())
        self.assertEqual(self.compose.read_text(), self.original)

    def test_image_batch_updates(self):
        plan = self.batch_fixture()
        output = self.cli("images", "update-all", "--data", json.dumps(plan), "--apply")
        events = [json.loads(line) for line in output.splitlines()]
        self.assertEqual([(e["service"], e["stage"]) for e in events],
                         [(u["service"], stage) for u in plan for stage in
                          ["pullImage", "configureService", "startContainer", "healthCheck", "healthy"]])
        self.assertEqual(self.calls.read_text().count("image pull"), 3)
        self.assertEqual(json.loads(self.cli("images", "update-all")), [])
        for item in plan:
            self.image_job("rollback", item["service"], item["image"].split(":")[-1])
        self.assertEqual(self.compose.read_text(), self.original)

    def test_image_batch_names_invalid_reference(self):
        plan = self.batch_fixture(f"\nx-other: ghcr.io/niko1221/strata:{STRATA_TAG}\n")
        message = self.cli("images", "update-all", "--data", json.dumps(plan), "--apply", error=True)
        self.assertIn("strata: Expected a unique literal image", message)
        self.assertNotIn("image pull", self.calls.read_text())
        self.assertEqual(self.compose.read_text(), self.original)

    def test_image_batch_retry_preserves_pending_rollback(self):
        plan = self.batch_fixture()
        args = ["images", "update-all", "--apply", "--data"]
        message = self.cli(*args, json.dumps(plan), MODE="inspect-created", error=True)
        self.assertIn("ollama: docker command failed", message)
        remaining = self.cli("images", "update-all")
        self.assertEqual([u["service"] for u in json.loads(remaining)], ["strata", "litellm"])
        self.cli(*args, remaining)
        self.image_job("rollback", tag=OLLAMA_TAG, MODE="daemon", error=True)
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.assertIn(f"ollama/ollama:{OLLAMA_TAG}", self.compose.read_text())
        self.assertIn(f"strata:{NEXT_STRATA}", self.compose.read_text())
        self.assertIn("litellm:v1.106.0", self.compose.read_text())

    def test_image_batch_stops_on_failure(self):
        plan = self.batch_fixture()
        message = self.cli("images", "update-all", "--data", json.dumps(plan), "--apply",
                           MODE="strata-pull-failed", error=True)
        self.assertIn("strata: Image pull failed", message)
        self.assertEqual(self.calls.read_text().count("image pull"), 2)
        self.assertEqual(self.compose.read_text(), self.original.replace(OLLAMA_TAG, "0.41.0"))
        remaining = json.loads(self.cli("images", "update-all"))
        self.assertEqual([u["service"] for u in remaining], ["strata", "litellm"])
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.assertEqual(self.compose.read_text(), self.original)

    def test_image_preferences(self):
        self.assertFalse(json.loads(self.cli("images", "status"))["daily"])
        self.assertTrue(json.loads(self.cli("images", "daily"))["due"])
        self.assertFalse(json.loads(self.cli("images", "manual"))["due"])
        token = self.image_fixture()
        args = ["images", "skip", "ollama", "0.41.0", "--token"]
        self.cli(*args, "stale", error=True)
        self.assertEqual(json.loads(self.cli(*args, token))["skipped"]["ollama"], "0.41.0")
        self.cli("images", "unskip", "ollama", "wrong", error=True)
        self.assertFalse(json.loads(self.cli("images", "unskip", "ollama", "0.41.0"))["skipped"])
        self.cli("images", "update", "ollama", "0.41.0", "--token", token, error=True)
        self.cli("images", "update", "ollama", "0.41.0", "--apply", "--token", "stale", error=True)
        self.image_job(tag="0.41.0-cuda13", error=True)
        self.assertNotIn("image pull", self.calls.read_text())

    def test_image_updates_and_rollbacks(self):
        self.image_fixture()
        events = [json.loads(line)["stage"] for line in self.image_job().splitlines()]
        self.assertEqual(events, ["pullImage", "configureService", "startContainer", "healthCheck", "healthy"])
        self.assertEqual(self.compose.read_text(), self.original.replace(OLLAMA_TAG, "0.41.0"))
        self.assertIsNotNone(self.services()["settings"])
        self.image_job(name="strata", tag="0.41.0-cuda13")
        self.image_job("rollback", tag="0.40.19", error=True)
        self.image_job("rollback", tag=OLLAMA_TAG, MODE="retagged", error=True)
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.image_job("rollback", "strata", STRATA_TAG)
        self.assertEqual(self.compose.read_text(), self.original)
        self.assertFalse(json.loads(self.cli("images", "status"))["rollbacks"])
        self.assertEqual(self.calls.read_text().count("image pull"), 2)

    def test_image_deployment_guards(self):
        self.image_fixture()
        for mode, message in [("bad-id", "Invalid image ID"), ("stopped", "Start the configured"),
                              ("no-devices", "CDI"), ("retagged", "Container image changed"),
                              ("retag-during-pull", "Previous image changed")]:
            self.assertIn(message, self.image_job(MODE=mode, error=True))
        self.assertNotIn("--force-recreate", self.calls.read_text())
        self.assertEqual(self.compose.read_text(), self.original)

    def test_image_recovery(self):
        self.image_fixture()
        for mode, reason in [("pull-failed", "Image pull failed"), ("drift", "Compose configuration or image changed"),
                             ("replaced", "Deployment changed while preparing")]:
            self.assertIn(reason, self.image_job(MODE=mode, error=True))
            self.assertEqual(self.compose.read_text(), self.original)
        self.assertNotIn("--force-recreate", self.calls.read_text())

    def test_image_stopped_during_pull(self):
        self.image_fixture()
        self.assertIn("Deployment changed", self.image_job(MODE="stopped-during-pull", error=True))
        self.assertNotIn("--force-recreate", self.calls.read_text())

    def assert_recovered(self):
        self.assertEqual(self.compose.read_text(), self.original)
        service = json.loads((self.home / "containers").read_text())["ollama"]
        self.assertEqual(service["Image"], f"ollama/ollama:{OLLAMA_TAG}")
        self.assertEqual((service["State"], service["Health"]), ("running", "healthy"))

    def test_image_retagged_during_recreation(self):
        self.image_fixture()
        self.assertIn("Container image changed", self.image_job(MODE="retag-at-create", error=True))
        self.assertNotIn("container start", self.calls.read_text())
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.assert_recovered()

    def test_image_pending_recovery(self):
        self.image_fixture()
        for mode in ["inspect-created", "inspect-missing", "inspect-old"]:
            self.assertIn("docker command failed", self.image_job(MODE=mode, error=True))
            self.assertIn("changed", self.image_job("rollback", tag=OLLAMA_TAG, MODE="daemon", error=True))
            self.image_job("rollback", tag=OLLAMA_TAG)
            self.assert_recovered()
            if mode != "inspect-old":
                state = json.loads(self.cli("images", "check", MODE="offline"))
                state["offers"]["ollama"].update(image=f"ollama/ollama:{OLLAMA_TAG}", versions=["0.41.0"], problem=None)
                self.image_state.write_text(json.dumps(state))

    def test_image_failed_health(self):
        self.image_fixture()
        self.assertIn("health", self.image_job(MODE="unhealthy", error=True))
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.assert_recovered()

    def test_image_missing_container(self):
        self.image_fixture()
        self.assertIn("recreation", self.image_job(MODE="start-failed", error=True))
        self.image_job("rollback", tag=OLLAMA_TAG)
        self.assert_recovered()

    def test_service_prerequisites(self):
        for env in [dict(MODE="no-compose"), dict(MODE="collision"), dict(DOCKER_HOST="ssh://example"),
                    dict(COMPOSE_PROJECT_NAME="other")]:
            self.assertTrue(self.services(**env)["problem"])
        plan = self.services(MODE="cpu")
        self.assertEqual(plan["rows"][1]["state"], "needsNvidia")
        self.deploy(plan, "ollama", mode="cpu", error=True, nvidia=True)
        self.deploy(plan, "strata", mode="cpu", error=True, context="128k")
        self.assertFalse(self.stack.exists())
        self.cli("init")
        source = self.stack / "compose.yaml"
        source.write_text(source.read_text() + "# customized\n")
        plan = self.services(MODE="subset")
        self.assertIsNone(plan["settings"])
        self.assertEqual([row["state"] for row in plan["rows"][:2]], ["missingRouter", "undefinedService"])
        router = self.stack / "litellm"
        router.write_text("stopped")
        self.assertEqual(self.services()["rows"][0]["state"], "startRouter")
        router.write_text("healthy")
        before = source.read_bytes()
        plan = self.services()
        self.deploy(plan, "ollama", nvidia=False, error=True)
        self.assertEqual(self.deploy(plan, "ollama", mode="running")[-1]["stage"], "running")
        self.assertEqual(source.read_bytes(), before)

    def test_service_identity_and_devices(self):
        self.cli("init")
        self.assertIn("COMPOSE_PROJECT_NAME", self.services(COMPOSE_PROJECT_NAME="other")["problem"])
        path = self.stack / "compose.yaml"
        path.write_text(path.read_text().replace("name: kiln", "name: adopted"))
        plan = self.services(COMPOSE_PROJECT_NAME="adopted", DOCKER_CONTEXT="local")
        self.assertIsNone(plan["problem"])
        path.write_text(path.read_text().replace("name: adopted", "name: ${STACK_NAME}"))
        with (self.stack / ".env").open("a") as env:
            env.write("STACK_NAME=adopted\n")
        plan = self.services(COMPOSE_PROJECT_NAME="adopted")
        self.assertIsNone(plan["problem"])
        self.assertIn("COMPOSE_PROJECT_NAME", self.services(COMPOSE_PROJECT_NAME="other")["problem"])
        for mode in ("no-devices", "malformed"):
            self.assertIn("CDI", self.services(MODE=mode)["problem"])
            self.deploy(plan, "ollama", mode=mode, nvidia=False, error=True)
        self.assertNotIn("--no-recreate", self.calls.read_text())

    def test_legacy_device_reporting(self):
        plan = self.services(MODE="legacy")
        self.assertIsNone(plan["problem"])
        self.assertFalse(plan["nvidia"])
        self.assertEqual(plan["rows"][1]["state"], "needsNvidia")
        self.deploy(plan, "ollama", mode="legacy", nvidia=False)

    def test_service_changes_preserve_reviewed_inputs(self):
        self.cli("init")
        source = self.stack / "compose.yaml"
        template = source.read_text()
        for mode in ("routes-edited", "manifest-edited"):
            source.write_text(template)
            self.assertIn("changed", self.deploy(self.services(), "strata", context="8k", mode=mode, error=True))
        self.assertNotIn("pull", self.calls.read_text())
        self.deploy(self.services(), "ollama", nvidia=True)
        self.assertTrue(self.services()["settings"]["nvidia"])
        (self.stack / "ollama").unlink()
        self.deploy(self.services(), "ollama", nvidia=False)
        self.assertFalse(self.services()["settings"]["nvidia"])

    def test_service_rechecks_and_health(self):
        self.cli("init")
        plan = self.services()
        self.assertIn("pull", self.deploy(plan, "litellm", mode="pull-failed", error=True))
        self.assertIn("start", self.deploy(plan, "litellm", mode="start-failed", error=True))
        self.assertIn("changed", self.deploy(plan, "litellm", mode="edit", error=True))
        self.assertIn("already exists", self.deploy(self.services(), "litellm", mode="race", error=True))
        (self.stack / "litellm").unlink()
        self.assertIn("health", self.deploy(self.services(), "litellm", mode="unhealthy", error=True))
        (self.stack / "litellm").unlink()
        self.assertEqual(self.deploy(self.services(), "litellm", mode="starting")[-1]["stage"], "healthy")

    def test_services(self):
        self.cli("init")
        self.cli("init", error=True)
        self.assertEqual((self.stack / ".env").stat().st_mode & 0o777, 0o600)
        self.cli("stop", "ollama", "--expected-id", "changed", error=True)
        self.cli("stop", "ollama", "--expected-id", "1" * 12)
        self.cli("start", "strata")
        self.cli("start", "ollama", MODE="duplicate", error=True)
        self.cli("switch", "ollama")
        self.cli("switch", "strata", OFF="strata")
        self.cli("gaming", "on", OFF="strata")
        self.cli("gaming", "off")
        self.cli("gaming", "off")
        self.cli("webui", BIND="::1")
        self.assertIn("http://[::1]:3456", self.calls.read_text())
        self.cli("switch", "strata", MODE="fail", OFF="strata", error=True)
        self.assertIn("docker start " + "1" * 12, self.calls.read_text())
        self.cli("gaming", "on")
        self.cli("gaming", "on", error=True)
        self.cli("gaming", "off", OFF="ollama strata")
        self.assertFalse((self.root / "paused.json").exists())
        self.cli("update", "strata", "--apply")
        self.cli("deploy", "open-webui", "--apply")
        self.cli("webui")
        for expected in ["--pull always", "--pull missing", "xdg-open http://127.0.0.1:3456"]:
            self.assertIn(expected, self.calls.read_text())
        (self.stack / "litellm.yaml").write_text(json.dumps({
            "model_list": [{"model_name": "demo"}, {"model_name": "hidden", "model_info": {"hidden": True}}],
            "router_settings": {"fallbacks": [{"demo": ["remote"]}]}}))
        self.assertEqual(json.loads(self.cli("routes")), [dict(name="demo", model=None, fallbacks=["remote"])])

    def test_live_memory(self):
        self.cli("init")

        def inventory(mode):
            return json.loads(self.cli("list", "--json", MODE=mode))["models"]

        ollama, idle, strata = inventory("idle")
        self.assertEqual((ollama["ram"], ollama["vram"]), (3072, 1024))
        self.assertIsNone(idle["ram"])
        self.assertIsNone(strata.get("ram"))
        self.assertNotIn("docker top", self.calls.read_text())
        strata = inventory("")[2]
        self.assertEqual(strata["ram"], 3584 * 1024)
        self.assertEqual(strata["vram"], 104 * 1024**2)
        self.assertIsNone(inventory("cpu")[2].get("vram"))
        ollama, _, strata = inventory("unsupported")
        self.assertIsNone(ollama["ram"])
        self.assertIsNone(strata.get("vram"))

    def test_models(self):
        self.cli("init")
        preset = {"ollama/idle:2": dict(label="Mine", modelfile="Modelfile.demo", context=4096)}
        (self.root / "profiles.json").write_text(json.dumps(preset))
        (self.root / "models").mkdir()
        (self.root / "models/Modelfile.demo").write_text("FROM demo")
        rows = json.loads(self.cli("list", "--json"))["models"]
        self.assertEqual([x["id"] for x in rows], ["ollama/demo:latest", "ollama/idle:2", "strata/demo-q"])
        self.assertEqual(rows[1]["label"], "Mine")
        self.assertTrue(rows[0]["contention"])
        self.assertIn("idle:2 idle", self.cli("list"))
        self.assertIn("ollama", json.loads(self.cli("list", "--json", OFF="litellm"))["errors"])
        self.cli("load", "ollama/idle:2")
        self.cli("unload", "ollama/demo:latest")
        self.cli("remove", "ollama/demo:latest", "--yes")
        self.cli("create", "ollama/idle:2", "--quantize", "Q4")
        self.cli("create", "ollama/custom", self.root / "models/Modelfile.demo")
        self.cli("pull", "ollama/demo")
        self.cli("load", "ollama/idle:2", MODE="broken", error=True)
        for mode in ("error", "short", "huge", "broken"):
            self.cli("pull", "ollama/demo", MODE=mode, error=True)
        self.cli("load", "strata/demo-q", MODE="idle")
        self.cli("unload", "strata/demo-q")
        self.cli("unload", "strata/demo-q", MODE="busy", error=True)
        for action, model in [("load", "strata/demo-q"), ("pull", "ollama/demo:cloud"),
                              ("create", "ollama/other"), ("pull", "strata/demo-q"), ("load", "bad")]:
            self.cli(action, model, error=True)

    def test_clients(self):
        self.cli("init")
        for client in ("opencode", "pi"):
            self.cli(client, "omarchy/demo")
            self.cli(client, "omarchy/box.local/demo-cloud")
            for invalid in ("host/a/b", "demo:tag", "-bad/demo", "demo..bad"):
                self.cli(client, "omarchy/" + invalid, error=True)
            self.cli(client, "ollama/demo:latest")
        self.cli("opencode", "ollama/demo:latest", MODE="busy")
        self.assertIn("omarchy-agent --local-model demo", self.calls.read_text())

    def test_strata(self):
        self.cli("init")
        self.assertEqual(self.catalog("engines", {}), ["ollama", "strata"])
        self.assertEqual(self.catalog("search", dict(STRATA, query="other")), [])
        self.assertEqual(self.catalog("variants", dict(STRATA, name="other")), [])
        for op in ("search", "variants", "preview"):
            self.catalog(op, dict(LOCAL, source="hf", name="../", query="?"), error=True)
        self.assertEqual(self.catalog("search", dict(STRATA, query="coding")), ["demo · Coding"])
        self.assertEqual(self.catalog("variants", STRATA), ["Q2"])
        qwen = dict(STRATA, name="qwen4-35b-a3b", variant="Compact", context=1048576)
        self.assertEqual(self.catalog("search", dict(qwen, query="Qwen4")), ["qwen4-35b-a3b · Qwen4 35B"])
        self.assertEqual(self.catalog("variants", qwen), ["Compact"])
        self.assertEqual(self.catalog("preview", qwen)["model"], "qwen4-35b-a3b-compact")
        for n in (32768, 2097152):
            self.catalog("preview", dict(qwen, context=n), error=True)
        (self.root / "profiles.json").write_text(json.dumps({"strata/kept-q": {"label": "Mine"}}))
        kept, = self.catalog("installed", STRATA)
        self.assertEqual([kept[k] for k in ("id", "label", "family", "variant", "contexts")],
                         ["strata/kept-q", "Mine", "kept", "Q4", [8192, 262144, 524288]])
        self.assertIn("Only Strata", self.catalog("installed", LOCAL, error=True))
        for change in (dict(context=123), dict(variant="x"), dict(context=2048), dict(runtime="bad")):
            self.catalog("preview", dict(STRATA, **change), error=True)
        data = dict(STRATA, webui=True)
        plan = self.catalog("preview", data)
        self.assertEqual(plan["alias"], "kiln-demo-q")
        data["token"] = plan["token"]
        path = self.stack / "compose.yaml"
        text = path.read_text()
        self.catalog("install", data, error=True, MODE="full")
        self.catalog("install", data, error=True, MODE="fail")
        self.assertEqual(path.read_text(), text)
        self.catalog("install", data, error=True, MODE="unhealthy")
        self.assertEqual(path.read_text(), text)
        self.assertIn("complete", self.catalog("install", data))
        self.assertIn('MODEL: "Q2"', path.read_text())
        self.assertEqual(path.with_suffix(".yaml.kiln-backup").read_text(), text)
        self.assertIn("kiln-demo-q", self.cli("routes"))
        self.catalog("preview", data, error=True)
        path.write_text(text.replace("MODEL:", "MODEL_PATH:"))
        self.catalog("preview", STRATA, error=True)

    def test_cancel(self):
        self.cli("init")
        data = dict(STRATA, token=self.catalog("preview", STRATA)["token"])
        path = self.stack / "compose.yaml"
        before = path.read_bytes()
        initial = self.calls.read_text().count("/v1/status")
        with subprocess.Popen([BIN, "catalog", "install", "--data", json.dumps(data)], env=dict(self.env, MODE="wait"),
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as proc:
            try:
                deadline = time.monotonic() + 12
                while time.monotonic() < deadline:
                    if self.calls.read_text().count("/v1/status") >= initial + 2:
                        break
                    time.sleep(.04)
                else:
                    self.fail("Strata readiness was never retried")
                proc.terminate()
                out, err = proc.communicate(timeout=6)
                self.assertIn("restoring", out)
                self.assertIn("canceled", err)
                self.assertEqual(path.read_bytes(), before)
            finally:
                proc.kill()

    def test_inflight_cancel(self):
        self.cli("init")
        (self.home / "demo.gguf").write_text("FROM demo")
        for mode, request in [("creating", dict(LOCAL, source="file")), ("deploying", STRATA)]:
            data = dict(request, token=self.catalog("preview", request)["token"])
            with subprocess.Popen([BIN, "catalog", "install", "--data", json.dumps(data)], env=dict(self.env, MODE=mode),
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as proc:
                for _ in range(150):
                    if (self.home / "started").exists():
                        break
                    time.sleep(.04)
                proc.terminate()
                out, err = proc.communicate(timeout=6)
                (self.home / "started").unlink()
                (self.home / "completed").unlink()
                if mode == "creating":
                    self.assertIn("complete", out)
                else:
                    self.assertIn("restoring", out)
                    self.assertIn("canceled", err)

    def test_import_source_and_deployment_changes(self):
        self.cli("init")
        path = self.home / "demo.gguf"
        for source, content in [("gguf", "GGUF data"), ("file", 'FROM demo\nSYSTEM """\nFROM ubuntu\nADAPTER x\n"""\nMESSAGE user "prompt"')]:
            path.write_text(content)
            data = dict(LOCAL, source=source)
            plan = self.catalog("preview", data)
            self.assertEqual(plan["free"]["gpu"], 6)
            self.assertIsNone(self.catalog("preview", data, MODE="cpu")["free"]["gpu"])
            self.assertIn("complete", self.catalog("install", dict(data, token=plan["token"]), MODE="swap"))
            self.assertEqual(path.read_text(), "ADAPTER unsafe")
        path.write_text("FROM demo")
        data = dict(LOCAL, source="file", webui=True)
        data["token"] = self.catalog("preview", data)["token"]
        self.assertIn("WebUI setup", self.catalog("install", data, MODE="env", error=True))
        self.assertNotIn("--force-recreate", self.calls.read_text())

    def test_reject_invalid_imports_before_install(self):
        self.cli("init")
        self.assertIn("absolute file path", self.catalog("preview", LOCAL, error=True))
        path = self.home / "demo.gguf"
        request = dict(LOCAL, source="file")
        path.write_text("# base\n\nFROM demo\nFROM other")
        self.assertIn("one installed FROM", self.catalog("preview", request, error=True))
        path.write_bytes(b"x" * (1048576 + 1))
        self.assertIn("under 1 MiB", self.catalog("preview", request, error=True))
        self.assertNotIn("ollama create", self.calls.read_text())

    def test_import(self):
        self.cli("init")
        file = self.home / "demo.gguf"
        for content in [b"oops", b"GGUF"]:
            file.write_bytes(content)
            if content == b"oops":
                self.catalog("preview", LOCAL, error=True)
        self.assertEqual(self.catalog("preview", dict(LOCAL, name="test:v2", path=str(file)))["model"], "test:v2")
        plan = self.catalog("preview", LOCAL)
        data = dict(LOCAL, token=plan["token"])
        with (self.root / "install.lock").open("w") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self.assertIn("Another", self.catalog("install", data, error=True))
        self.assertIn("uploading", self.catalog("install", data))
        self.assertIsNone(self.catalog("preview", LOCAL, MODE="nodf")["free"]["disk"])
        file.write_bytes(b"GGUF changed")
        self.assertIn("changed", self.catalog("install", data, error=True))
        data = dict(LOCAL, source="file", webui=True)
        for content in ["FROM demo\nADAPTER local", "FROM other"]:
            file.write_text(content)
            self.catalog("preview", data, error=True)
        file.write_text("FROM demo\nSYSTEM test")
        plan = self.catalog("preview", data)
        self.assertEqual(plan["base"], "demo:latest")
        data["token"] = plan["token"]
        self.assertIn("Model installed", self.catalog("install", data, error=True, MODE="unhealthy"))
        self.assertIn("complete", self.catalog("install", data))

    def test_engine_endpoints(self):
        self.root.mkdir(parents=True)
        path = self.root / "endpoints.json"
        posts = []
        model = dict(id="qwen4", context_length=1048576, status={"value": "unloaded"})
        rows = [model, dict(id="other", status="loaded", meta={"n_ctx": 131072}),
                dict(id="legacy"), dict(id="adapter", parent="qwen4", status="unloaded"),
                dict(id="alias", alias_of="qwen4"), dict(id="photo", architecture={"output_modalities": ["image"]}),
                dict(id="missing", status={"value": "failed"}), dict(id="../bad")]

        class Runtime(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def reply(self, body):
                self.send_response(200)
                self.end_headers()
                self.wfile.write(json.dumps(body).encode())

            def do_GET(self):
                self.reply({"data": rows} if self.path == "/v1/models" else {})

            def do_POST(self):
                data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
                posts.append((self.path, data, self.headers.get("Authorization")))
                self.reply(dict(model="qwen4", loaded=self.path == "/v1/load"))

        with ThreadingHTTPServer(("127.0.0.1", 0), Runtime) as server:
            Thread(target=server.serve_forever, args=(.05,), daemon=True).start()
            try:
                for kind in ("basalt", "basalt-ada", "basalt-ampere", "basalt-rtx40", "strata"):
                    spec = dict(kind=kind, port=server.server_port, key_env="KILN_KEY", context=8192)
                    path.write_text(json.dumps({"local": spec}))
                    self.assertEqual(self.catalog("engines", {}), [])
                    items = json.loads(self.cli("list", "--json"))["models"]
                    self.assertEqual([i["model"] for i in items], ["qwen4", "other", "legacy", "adapter"])
                    self.assertEqual([i["context"] for i in items[:3]], [1048576, 131072, 8192])
                    self.assertEqual([i["actions"][2:] for i in items], [["load"], ["unload"], [], []])
                    self.cli("load", "local/qwen4")
                    self.assertEqual(posts.pop(), ("/v1/load", {"model": "qwen4"}, "Bearer secret"))
                for action in ("remove", "pull", "unload"):
                    self.cli(action, "local/qwen4", *(["--yes"] if action == "remove" else []), error=True)
                self.catalog("preview", dict(STRATA, runtime="local"), error=True)
                self.cli("load", "local/adapter", error=True)
                model["status"]["value"] = "loaded"
                self.cli("load", "local/qwen4", error=True)
                self.assertFalse(posts)
                self.cli("unload", "local/qwen4")
                self.assertEqual(posts.pop(), ("/v1/unload", {"model": "qwen4"}, "Bearer secret"))
                self.assertIn("confirm", self.cli("unload", "local/other", error=True))
                for client in ("opencode", "pi"):
                    self.cli(client, "local/qwen4", MODE="key")
            finally:
                server.shutdown()

    def test_loopback(self):
        seen = []

        class Runtime(BaseHTTPRequestHandler):
            def log_message(self, *args):
                pass

            def do_GET(self):
                raw = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                seen.append((self.path, raw, self.headers.get("Authorization")))
                self.send_response(200)
                self.end_headers()
                if self.path in ["/api/create", "/api/pull"]:
                    self.wfile.write(b'{"total":10,"completed":3}\n{"status":"success"}\n')
                elif self.path == "/v1/models":
                    self.wfile.write(b'{"data":[{"id":"demo"}]}')
                elif self.path in ["/api/ps", "/api/tags"]:
                    self.wfile.write(b'{"models":[{"name":"demo"}]}')
            do_POST = do_DELETE = do_GET

        self.root.mkdir(parents=True)
        with ThreadingHTTPServer(("127.0.0.1", 0), Runtime) as server:
            spec = dict(kind="ollama", port=server.server_port, key_env="KILN_KEY")
            path = self.root / "endpoints.json"
            path.write_text(json.dumps({"local": spec, "studio": dict(spec, kind="lmstudio")}))
            Thread(target=server.serve_forever, args=(.05,), daemon=True).start()
            try:
                self.assertIn("studio/demo available", self.cli("list"))
                for client in ("opencode", "pi"):
                    self.cli(client, "studio/demo", MODE="key")
                self.cli("remove", "local/demo", "--yes")
                self.cli("pull", "local/demo")
                file = self.home / "demo.gguf"
                file.write_bytes(b"GGUF" + b"x" * 65536)
                data = dict(LOCAL, runtime="local")
                data["token"] = self.catalog("preview", data)["token"]
                self.assertIn("pulling", self.catalog("install", data))
            finally:
                server.shutdown()
        self.assertIn("local", json.loads(self.cli("list", "--json"))["errors"])
        self.cli("list")
        digest = "sha256:" + hashlib.sha256(file.read_bytes()).hexdigest()
        self.assertIn(("/api/blobs/" + digest, file.read_bytes(), "Bearer secret"), seen)
        self.assertEqual(json.loads(seen[-1][1])["files"], {"model.gguf":digest})
        path.write_text(json.dumps({"omarchy": spec}))
        self.cli("list", error=True)

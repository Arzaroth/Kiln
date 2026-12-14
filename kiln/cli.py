#!/usr/bin/env python3
import argparse
import json
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))

import yaml

from kiln import acquire, clients, config, runtime, stack


def parser():
    main = argparse.ArgumentParser(prog="kiln", description="Manage local AI runtimes and coding sessions")
    version = json.loads((ROOT / "manifest.json").read_text())["version"]
    main.add_argument("--version", action="version", version=f"Kiln {version}")
    commands = main.add_subparsers(dest="command", required=True)
    catalog = commands.add_parser("catalog", help="find, preview or install a model")
    catalog.add_argument("operation", choices=["engines", "search", "variants", "preview", "install"])
    catalog.add_argument("--data", default="{}")
    commands.add_parser("init", help="prepare private Compose files without starting services")
    commands.add_parser("adopt", help="move a trusted Compose deployment into Kiln").add_argument("directory", type=Path)
    commands.add_parser("list", help="show runtimes and installed models").add_argument("--json", action="store_true")
    commands.add_parser("routes", help="show LiteLLM aliases and fallbacks")
    commands.add_parser("webui", help="open the published Open WebUI address")
    commands.add_parser("gaming", help="pause GPU services or restore them").add_argument("mode", choices=["on", "off"])
    commands.add_parser("switch", help="give one runtime exclusive use of the GPU").add_argument("service", choices=["ollama", "strata"])
    for action in ("start", "stop", "deploy", "update"):
        command = commands.add_parser(action)
        command.add_argument("service", choices=stack.SERVICES)
        if action in ("start", "stop"):
            command.add_argument("--expected-id")
        if action in ("deploy", "update"):
            command.add_argument("--apply", required=True, action="store_true")
    for action in ("opencode", "pi", "load", "unload", "pull", "remove", "create"):
        command = commands.add_parser(action)
        command.add_argument("model", metavar="RUNTIME/MODEL")
        if action == "remove":
            command.add_argument("--yes", required=True, action="store_true")
        if action == "create":
            command.add_argument("file", type=Path, nargs="?")
            command.add_argument("--quantize")
    return main


def execute(args):
    action = args.command
    if action == "catalog":
        acquire.run(args.operation, json.loads(args.data))
    elif action == "init":
        print(stack.initialize())
    elif action == "adopt":
        print(stack.adopt(args.directory))
    elif action == "list":
        inventory = runtime.inventory()
        if args.json:
            print(json.dumps(inventory))
        else:
            for name, service in inventory["services"].items():
                print(name, service["health"])
            for item in inventory["models"]:
                print(item["id"], {True: "loaded", False: "idle", None: "available"}[item["loaded"]])
            for name in inventory["errors"]:
                print(name, "unreachable", file=sys.stderr)
    elif action == "routes":
        print(json.dumps(stack.routes(), indent=2))
    elif action in ("opencode", "pi"):
        return clients.launch(action, args.model)
    elif action in ("deploy", "update"):
        directory = config() / "stack"
        stack.manifest(directory)
        pull = "always" if action == "update" else "missing"
        stack.compose(directory, "up", "-d", "--pull", pull, "--no-deps", args.service, timeout=3600)
    elif action in ("gaming", "start", "stop", "switch", "webui"):
        current = stack.services()
        if action == "stop" or action == "switch" or (action == "gaming" and args.mode == "on"):
            print("Stopping services can trigger configured cloud fallbacks. Check kiln routes.", file=sys.stderr)
        if action == "gaming":
            stack.gaming(args.mode, current)
        elif action == "switch":
            stack.switch(args.service, current)
        elif action == "webui":
            if not current.get("open-webui", {}).get("url"):
                raise stack.Error("No published WebUI address")
            return subprocess.call(["xdg-open", current["open-webui"]["url"]])
        else:
            if args.expected_id and current.get(args.service, {}).get("id") != args.expected_id:
                raise stack.Error("Container changed. Refresh and retry.")
            stack.control(action, args.service, current)
    else:
        runtime.manage(action, args.model, getattr(args, "file", None), getattr(args, "quantize", None))
    return 0


def main(argv=None):
    try:
        return execute(parser().parse_args(argv))
    except stack.Error as error:
        print(f"Kiln: {error}", file=sys.stderr)
    except (OSError, KeyError, TypeError, ValueError, yaml.YAMLError):
        print("Kiln: check deployment files, runtime responses and installed commands", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())

from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import secrets
import subprocess
import tempfile
from threading import Thread

from kiln.runtime import target, transport
from kiln.stack import output


class Completion(BaseHTTPRequestHandler):
    timeout = 30

    def log_message(self, *args):
        pass

    def do_POST(self):
        if self.path != "/v1/chat/completions":
            return self.send_error(404)
        if self.headers.get("Authorization") != "Bearer " + self.server.token:
            return self.send_error(401)
        try:
            length = int(self.headers.get("Content-Length", "0"))
            if not 0 < length <= 32 * 1024**2:
                return self.send_error(413)
            data = json.loads(self.rfile.read(length))
            if not isinstance(data, dict) or data.get("model") != "selected":
                return self.send_error(400)
        except ValueError:
            return self.send_error(400)
        data["model"] = self.server.model
        with transport(self.server.spec, self.path) as proc:
            try:
                proc.stdin.write(json.dumps(data).encode())
                proc.stdin.close()
                code = proc.stdout.readline(8).strip()
                if code != b"200":
                    return self.send_error(502, "Local model request failed")
                self.send_response(200)
                self.send_header("Content-Type", "text/event-stream" if data.get("stream") else "application/json")
                self.end_headers()
                while chunk := proc.stdout.read1(65536):
                    self.wfile.write(chunk)
            finally:
                if proc.poll() is None:
                    proc.kill()


@contextmanager
def bridge(spec, model):
    with ThreadingHTTPServer(("127.0.0.1", 0), Completion) as server:
        server.token = secrets.token_urlsafe(32)
        server.model = model
        server.spec = spec
        thread = Thread(target=server.serve_forever, args=(0.1,), daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/v1", server.token
        finally:
            server.shutdown()
            thread.join()


def launch(client, identity, extra=()):
    if identity.startswith("omarchy/"):
        recipe = identity.partition("/")[2]
        if client == "pi":
            return subprocess.call(["omarchy-agent", "--local-model", recipe])
        path, provider, model = output("omarchy-models", "overlay", "opencode", recipe).splitlines()
        env = dict(os.environ, OPENCODE_CONFIG=path,
                   OPENCODE_CONFIG_CONTENT=json.dumps({"model": provider + "/" + model}))
        return subprocess.call(["opencode", *extra, "--standalone"], env=env)
    spec, item = target(identity, client)
    context = item.get("context") or 4096
    limit = min(16384, context // 2)
    with bridge(spec, item["model"]) as (url, token):
        if client == "opencode":
            provider = dict(name="Kiln", npm="@ai-sdk/openai-compatible",
                            options=dict(baseURL=url, apiKey=token),
                            models={"selected": dict(name=identity, limit=dict(context=context, output=limit))})
            settings = dict(model="kiln/selected", provider={"kiln": provider})
            return subprocess.call(["opencode", *extra, "--standalone"], env=dict(
                os.environ, OPENCODE_CONFIG_CONTENT=json.dumps(settings)))
        model = dict(id="selected", name=identity, baseUrl=url, contextWindow=context,
                     maxTokens=limit, input=["text"], reasoning=False,
                     cost=dict(input=0, output=0, cacheRead=0, cacheWrite=0))
        provider = dict(name="Kiln", baseUrl=url, apiKey=token, api="openai-completions", models=[model])
        with tempfile.TemporaryDirectory() as directory:
            extension = Path(directory) / "kiln.ts"
            extension.write_text('export default function(pi) { pi.registerProvider("kiln", '
                                 + json.dumps(provider) + '); }\n')
            return subprocess.call(["pi", "--extension", str(extension), "--provider", "kiln",
                                    "--model", "selected", *extra])

#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler
import email
import hashlib
import http.client
import json
import math
import os
from pathlib import Path
import re
import signal
import socketserver
import sys
import unittest


def vector(text):
    values = [0.0] * 64
    for word in re.findall(r"\w+", text.split("Query: ")[-1].lower()):
        values[hashlib.sha256(word.encode()).digest()[0] % 64] += 1
    size = math.sqrt(sum(v * v for v in values)) or 1
    return [v / size for v in values]


class Embedder(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def address_string(self):
        return "local"

    def reply(self, status, data):
        body = (data if isinstance(data, str) else json.dumps(data)).encode()
        self.send_response(status)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        waiting = Path.home() / "warming"
        self.reply(503 if waiting.exists() else 200, {})
        waiting.unlink(missing_ok=True)

    def do_POST(self):
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path == "/v1/systemone":
            assert data["model"] == "ajax-router"
            return self.reply(200, dict(answers={}))
        texts = [data["input"]] if isinstance(data["input"], str) else data["input"]
        if any(len(text) > 8000 for text in texts):
            return self.reply(400, dict(error="too long"))
        if "crash" in texts:
            os._exit(1)
        if data.get("encoding_format") == "base64":
            return self.reply(200, dict(data=[dict(embedding="AAAA")]))
        self.reply(200, dict(data=[dict(index=i, embedding=vector(t)) for i, t in enumerate(texts)]))


class Listener(Embedder):
    def do_POST(self):
        head = f"Content-Type: {self.headers['Content-Type']}\r\n\r\n".encode()
        form = email.message_from_bytes(head + self.rfile.read(int(self.headers["Content-Length"])))
        data = {p.get_param("name", header="content-disposition"): p.get_payload(decode=True) for p in form.get_payload()}
        if not data.pop("file").startswith(b"RIFF"):
            return self.reply(400, dict(error="unreadable"))
        data = {name: value.decode() for name, value in data.items()}
        if data["response_format"] != "verbose_json":
            return self.reply(200, dict(srt="1\n00:00:00,000 --> 00:00:03,000\n Hello\n", vtt="WEBVTT\n")[data["response_format"]])
        rows = [dict(id=0, start=0, end=1.5, text=" Hello"), dict(id=1, start=1.5, end=3, text=" world" + data["prompt"])]
        self.reply(200, dict(language=data["language"], duration=4.2, segments=rows))


def simulate():
    program = Path(sys.argv[0]).name
    args = sys.argv[1:]
    home = Path.home()
    if program in ("llama-server", "python"):
        router = program == "python"
        assert args[:4] == ["-I", "-m", "uvicorn", "jeff.server:app"] if router else "--embedding" in args
        if router:
            folder = Path(os.environ["JEFF_CHECKPOINT"]).parent
            assert (folder / "base/model.safetensors").exists() and os.environ["TRITON_CACHE_DIR"] == str(folder / "cache")
            assert len(list(Path(os.environ["JEFF_ADAPTERS"]).glob("*/adapter_model.safetensors"))) == 2
        with (home / "starts").open("a") as file:
            file.write("x")
        if (home / "broken").exists():
            sys.exit(1)
        signal.signal(signal.SIGTERM, lambda *_: os._exit(0))
        with socketserver.ThreadingUnixStreamServer(args[args.index("--uds" if router else "--host") + 1], Embedder) as server:
            server.serve_forever()
    elif program == "ffmpeg":
        source, dest = Path(args[args.index("-i") + 1]), Path(args[-1])
        if not source.read_bytes().startswith((b"RIFF", b"webm")):
            sys.exit(1)
        if source.read_bytes() == b"webm long":
            with dest.open("wb") as file:
                file.truncate(int(args[args.index("-fs") + 1]))
            return
        dest.write_bytes(b"RIFF " + " ".join(args[args.index("-i") + 2:-1]).encode())
    else:
        assert program == "whisper-server" and "-nlp" in args
        (home / "listener").write_text(" ".join(args))
        with socketserver.ThreadingUnixStreamServer(args[args.index("--host") + 1], Listener) as server:
            server.serve_forever()


if Path(sys.argv[0]).name not in ("llama-server", "python", "ffmpeg", "whisper-server"):
    import test_gateway

    class Abilities(unittest.TestCase):
        cli = test_gateway.Gateway.cli
        status = test_gateway.Gateway.status
        preview = test_gateway.Gateway.preview
        apply = test_gateway.Gateway.apply
        cleanup = test_gateway.Gateway.cleanup
        serve = test_gateway.Gateway.serve
        call = test_gateway.Gateway.call
        setUp = test_gateway.Gateway.setUp

        def enabled(self):
            return [a["name"] for a in self.status()["abilities"] if a["installed"]]

        def upload(self, audio=b"RIFF", key=None, **fields):
            parts = [f'--edge\r\nContent-Disposition: form-data; name="{name}"\r\n\r\n{value}\r\n'.encode() for name, value in fields.items()]
            if audio is not None:
                parts.append(b'--edge\r\nContent-Disposition: form-data; name="file"; filename="../a.webm"\r\n\r\n' + audio + b"\r\n")
            connection = http.client.HTTPConnection("127.0.0.1", self.port, timeout=15)
            connection.request("POST", "/v1/audio/transcriptions", b"".join(parts) + b"--edge--\r\n",
                               {"Authorization": "Bearer " + (key or self.key), "Content-Type": "multipart/form-data; boundary=edge"})
            reply = connection.getresponse()
            body = reply.read().decode()
            connection.close()
            return reply.status, body

        def test_install_replace_and_remove(self):
            self.assertEqual(self.enabled(), [])
            self.preview("enable", engine="paint", error=True)
            self.preview("disable", engine="search", error=True)
            self.apply("enable", engine="search", failure="checksum")
            self.apply("enable", engine="speak", failure="unpack")
            self.assertEqual(self.enabled(), [])
            self.assertEqual([p for p in self.store.iterdir() if p.is_dir()], [])
            old = self.store / "search-0123456789ab"
            old.mkdir()
            mine = self.store / "search-notes"
            mine.mkdir()
            self.apply("enable", engine="search")
            self.assertEqual(self.enabled(), ["search"])
            self.assertTrue(mine.exists() and not old.exists())
            self.preview("enable", engine="search", error=True)
            self.apply("disable", engine="search")
            self.assertEqual(self.enabled(), [])
            self.assertTrue(mine.exists())

        def test_tool_router_is_tried_before_use(self):
            listed = lambda **env: [a["name"] for a in json.loads(self.cli("studio", "status", **env))["abilities"]]
            self.assertNotIn("route", listed(MODE="cpu"))
            self.assertIn("route", listed())
            review = json.dumps(dict(action="enable", engine="route"))
            self.cli("studio", "preview", "--data", review, error=True, FREE="900")
            self.cli("studio", "preview", "--data", review, error=True, MODE="cpu")
            self.apply("enable", engine="route", failure="moved")
            (self.home / "broken").touch()
            self.apply("enable", engine="route", failure="start")
            self.assertEqual(self.enabled(), [])
            (self.home / "broken").unlink()
            self.apply("enable", engine="route")
            self.assertEqual(self.enabled(), ["route"])
            self.assertIn("route", listed(MODE="cpu"))
            self.apply("disable", engine="route")
            self.assertEqual(self.enabled(), [])

        def test_embeddings_start_on_demand(self):
            self.serve()
            ask = lambda text, **data: self.call("/v1/embeddings", input=text, **data)
            self.assertEqual(ask("hello")[0].status, 404)
            self.apply("enable", engine="search")
            self.assertFalse((self.home / "starts").exists())
            self.assertEqual(ask("hello", key="wrong")[0].status, 401)
            self.assertEqual(ask(7)[0].status, 400)
            (self.home / "warming").touch()
            reply, body = ask(["hello world", "bye"])
            self.assertEqual(reply.status, 200)
            self.assertEqual(json.loads(body)["model"], "kiln/search")
            self.assertEqual(json.loads(body)["data"][0]["embedding"], vector("hello world"))
            self.assertEqual(json.loads(ask("hi", encoding_format="base64")[1])["data"][0]["embedding"], "AAAA")
            self.assertEqual(ask("x" * 9000)[0].status, 400)
            self.assertEqual((self.home / "starts").read_text(), "x")
            self.assertEqual(ask("crash")[0].status, 502)
            self.assertEqual(ask("hello")[0].status, 200)
            self.assertEqual((self.home / "starts").read_text(), "xxx")
            (self.home / "broken").touch()
            self.assertEqual(ask("crash")[0].status, 502)
            self.assertEqual(ask("hello")[0].status, 502)
            self.apply("disable", engine="search")
            self.assertEqual(ask("hello")[0].status, 404)

        def test_transcribes_recordings(self):
            self.serve()
            self.assertEqual(self.upload()[0], 404)
            self.apply("enable", engine="listen")
            self.assertEqual(self.upload(key="wrong")[0], 401)
            self.assertEqual(json.loads(self.upload(prompt=" Ada")[1]), dict(text="Hello world Ada"))
            self.assertNotIn("Ada", (self.home / "listener").read_text())
            self.assertEqual(self.upload(b"webm")[0], 400)
            (self.home / "ffmpeg").symlink_to(Path(__file__).resolve())
            self.assertEqual(self.upload(b"webm", response_format="text"), (200, "Hello world\n"))
            self.assertEqual(self.upload(b"junk")[0], 400)
            self.assertEqual(self.upload(b"webm long")[0], 413)
            self.assertIn("-->", self.upload(response_format="srt")[1])
            self.assertEqual(self.upload(response_format="vtt")[1], "WEBVTT\n")
            full = json.loads(self.upload(response_format="verbose_json", language="fr")[1])
            self.assertEqual((full["language"], full["duration"], len(full["segments"])), ("fr", 4.2, 2))
            self.assertEqual(full["segments"][1]["start"], 1.5)
            for fields in (dict(language="--help"), dict(response_format="exe"), dict(audio=None), dict(audio=b"")):
                self.assertEqual(self.upload(**fields)[0], 400)

        def test_reads_text_aloud(self):
            self.env["LANG"] = "en_US.UTF-8"
            self.serve()
            say = lambda text="Hello", **data: self.call("/v1/audio/speech", input=text, **data)
            self.assertEqual(say()[0].status, 404)
            self.apply("enable", engine="speak")
            self.assertEqual(say(key="wrong")[0].status, 401)
            self.assertEqual(say(" ")[0].status, 400)
            reply, body = say("--help")
            self.assertEqual(reply.getheader("content-type"), "audio/wav")
            *spoken, command = json.loads(body[4:])
            self.assertEqual(spoken, [dict(lang="en"), 0, 1, "--help"])
            self.assertTrue(command.endswith("/kiln gateway voice"))
            body = say("Bonjour, ton assistant fonctionne sans connexion.", voice="nova", speed=1.5, response_format="wav")[1]
            self.assertEqual(json.loads(body[4:])[:3], [dict(lang="fr"), 6, 1.5])
            self.assertEqual(json.loads(say("Hej", language="sv")[1][4:])[0], dict(lang="sv"))
            self.assertEqual(say(response_format="mp3")[0].status, 502)
            (self.home / "ffmpeg").symlink_to(Path(__file__).resolve())
            for name, kind in dict(mp3="mpeg", opus="ogg", aac="aac", flac="flac", pcm="pcm").items():
                reply, body = say(response_format=name)
                self.assertEqual(reply.getheader("content-type"), "audio/" + kind)
                self.assertIn(b"-f ", body)
            self.assertEqual(say("unreadable")[0].status, 502)


if __name__ == "__main__":
    simulate() if "Abilities" not in globals() else unittest.main()

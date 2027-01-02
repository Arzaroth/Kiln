#!/usr/bin/env python3
from http.server import BaseHTTPRequestHandler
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
    for word in re.findall(r"\w+", text.lower()):
        values[hashlib.sha256(word.encode()).digest()[0] % 64] += 1
    size = math.sqrt(sum(v * v for v in values)) or 1
    return [v / size for v in values]


class Embedder(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def address_string(self):
        return "local"

    def reply(self, status, data):
        body = json.dumps(data).encode()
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
        texts = [data["input"]] if isinstance(data["input"], str) else data["input"]
        if any(len(text) > 8000 for text in texts):
            return self.reply(400, dict(error="too long"))
        if "crash" in texts:
            os._exit(1)
        if data.get("encoding_format") == "base64":
            return self.reply(200, dict(data=[dict(embedding="AAAA")]))
        self.reply(200, dict(data=[dict(index=i, embedding=vector(t)) for i, t in enumerate(texts)]))


def simulate():
    program = Path(sys.argv[0]).name
    args = sys.argv[1:]
    home = Path.home()
    if program == "llama-server":
        assert "--embedding" in args
        with (home / "starts").open("a") as file:
            file.write("x")
        if (home / "broken").exists():
            sys.exit(1)
        signal.signal(signal.SIGTERM, lambda *_: os._exit(0))
        with socketserver.ThreadingUnixStreamServer(args[args.index("--host") + 1], Embedder) as server:
            server.serve_forever()
    elif program == "ffmpeg":
        source, dest = Path(args[args.index("-i") + 1]), Path(args[-1])
        if not source.read_bytes().startswith((b"RIFF", b"webm")):
            sys.exit(1)
        dest.write_bytes(b"RIFF " + " ".join(args[args.index("-i") + 2:-1]).encode())
    elif program == "whisper-cli":
        audio = Path(args[args.index("-f") + 1]).read_bytes()
        if not audio.startswith(b"RIFF"):
            sys.exit(1)
        out = args[args.index("-of") + 1]
        language = args[args.index("-l") + 1]
        hint = args[args.index("--prompt") + 1] if "--prompt" in args else ""
        rows = [dict(offsets={"from": 0, "to": 1500}, text=" Hello"), dict(offsets={"from": 1500, "to": 3000}, text=f" world{hint}")]
        Path(out + ".json").write_text(json.dumps(dict(result=dict(language=language), transcription=rows)))
        Path(out + ".srt").write_text("1\n00:00:00,000 --> 00:00:03,000\n Hello\n")
        Path(out + ".vtt").write_text("WEBVTT\n")
    else:
        assert program == "sherpa-onnx-offline-tts" and not args[-1].startswith("-")
        flags = dict(arg[2:].split("=", 1) for arg in args[:-1])
        if "unreadable" in args[-1]:
            sys.exit(1)
        Path(flags["output-filename"]).write_bytes(
            b"RIFF" + json.dumps([flags["lang"], flags["sid"], flags["speed"], args[-1]]).encode())


if Path(sys.argv[0]).name not in ("llama-server", "ffmpeg", "whisper-cli", "sherpa-onnx-offline-tts"):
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
            self.assertEqual(json.loads(self.upload(prompt="!")[1]), dict(text="Hello world!"))
            self.assertEqual(self.upload(b"webm")[0], 400)
            (self.home / "ffmpeg").symlink_to(Path(__file__).resolve())
            self.assertEqual(self.upload(b"webm", response_format="text"), (200, "Hello world\n"))
            self.assertEqual(self.upload(b"junk")[0], 400)
            self.assertIn("-->", self.upload(response_format="srt")[1])
            self.assertEqual(self.upload(response_format="vtt")[1], "WEBVTT\n")
            full = json.loads(self.upload(response_format="verbose_json", language="fr")[1])
            self.assertEqual((full["language"], full["duration"], len(full["segments"])), ("fr", 3, 2))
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
            self.assertEqual(json.loads(body[4:]), ["en", "0", "1", " --help"])
            body = say("Bonjour, ton assistant fonctionne sans connexion.", voice="nova", speed=1.5, response_format="wav")[1]
            self.assertEqual(json.loads(body[4:])[:3], ["fr", "6", "1.5"])
            self.assertEqual(json.loads(say("Hej", language="sv")[1][4:])[0], "sv")
            self.assertEqual(say(response_format="mp3")[0].status, 502)
            (self.home / "ffmpeg").symlink_to(Path(__file__).resolve())
            for name, kind in dict(mp3="mpeg", opus="ogg", aac="aac", flac="flac", pcm="pcm").items():
                reply, body = say(response_format=name)
                self.assertEqual(reply.getheader("content-type"), "audio/" + kind)
                self.assertIn(b"-f ", body)
            self.assertEqual(say("unreadable")[0].status, 502)


if __name__ == "__main__":
    simulate() if "Abilities" not in globals() else unittest.main()

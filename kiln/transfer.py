import hashlib
import json
from contextlib import contextmanager

from kiln import runtime
from kiln.stack import Error


def report(stage, completed=0, total=0):
    print(json.dumps(dict(stage=stage, completed=completed, total=total)), flush=True)


@contextmanager
def channel(spec, path, mode):
    with runtime.transport(spec, path, mode) as proc:
        try:
            yield proc
        finally:
            proc.stdin.close()
            if proc.poll() is None:
                proc.kill()


def check(proc):
    if proc.stdout.readline(8).strip() not in (b"200", b"201"):
        raise Error("Ollama refused the transfer. Check the target and available disk.")


def stream(spec, path, body):
    with channel(spec, path, "live") as proc:
        proc.stdin.write(json.dumps(body).encode() + b"\n")
        proc.stdin.flush()
        check(proc)
        last = None
        for line in proc.stdout:
            progress = json.loads(line)
            if "error" in progress:
                raise Error("Ollama could not install this variant")
            if progress.get("status") == "success":
                return
            total = int(progress.get("total", 0))
            done = int(progress.get("completed", 0))
            tick = (progress.get("digest"), done * 200 // max(1, total))
            if tick != last:
                report("pulling" if total else "processing", done, total)
                last = tick
    raise Error("Transfer ended before Ollama confirmed installation")


def import_gguf(spec, model, path):
    with path.open("rb") as file:
        total = path.stat().st_size
        sha = hashlib.sha256()

        def copy(stage, write):
            file.seek(0)
            for chunk in iter(lambda: file.read(4 << 20), b""):
                write(chunk)
                report(stage, file.tell(), total)

        copy("hashing", sha.update)
        digest = "sha256:" + sha.hexdigest()
        with channel(spec, "/api/blobs/" + digest, str(total)) as proc:
            copy("uploading", proc.stdin.write)
            proc.stdin.close()
            check(proc)
    stream(spec, "/api/create", {"model": model, "files": {"model.gguf": digest}})

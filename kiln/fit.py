import re
import struct
from pathlib import Path

from kiln.stack import Error, output

GIB = 1 << 30


def capacity(service=None, container=None):
    memory = Path("/proc/meminfo").read_text()
    ram = int(re.search(r"MemAvailable:\s+(\d+)", memory)[1]) / 1048576
    try:
        cards = output("nvidia-smi", "--query-gpu=memory.free", "--format=csv,noheader,nounits")
        gpu = max(float(line) for line in cards.splitlines()) / 1024
    except (Error, ValueError):
        gpu = None
    disk = None
    if container:
        path = "/data" if service == "strata" else "/root/.ollama"
        try:
            stats = output("docker", "exec", container, "df", "-Pk", path)
            disk = int(stats.splitlines()[-1].split()[-3]) / 1048576
        except (Error, ValueError, IndexError):
            pass
    return dict(ram=ram, gpu=gpu, disk=disk)


def dimensions(field):
    layers = field("block_count")
    heads = field("attention.head_count")
    kv = field("attention.head_count_kv")
    dim = field("embedding_length") // heads if heads else 0
    width = (field("attention.key_length") or dim) + (field("attention.value_length") or dim)
    return dict(kv=2 * layers * kv * width, limit=field("context_length"))


def gguf_metadata(path):
    with path.open("rb") as file:
        header = file.read(2 << 20)
    if header[:4] != b"GGUF":
        raise Error("Expected a GGUF model file")

    def field(name):
        key = b"." + name.encode() + b"\x04\x00\x00\x00"
        i = header.find(key)
        return struct.unpack_from("<I", header, i + len(key))[0] if 0 <= i <= len(header) - len(key) - 4 else 0

    return dimensions(field)


def estimate(item, context, free):
    size = item.get("size")
    disk = item.get("disk", size)
    weights = item.get("weights", size)
    rate = item.get("kv")
    if not rate and weights:
        rate = (128 if weights <= 6 else 256 if weights <= 20 else 512) * 1024
    cache = rate * context / GIB if rate else None
    need = weights * 1.08 + cache + 0.75 if weights and cache else None
    gpu = free["gpu"] or 0
    if disk and free["disk"] is not None and free["disk"] < disk + 0.5:
        verdict = "diskLow"
    elif item.get("limit") and context > item["limit"]:
        verdict = "contextHigh"
    elif not need:
        verdict = "unknownFit"
    elif gpu >= need:
        verdict = "gpuFit"
    elif free["ram"] + gpu >= need + 2:
        verdict = "splitFit" if gpu else "ramFit"
    else:
        verdict = "memoryLow"
    return dict(free=free, cache=cache, need=need, heuristic=not bool(item.get("kv")),
                size=size, disk=disk, verdict=verdict, limit=item.get("limit"), quant=item.get("quant"))

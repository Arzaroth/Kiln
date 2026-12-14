from pathlib import Path


def config():
    return Path.home() / ".config" / "kiln"

__path__.append(str(Path(__file__).resolve().parents[1] / "crates/kiln-core/helpers"))

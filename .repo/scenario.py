from pathlib import Path
from evidence import install_qt, qml_scene

NODE = True
install = install_qt
SCENES = Path(__file__).with_name("scenes")


def capture(root):
    return qml_scene(root, SCENES / "Scene.qml")


def prepare(root):
    return ["node", SCENES / "measure.mjs"]


PATHS = (
    "Models.js",
    "Engine.qml",
    "Manager.qml",
    "Studio.qml",
    "Widget.qml",
    "Add",
    "ImageUpdates.qml",
    "i18n/",
    "tests/qml/",
)
SCENE = "Model manager with a simulated local service"
WORKLOAD = "Parse and filter 100 catalogs of 200 models including Node startup"

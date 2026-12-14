from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from kiln import config


class Sandbox(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.home = Path(temporary.name)
        self.enterContext(patch.dict("os.environ", HOME=str(self.home)))
        self.assertEqual(config(), self.home / ".config/kiln")

class CoreTests(Sandbox):
    def test_idle(self):
        self.assertFalse(config().exists())

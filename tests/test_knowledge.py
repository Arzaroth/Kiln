#!/usr/bin/env python3
import json
import os
from pathlib import Path
import time
import unittest

import test_gateway


class Knowledge(unittest.TestCase):
    cli = test_gateway.Gateway.cli
    status = test_gateway.Gateway.status
    preview = test_gateway.Gateway.preview
    apply = test_gateway.Gateway.apply
    cleanup = test_gateway.Gateway.cleanup
    runtime = test_gateway.Gateway.runtime
    serve = test_gateway.Gateway.serve
    call = test_gateway.Gateway.call

    def setUp(self):
        test_gateway.Gateway.setUp(self)
        self.docs = self.home / "Docs"
        self.docs.mkdir()
        self.write("garden.md", "water the tomato plants every second evening")

    def write(self, name, text):
        path = self.docs / name
        path.parent.mkdir(exist_ok=True)
        path.write_text(text)
        return path

    def search(self, text):
        return [hit["file"].split("/")[-1] for hit in json.loads(self.cli("knowledge", "search", "--data", "-", stdin=json.dumps(dict(text=text))))]

    def known(self):
        return self.status()["knowledge"]

    def test_folders_are_reviewed_indexed_and_removed(self):
        self.preview("index", text=str(self.docs), error=True)
        self.apply("enable", engine="search")
        self.write("page.html", "<script>secret engine parts</script><p>repair the bicycle chain with oil</p>")
        self.write("photo.png", "water the tomato plants every second evening")
        self.write(".hidden.md", "water the tomato plants every second evening")
        self.write("node_modules/a.md", "water the tomato plants every second evening")
        (self.docs / "away.md").symlink_to("/etc/passwd")
        Path(os.fsdecode(bytes(self.docs) + b"/odd\xff.txt")).write_text("water the tomato plants every second evening")
        (self.home / ".private").mkdir()
        empty = self.home / "Empty"
        empty.mkdir()
        for folder in ("Docs", str(self.home), "/", str(self.home / ".private"), str(empty), str(self.home / "none")):
            self.preview("index", text=folder, error=True)
        plan = self.preview("index", text="~/Docs")
        self.assertEqual((plan["path"], plan["files"]), (str(self.docs), 2))
        self.assertEqual(self.known()["folders"], [])
        self.apply("index", text="~/Docs")
        self.assertEqual(self.known()["folders"], [dict(path=str(self.docs), files=2, unread=0)])
        self.preview("index", text=str(self.docs), error=True)
        self.assertEqual(self.search("water the tomato plants every evening"), ["garden.md"])
        self.assertEqual(self.search("repair the bicycle chain"), ["page.html"])
        self.assertEqual(self.search("quantum chromodynamics lattice"), [])
        self.assertEqual((self.root / "knowledge/index").stat().st_mode & 0o77, 0)
        self.apply("unindex", text=str(self.docs))
        self.assertEqual(self.known()["folders"], [])
        self.assertEqual((self.root / "knowledge/index").read_text(), "{}")
        self.assertTrue((self.docs / "garden.md").exists())

    def test_refresh_follows_changes(self):
        self.apply("enable", engine="search")
        self.apply("index", text=str(self.docs))
        self.write("garden.md", "sharpen kitchen knives with a whetstone")
        gone = self.write("extra.txt", "boil the pasta for eleven minutes")
        self.write("scan.pdf", "not a pdf")
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("sharpen knives with a whetstone"), ["garden.md"])
        self.assertEqual(self.search("boil the pasta eleven minutes"), ["extra.txt"])
        gone.unlink()
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("boil the pasta eleven minutes"), [])
        (self.home / "broken").touch()
        self.write("later.md", "fold the paper crane wings downwards")
        self.write("garden.md", "prune the apple tree in late winter")
        self.cli("knowledge", "refresh", error=True)
        (self.home / "broken").unlink()
        self.assertEqual(self.search("sharpen knives with a whetstone"), [])
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("fold the paper crane wings"), ["later.md"])

    def test_a_folder_turned_into_a_link_is_not_followed(self):
        self.apply("enable", engine="search")
        self.apply("index", text=str(self.docs))
        private = self.home / ".private"
        private.mkdir()
        (private / "diary.md").write_text("water the tomato plants every second evening")
        self.docs.rename(self.home / "Old")
        self.docs.symlink_to(private)
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("water the tomato plants every evening"), [])
        self.assertEqual(self.known()["folders"], [dict(path=str(self.docs), files=0, unread=0)])

    def test_unreadable_pdfs_are_reported_without_their_old_text(self):
        self.apply("enable", engine="search")
        (self.docs / "garden.md").unlink()
        self.write("lease.pdf", "the lease ends on the last day of march")
        self.assertIn("Poppler", self.preview("index", text=str(self.docs), error=True))
        reader = self.home / "pdftotext"
        reader.write_text('#!/bin/sh\n[ "$1" = -v ] || exec /usr/bin/cat "$4"\n')
        reader.chmod(0o755)
        self.apply("index", text=str(self.docs))
        self.assertEqual(self.search("when the lease ends"), ["lease.pdf"])
        reader.unlink()
        self.write("lease.pdf", "the lease ends on the first day of april this year")
        self.write("new.pdf", "the boiler is serviced every autumn")
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("when the lease ends"), [])
        self.assertEqual(self.known()["folders"][0]["unread"], 2)
        reader.write_text('#!/bin/sh\nexec /usr/bin/cat "$4"\n')
        reader.chmod(0o755)
        self.cli("knowledge", "refresh")
        self.assertEqual(self.search("the boiler is serviced every autumn"), ["new.pdf"])
        self.assertEqual(self.known()["folders"], [dict(path=str(self.docs), files=2, unread=0)])

    def test_only_the_knowledge_model_sees_passages_and_memories(self):
        local = self.runtime("local")
        remote = self.runtime("remote")
        self.serve(extra=dict(far=dict(kind="openai", port=remote.server_port)), near=local)
        names = lambda: [m["id"] for m in json.loads(self.call("/v1/models")[1])["data"]]
        self.assertNotIn("kiln/knowledge", names())
        for text in ("", "x" * 501, "two\nlines"):
            self.preview("remember", text=text, error=True)
        self.preview("forget", text="I grow basil", error=True)
        self.apply("remember", text=" I grow basil ")
        self.assertEqual(self.known()["memories"], ["I grow basil"])
        self.assertIn("kiln/knowledge", names())
        self.apply("enable", engine="search")
        self.apply("index", text=str(self.docs))

        def ask(content, model="kiln/knowledge", before=()):
            reply, _ = self.call(model=model, messages=[*before, dict(role="user", content=content)])
            self.assertEqual(reply.status, 200)
            return reply.getheader("x-kiln-passages"), local.seen[-1]["messages"]

        question = "water the tomato plants every evening"
        self.assertEqual(ask(question, "kiln/auto"), ("0", [dict(role="user", content=question)]))
        count, messages = ask(question)
        self.assertEqual(count, "1")
        self.assertIn("I grow basil", messages[0]["content"])
        self.assertIn("garden.md", messages[0]["content"])
        self.assertTrue(messages[0]["content"].endswith("\n" + question))
        count, messages = ask([dict(type="text", text="and the tomato?")], before=[dict(role="user", content=question), dict(role="assistant", content="ok")])
        self.assertEqual((count, messages[0]["content"]), ("1", question))
        self.assertIn("garden.md", messages[2]["content"][0]["text"])
        self.assertEqual(ask("quantum chromodynamics lattice theory and its many open problems")[0], "0")
        self.assertEqual(remote.seen, [])
        self.assertNotIn("tomato", "".join(p.read_text() for p in self.folder.iterdir() if p.is_file()))
        self.apply("forget", text="I grow basil")
        self.apply("unindex", text=str(self.docs))
        self.assertEqual(ask(question)[1], [dict(role="user", content=question)])

    def test_the_gateway_notices_new_files(self):
        self.apply("enable", engine="search")
        self.apply("index", text=str(self.docs))
        self.write("new.md", "polish the brass lantern with vinegar")
        self.serve(near=self.runtime("local"))
        question = dict(model="kiln/knowledge", messages=[dict(role="user", content="polish the brass lantern with vinegar today")])
        for _ in range(100):
            if self.call(**question)[0].getheader("x-kiln-passages") == "1":
                return
            time.sleep(0.05)
        self.fail("new file was not indexed")


if __name__ == "__main__":
    unittest.main()

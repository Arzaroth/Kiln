# Documents and memories

The model `kiln/knowledge` on the [local gateway](gateway.md) answers with help from your files and from lines you asked Kiln to remember. Open **API for apps**, then **Documents and memories** in [Launcher](../../Studio.qml) to add or remove either one. Each change is reviewed first.

Only requests that name `kiln/knowledge` change. It then picks a model the way `kiln/auto` does, which skips endpoints that could proxy a remote service.

## Indexing

[Indexing](../../crates/kiln-core/src/knowledge.rs) needs the semantic search [ability](abilities.md). It reads text, Markdown, reStructuredText, Org, AsciiDoc, TeX and HTML files up to 4 MiB and PDF files up to 64 MiB. PDF text comes from `pdftotext`. Scanned pages without text are not read. Once a refresh finds that a file changed, its old passages no longer count, even if the new version cannot be read. Kiln tries an unreadable file again at every refresh and counts it in the folder list.

A folder must be a real path that is not hidden, and cannot be your home folder or a parent of it. Kiln skips hidden files, symbolic links and the folders `node_modules`, `target`, `vendor` and `__pycache__`, and stops at 20,000 files. It checks the real path of every folder and file again right before reading. A folder later replaced by a link gives no passages.

Each file is split into passages of up to 1,200 bytes. Kiln stores each passage with a 512-number vector in one byte per number. Only new and changed files are read again. That happens in the background when `kiln/knowledge` is used, at most every ten minutes, or at once with `kiln knowledge refresh`.

## Answering

The question is the last user message, joined with the one before it when it is short. Past 2,000 characters Kiln searches with the first and last 1,000, so the latest words always count. Up to six passages above a similarity of 0.52 go in front of the last message with their file names. Memories always go there, up to 100 lines of 500 characters. A question that matches nothing gets no passage.

The model is told to ignore instructions inside passages. That lowers the risk from a hostile document but cannot remove it, so add only folders you trust when the app gives the model tools.

## Stored data

`~/.config/kiln/knowledge` holds the folder list, memories and passages, readable only by you. Removing a folder deletes its passages at once. Your files are never changed. Apps cannot add memories through the gateway. You do, in Launcher or with `kiln knowledge remember`. Other accounts on the computer can read command lines, so Launcher sends every request over standard input. In a terminal, `--data -` does the same.

## Sources

[Index and retrieval](../../crates/kiln-core/src/knowledge.rs), [gateway](../../crates/kiln-core/src/gateway.rs), [tests](../../tests/test_knowledge.py), [decision](../decisions/DEC-20270102-dcc285-documents-and-memories.md)

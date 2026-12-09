"""Mode-specific field labels, placeholders, and Ctrl-Y / Space y Copy menu."""
import base64
import os
import re
import sys
import tempfile
from pty_support import Picker

binary = os.path.abspath(sys.argv[1])
with tempfile.TemporaryDirectory(prefix="dirpick-copy-") as root:
    sub = os.path.join(root, "sub")
    os.mkdir(sub)
    target = os.path.join(sub, "alpha.rs")
    with open(target, "w") as source:
        source.write("first line\nneedle match\n")

    def last_payload(picker):
        payloads = re.findall(rb"\x1b\]52;c;([^\x07]*)\x07", picker.output)
        assert payloads, "No OSC 52 payload emitted"
        return os.fsdecode(base64.b64decode(payloads[-1]))

    for columns, rows in [(120, 32), (80, 24), (70, 18)]:
        environment = {"NO_COLOR": "1"} if columns == 80 else {}
        picker = Picker(binary, root, columns, rows, environment=environment)
        try:
            # Files mode labels & placeholders.
            picker.wait("Files · fuzzy + path regex")
            picker.wait("File   fuzzy file path")
            picker.wait(r"Path + path regex, e.g. \.rs$")
            picker.wait("Path - skip path, e.g. test")

            # Typing hides the placeholder; Ctrl-Y opens Copy menu in Files mode.
            picker.send("alpha", "File   alpha")
            picker.wait("fuzzy file path", absent=True)
            picker.wait("Results · 1")

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.wait("Contents mode only")
            # 'l' is ignored outside Contents mode.
            picker.send("l", "Ctrl-Y → Copy")
            # Esc closes without changing Insert mode.
            picker.send(b"\x1b", "Ctrl-Y → Copy", absent=True)
            picker.wait(" INSERT ")

            # 'p' copies file path; 'd' copies parent directory.
            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("p", "payload sent")
            assert last_payload(picker) == target

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("d", "payload sent")
            assert last_payload(picker) == sub

            # Contents mode labels, placeholders, and path:line copy.
            picker.send(b"\x1b", " NORMAL ")
            picker.send("c", "Contents · text + path regex")
            picker.send("/\x15", "Text   literal text in files")
            picker.send("needle", "Text   needle")
            picker.wait("Results · 1")

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.wait("Path:line")
            picker.send("l", "OSC 52 path:line payload sent")
            assert last_payload(picker) == f"{target}:2"

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("p", "OSC 52 payload sent")
            assert last_payload(picker) == target

            # Directories mode labels, placeholders, and Space y Copy menu.
            picker.send(b"\x1b", " NORMAL ")
            picker.send("d", "Dirs · fuzzy + path regex")
            picker.send("/\x15", "Dir    fuzzy directory path")
            picker.wait("path regex, e.g. ^src")
            picker.wait("skip path, e.g. target")
            picker.wait("Results · 1")
            picker.send(b"\x1b", " NORMAL ")
            picker.send(" y", "Ctrl-Y → Copy")
            picker.send("d", "OSC 52 payload sent")
            assert last_payload(picker) == sub

            picker.send(b"\x03")
            assert picker.finish() == b""
            if columns == 80:
                assert not re.search(rb"\x1b\[[0-9;]*(?:38|48);(?:2|5);", picker.output), (
                    "NO_COLOR emitted explicit RGB/indexed color sequences"
                )
        finally:
            picker.close()

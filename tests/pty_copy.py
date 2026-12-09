"""Mode-specific field labels, placeholders, symlinks, and Ctrl-Y / y Copy menu."""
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

    ext = os.path.join(root, "external-src")
    os.mkdir(ext)
    ext_just = os.path.join(ext, "justfile")
    with open(ext_just, "w") as source:
        source.write("default:\n    @echo symlinked justfile\n")
    os.symlink(ext_just, os.path.join(sub, "justfile"))

    def last_payload(picker):
        payloads = re.findall(rb"\x1b\]52;c;([^\x07]*)\x07", picker.output)
        assert payloads, "No OSC 52 payload emitted"
        return os.fsdecode(base64.b64decode(payloads[-1]))

    for columns, rows in [(120, 32), (80, 24), (70, 18)]:
        environment = {"NO_COLOR": "1"} if columns == 80 else {}
        picker = Picker(binary, root, columns, rows, environment=environment)
        try:
            # Files mode labels, placeholders, and symlinked justfile discovery.
            picker.wait(" NAV ")
            picker.wait("Files · fuzzy + path regex")
            picker.wait("File   fuzzy file path")
            picker.wait(r"Path + path regex, e.g. \.rs$")
            picker.wait("Path - skip path, e.g. test")
            picker.wait("sub/justfile")

            # '/' enters EDIT; typing hides the placeholder; Ctrl-Y opens Copy menu.
            picker.send("/alpha", "File   alpha")
            picker.wait(" EDIT ")
            picker.wait("fuzzy file path", absent=True)
            picker.wait("Results · 1")

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.wait("Contents mode only")
            # 'l' is ignored outside Contents mode.
            picker.send("l", "Ctrl-Y → Copy")
            # Esc closes without leaving EDIT.
            picker.send(b"\x1b", "Ctrl-Y → Copy", absent=True)
            picker.wait(" EDIT ")

            # 'p' copies file path; 'd' copies parent directory.
            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("p", "payload sent")
            assert last_payload(picker) == target

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("d", "payload sent")
            assert last_payload(picker) == sub

            # Tab and F1-F3 switch modes without leaving EDIT; Esc returns to NAV.
            picker.send("\t", "▸[F2] Dirs")
            picker.wait(" EDIT ")
            picker.send("\t", "▸[F3] Contents")
            picker.wait(" EDIT ")
            picker.send(b"\x1bOP", "▸[F1] Files")
            picker.wait(" EDIT ")
            picker.send(b"\x1bOQ", "▸[F2] Dirs")
            picker.wait(" EDIT ")
            picker.send(b"\x1bOR", "▸[F3] Contents")
            picker.wait(" EDIT ")
            picker.send("\x15needle", "Text   needle")
            picker.wait("Results · 1")

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.wait("Path:line")
            picker.send("l", "OSC 52 path:line payload sent")
            assert last_payload(picker) == f"{target}:2"

            picker.send(b"\x19", "Ctrl-Y → Copy")
            picker.send("p", "OSC 52 payload sent")
            assert last_payload(picker) == target

            # 1-key 'd' from NAV opens Directories; 'y' opens Copy menu in NAV.
            picker.send(b"\x1b", " NAV ")
            picker.send("d", "Dirs · fuzzy + path regex")
            picker.wait(" NAV ")
            picker.send("/\x15", "Dir    fuzzy directory path")
            picker.wait("path regex, e.g. ^src")
            picker.wait("skip path, e.g. target")
            picker.send(b"\x1b", " NAV ")
            picker.send("j")  # select 'sub' (after 'external-src')
            picker.send("y", "Ctrl-Y → Copy")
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

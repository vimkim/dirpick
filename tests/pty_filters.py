"""Exercise visible filter editing and traversal controls through a real PTY."""
import os
import sys
import tempfile
from pty_support import Picker

binary = sys.argv[1]
with tempfile.TemporaryDirectory(prefix="dirpick-filters-") as root:
    for name in ["kept.rs", "notes.txt", ".secret.rs", "ignored.rs"]:
        with open(os.path.join(root, name), "w") as source:
            source.write(f"preview of {name}\n")
    with open(os.path.join(root, ".ignore"), "w") as rules:
        # Keep the rule's preview text distinct from the candidate name so an
        # absent-result assertion cannot mistake source text for a result.
        rules.write("ignored.*\n!.secret.rs\n")
    for columns, rows in [(120, 32), (70, 18)]:
        picker = Picker(binary, root, columns, rows, environment={"NO_COLOR": "1"})
        wait_for, send = picker.wait, picker.send
        try:
            wait_for("Path +")
            wait_for("Path -")
            wait_for("Hidden:off")
            wait_for("Ignored:off")
            wait_for("kept.rs")
            send(b"+[", "Invalid Path + regex")
            wait_for("kept.rs", absent=True)
            send(b"\x15\\.rs$", "kept.rs")
            send(b"\x1b[Bkept", "No matching files")
            send(b"\x15[", "Invalid Path - regex")
            send(b"\x15", "kept.rs")
            # Up returns from Path - to Path +; clearing Path + reveals notes.
            send(b"\x1b[A\x15", "notes.txt")
            send(b"\x1b[Ano-such", "No matching files")
            send(b"\x15", "kept.rs")
            # File -> Path + -> Path - -> NAV, then Ctrl-L -> Scope -> Esc -> NAV -> / -> File.
            send(b"\x1b[B\x1b[B\x1b[B", " NAV ")
            send(b"\x0c", "> Scope")
            send(b"\x1b", " NAV ")
            send(b"/", "> File  ")
            send(b"\x1b", " NAV ")
            send(b" h", "Hidden:on")  # Space h
            wait_for(".secret.rs")
            wait_for("ignored.rs", absent=True)
            send(b" i", "Ignored:on")  # Space i
            wait_for("ignored.rs")
            send(b" h", "Hidden:off")
            wait_for(".secret.rs", absent=True)
            wait_for("ignored.rs")
            send(b"-ignored", "ignored.rs", absent=True)
            send(b"\x1b", " NAV ")
            send(b" ?", "Keyboard help")
            send(b"\x1b[6~", "Space h / i")
            send(b"\x1b", "Keyboard help", absent=True)
            picker.send(b"\x03")
            assert picker.finish() == b""
        finally:
            picker.close()

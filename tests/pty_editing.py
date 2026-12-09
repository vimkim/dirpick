"""Shell-style field editing through real terminal key sequences."""
import os
import sys
import tempfile
from pathlib import Path

from pty_support import Picker


binary = os.path.abspath(sys.argv[1])
with tempfile.TemporaryDirectory(prefix="dirpick-editing-") as root:
    Path(root, "needle.rs").write_text("fn main() {}\n")
    picker = Picker(binary, root, 120, 32)
    try:
        def edit(keys, text, label="File  ", placeholder=None):
            prefix = f"> {label} "
            expected = prefix + (placeholder if text == "" and placeholder else text)
            picker.send(keys, expected)
            row = next(row for row in picker.screen.text().splitlines() if prefix in row)
            value = row.split(prefix, 1)[1].split("│", 1)[0].rstrip()
            if text == "":
                assert placeholder is None or value == placeholder, (value, placeholder)
            else:
                assert value == text.rstrip(), (value, text)

        picker.wait(" NAV ")
        picker.send("/needle extra", "File   needle extra")
        picker.wait("No matching files")
        picker.send(b"\x17", "File   needle extra", absent=True)
        picker.wait("File   needle ")
        picker.wait("Results · 1")
        picker.wait("needle.rs")

        # Line/character movement and deletion use the input library.
        edit(b"\x15alpha omega", "alpha omega")
        edit(b"\x01>", ">alpha omega")
        edit(b"\x05<", ">alpha omega<")
        edit(b"\x02!", ">alpha omega!<")
        edit(b"\x0b", ">alpha omega!")
        edit(b"\x0b", ">alpha omega!")  # End-of-field is a no-op.
        edit(b"\x01\x04", "alpha omega!")  # Ctrl-D deletes forward.
        edit(b"\x05\x08", "alpha omega")  # Ctrl-H / Backspace deletes back.
        edit(b"\x01\x0b", "", placeholder="fuzzy file path")

        # Ctrl arrows and Ctrl-Delete reach word operations on Linux terminals.
        edit("one two three", "one two three")
        edit(b"\x1b[1;5DX", "one two Xthree")
        edit(b"\x01\x1b[1;5CY", "one Ytwo Xthree")
        edit(b"\x01\x1b[3;5~", "Ytwo Xthree")
        edit(b"\x01\x1b[1;5CZ", "Ytwo ZXthree")
        edit(b"\x05\x1b[1;5DQ", "Ytwo QZXthree")
        edit(b"\x01\x1b[3;5~", "QZXthree")  # Ctrl-Delete.
        edit(b"\x05\x1b[3;5~", "QZXthree")
        edit(b"\x01\x1b[1;5D\x17", "QZXthree")  # Start-of-field is a no-op.
        edit(b"\x15one two", "one two")
        edit(b"\x17", "one ")  # Ctrl-W.

        # Ctrl-W keeps punctuation within a word, skips trailing whitespace,
        # and leaves the text after the cursor intact.
        edit(b"\x15one path/to-file.rs   ", "one path/to-file.rs   ")
        edit(b"\x17", "one ")
        edit("two tail", "one two tail")
        edit(b"\x1b[1;5D\x02\x17", "one  tail")
        edit("new", "one new tail")
        edit(b"\x15", "", placeholder="fuzzy file path")
        edit(b"\x17\x17", "", placeholder="fuzzy file path")

        # Library cursor indices are codepoints; drawing uses UTF-8 offsets.
        edit("한글 café 😀 tail", "한글 café 😀 tail")
        edit(b"\x1b[1;5D\x02\x17", "한글 café  tail")
        edit("새말", "한글 café 새말 tail")
        edit(b"\x15", "", placeholder="fuzzy file path")
        edit("cafe\u0301", "cafe\u0301")
        edit(b"\x7f", "caf")  # Delete the entire composed grapheme.
        edit(b"\x17needle", "needle")
        picker.wait("Results · 1")

        # The same editing applies to filters and to the unapplied scope field.
        for label, keys, initial, expected, placeholder in [
            ("Path +", b"\x1b[B", "rs extra", "rs ", r"path regex, e.g. \.rs$"),
            ("Path -", b"\x1b[B", "skip extra", "skip ", "skip path, e.g. test"),
            ("Scope", b"\x0c\x15", "unapplied extra", "unapplied ", "directory path"),
        ]:
            edit(keys + initial.encode(), initial, label)
            edit(b"\x17", expected, label)
            edit(b"\x01\x0b", "", label, placeholder=placeholder)
        # Global Ctrl-F and Ctrl-L still focus fields and enter EDIT.
        edit(b"\x06", "needle")
        picker.wait("Results · 1")
        picker.send(b"\x1b", " NAV ")
        picker.send(b"\x17\x01\x05\x02\x0b\x1b[1;5D\x1b[1;5C\x1b[3;5~", "  File   needle")
        picker.wait(" NAV ")
        edit(b"\x0c", "", "Scope", placeholder="directory path")
        picker.wait(" EDIT ")
        edit(b"\x06", "needle")

        picker.send(b"\x1b", " NAV ")
        picker.send(" ?", "Keyboard help")
        picker.send(b"\x1b[6~", "Ctrl-W")
        picker.send(b"\x1b", " NAV ")
        picker.send(b"\x03")
        assert picker.finish() == b"", "Terminal output leaked to stdout"
    finally:
        picker.close()

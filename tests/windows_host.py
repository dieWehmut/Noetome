"""Detect an executable Windows PowerShell host for native-boundary tests."""

from __future__ import annotations

import errno
import os
from pathlib import Path
import shutil
import subprocess


def powershell() -> str | None:
    if os.name == "nt":
        return shutil.which("powershell.exe")

    shell = Path("/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe")
    if not shell.is_file() or not shutil.which("wslpath"):
        return None

    try:
        subprocess.run(
            [
                str(shell),
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "exit 0",
            ],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=True,
            timeout=20,
        )
    except OSError as error:
        if error.errno == errno.ENOEXEC:
            return None
        raise
    return str(shell)

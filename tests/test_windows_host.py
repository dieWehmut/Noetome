"""Mocked PowerShell host discovery without launching a shell."""

import errno
import os
from pathlib import Path
import shutil
import subprocess
import unittest
from unittest.mock import patch

if __package__:
    from . import windows_host
else:
    import windows_host


WSL_POWERSHELL = Path("/mnt/c/Windows/System32/WindowsPowerShell/v1.0/powershell.exe")
NATIVE_POWERSHELL = r"C:\Windows\System32\WindowsPowerShell\v1.0\powershell.exe"


class WindowsHostTests(unittest.TestCase):
    def setUp(self):
        os_patcher = patch.object(windows_host, "os", wraps=os)
        self.host_os = os_patcher.start()
        self.addCleanup(os_patcher.stop)
        self.host_os.name = "posix"

        shutil_patcher = patch.object(windows_host, "shutil", wraps=shutil)
        self.host_shutil = shutil_patcher.start()
        self.addCleanup(shutil_patcher.stop)
        self.host_shutil.which.return_value = "/usr/bin/wslpath"

        subprocess_patcher = patch.object(windows_host, "subprocess", wraps=subprocess)
        self.host_subprocess = subprocess_patcher.start()
        self.addCleanup(subprocess_patcher.stop)
        self.host_subprocess.run.return_value = subprocess.CompletedProcess([], 0)

        exists_patcher = patch.object(windows_host.Path, "is_file", return_value=True)
        self.shell_is_file = exists_patcher.start()
        self.addCleanup(exists_patcher.stop)

    def test_windows_uses_path_lookup_without_starting_a_process(self):
        self.host_os.name = "nt"
        self.host_shutil.which.return_value = NATIVE_POWERSHELL

        self.assertEqual(windows_host.powershell(), NATIVE_POWERSHELL)

        self.host_shutil.which.assert_called_once_with("powershell.exe")
        self.shell_is_file.assert_not_called()
        self.host_subprocess.run.assert_not_called()

    def test_windows_missing_path_entry_returns_none(self):
        self.host_os.name = "nt"
        self.host_shutil.which.return_value = None

        self.assertIsNone(windows_host.powershell())

        self.host_shutil.which.assert_called_once_with("powershell.exe")
        self.shell_is_file.assert_not_called()
        self.host_subprocess.run.assert_not_called()

    def test_wsl_missing_fixed_shell_returns_none_without_probe(self):
        self.shell_is_file.return_value = False

        self.assertIsNone(windows_host.powershell())

        self.host_subprocess.run.assert_not_called()

    def test_wsl_missing_wslpath_returns_none_without_probe(self):
        self.host_shutil.which.return_value = None

        self.assertIsNone(windows_host.powershell())

        self.host_shutil.which.assert_called_once_with("wslpath")
        self.host_subprocess.run.assert_not_called()

    def test_wsl_available_returns_fixed_shell_after_bounded_probe(self):
        self.assertEqual(windows_host.powershell(), str(WSL_POWERSHELL))

        self.host_shutil.which.assert_called_once_with("wslpath")
        self.host_subprocess.run.assert_called_once()
        command = self.host_subprocess.run.call_args.args[0]
        options = self.host_subprocess.run.call_args.kwargs
        self.assertEqual(command[0], str(WSL_POWERSHELL))
        self.assertIs(options["check"], True)
        self.assertEqual(options["timeout"], 20)

    def test_wsl_enoexec_returns_none(self):
        self.host_subprocess.run.side_effect = OSError(errno.ENOEXEC, "synthetic exec format error")

        self.assertIsNone(windows_host.powershell())

        self.host_subprocess.run.assert_called_once()

    def test_wsl_other_os_errors_propagate(self):
        errors = (
            OSError(errno.EACCES, "synthetic permission denied"),
            OSError(errno.ENOENT, "synthetic missing executable"),
        )
        for error in errors:
            with self.subTest(errno=error.errno):
                self.host_subprocess.run.reset_mock()
                self.host_subprocess.run.side_effect = error

                with self.assertRaises(OSError) as caught:
                    windows_host.powershell()

                self.assertIs(caught.exception, error)
                self.host_subprocess.run.assert_called_once()

    def test_wsl_nonzero_exit_propagates(self):
        error = subprocess.CalledProcessError(1, [str(WSL_POWERSHELL)])
        self.host_subprocess.run.side_effect = error

        with self.assertRaises(subprocess.CalledProcessError) as caught:
            windows_host.powershell()

        self.assertIs(caught.exception, error)
        self.host_subprocess.run.assert_called_once()

    def test_wsl_timeout_propagates(self):
        error = subprocess.TimeoutExpired(str(WSL_POWERSHELL), 20)
        self.host_subprocess.run.side_effect = error

        with self.assertRaises(subprocess.TimeoutExpired) as caught:
            windows_host.powershell()

        self.assertIs(caught.exception, error)
        self.host_subprocess.run.assert_called_once()


if __name__ == "__main__":
    unittest.main()

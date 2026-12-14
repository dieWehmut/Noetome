"""Write the blind copy separately from its sealed answer key, without replacing files."""
from contextlib import contextmanager
import json
import os
from pathlib import Path
import stat

from .extract_t01_fixtures import digest, encoded, require


MAP = "labels.json"
LIMIT = 8 * 1024 * 1024


@contextmanager
def _directory(path, private=False):
    require(path.is_absolute() and path.resolve(strict=True) == path, "unexpected packet directory")
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
        info = os.fstat(fd)
        if private:
            require(info.st_uid == os.getuid() and stat.S_IMODE(info.st_mode) == 0o700, "unprotected directory")
        yield fd
        require(path.resolve(strict=True) == path and os.path.samestat(info, path.stat()), "packet directory changed")
    finally:
        os.close(fd)


def _read(fd, name, private=False):
    with os.fdopen(os.open(name, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=fd), "rb") as file:
        info = os.fstat(file.fileno())
        require(stat.S_ISREG(info.st_mode) and info.st_nlink == 1 and info.st_size <= LIMIT, "invalid packet file")
        if private:
            require(info.st_uid == os.getuid() and stat.S_IMODE(info.st_mode) == 0o600, "unprotected file")
        data = file.read(LIMIT + 1)
        require(len(data) == info.st_size, "packet file changed")
        return data


def _write(fd, name, data):
    flags = os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW
    with os.fdopen(os.open(name, flags, 0o600, dir_fd=fd), "wb") as file:
        file.write(data)
        file.flush()
        os.fsync(file.fileno())


def _build(units, entries, trace_sha, labels=None):
    from .t02_blind import make_packet
    from .t02_print import render_sheets

    index, sheets, key = make_packet(units, entries, labels=labels)
    files = {"sample-index.json": encoded(index) + b"\n", "sheets.json": encoded(sheets) + b"\n",
             "盲审.html": render_sheets(sheets).encode()}
    hashes = {name: digest(data) for name, data in files.items()}
    sealed = encoded({"labels": key, "trace_sha256": trace_sha, "blind_sha256": hashes}) + b"\n"
    require(max(map(len, [sealed, *files.values()])) <= LIMIT, "packet size limit")
    return sealed, files, {"sealed_sha256": digest(sealed), "blind_sha256": hashes,
                            "trace_sha256": trace_sha, "signoff": "pending"}


def packet(output: Path, secret: Path, units, entries, trace_sha, *, create, native_windows_copy=False):
    """Rebuild on every check. Never merge a filled-in workbook into the originals."""
    require(not (create and native_windows_copy), "native Windows copy cannot be created")
    require(os.name == "posix", "sealing requires a Linux owner-only directory")
    require(output != secret and output not in secret.parents and secret not in output.parents,
            "key must be separate from blind material")
    if create:
        sealed, files, _ = _build(units, entries, trace_sha)
        with _directory(output.parent) as public_parent, _directory(secret.parent) as key_parent:
            require(not os.path.lexists(output) and not os.path.lexists(secret), "packet target already exists")
            os.mkdir(secret.name, 0o700, dir_fd=key_parent)
            with _directory(secret, private=True) as key_dir:
                _write(key_dir, MAP, sealed)
            os.mkdir(output.name, 0o700, dir_fd=public_parent)
            with _directory(output, private=True) as directory:
                for name, raw in files.items():
                    _write(directory, name, raw)
    output_private = create or not native_windows_copy
    with _directory(secret, private=True) as key_dir, _directory(output, private=output_private) as directory:
        require(os.listdir(key_dir) == [MAP], "unexpected key directory entries")
        data = _read(key_dir, MAP, private=True)
        labels = json.loads(data).get("labels")
        require(isinstance(labels, dict), "missing label mapping")
        expected, rendered, receipt = _build(units, entries, trace_sha, labels)
        require(data == expected and (not create or data == sealed), "key or inputs changed")
        require(set(os.listdir(directory)) == set(rendered), "unexpected blind directory entries")
        for name, raw in rendered.items():
            require(_read(directory, name, private=output_private) == raw, "changed blind material: " + name)
    return receipt

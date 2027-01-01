"""Check the downloaded release set before it can be published."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import tempfile
import unittest


SNAPSHOTS = {
    "x86_64-unknown-linux-gnu": "x86_64-linux-gnu",
    "aarch64-unknown-linux-gnu": "aarch64-linux-gnu",
    "x86_64-unknown-linux-musl": "x86_64-linux-musl",
    "aarch64-unknown-linux-musl": "aarch64-linux-musl",
    "x86_64-apple-darwin": "x86_64-darwin",
    "aarch64-apple-darwin": "arm64-darwin",
    "x86_64-pc-windows-gnu": "x64-mingw-ucrt",
}
RECORDS = [
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-apple-darwin",
    "aarch64-apple-darwin",
    "x86_64-pc-windows-msvc",
]


class ReleaseTest(unittest.TestCase):
    directory = Path("artifacts")

    def test_release_set(self):
        expected = set()
        for target, platform in SNAPSHOTS.items():
            with self.subTest(snapshot=target):
                expected.update(self.check_archive(target, platform))
        for target in RECORDS:
            with self.subTest(record=target):
                expected.update(self.check_archive(target, None))
        self.assertEqual(set(self.directory.iterdir()), expected)

    def check_archive(self, target, platform):
        version = os.environ["RELEASE_TAG"][1:]
        prefix = "emf-rs-snapshot" if platform else "emf-rs"
        name = f"{prefix}-{version}-{target}"
        windows = "windows" in target
        archive = self.directory / (name + (".zip" if windows else ".tar.gz"))
        provenance = self.directory / f"{name}.provenance.json"
        facts = json.loads(provenance.read_text())
        self.assertEqual(facts["archive"], archive.name)
        self.assertEqual(facts["target"], target)
        self.assertEqual(facts["revision"], os.environ["GITHUB_SHA"])
        self.assertRegex(facts["cargo_lock_sha256"], r"^[a-f0-9]{64}$")
        self.assertRegex(facts["rustc"], r"^rustc \d+\.")
        self.assertRegex(facts["cargo"], r"^cargo \d+\.")
        self.assertRegex(facts["crate_version"], r"^\d+\.\d+\.\d+")

        if platform:
            self.assertEqual(facts["platform"], platform)
            self.assertEqual(facts["abi_version"], 1)
            self.assertEqual(facts["crate"], "eikogram-emf-snapshot-ffi")
            files = {"README.md", "emf.h"}
        else:
            self.assertEqual(facts["crate"], "eikogram-emf-ffi")
            static = "eikogram_emf_ffi.lib" if windows else "libeikogram_emf_ffi.a"
            files = {"LICENSE.txt", "README.adoc", static}

        stem = facts["crate"].replace("-", "_")
        extension = "dylib" if "darwin" in target else "so"
        library = f"{stem}.dll" if windows else f"lib{stem}.{extension}"
        self.assertEqual(facts["library"], library)
        files.add(library)
        with tempfile.TemporaryDirectory() as root:
            shutil.unpack_archive(archive, root)
            stage = Path(root, name)
            self.assertEqual(list(Path(root).iterdir()), [stage])
            if windows and not platform and (stage / "eikogram_emf_ffi.dll.lib").exists():
                files.add("eikogram_emf_ffi.dll.lib")
            self.assertEqual({p.name for p in stage.iterdir()}, files)
            digest = hashlib.sha256((stage / library).read_bytes()).hexdigest()
            self.assertEqual(facts["library_sha256"], digest)
        return archive, provenance


if __name__ == "__main__":
    unittest.main()

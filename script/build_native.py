"""Build one release archive on its target platform, from the workspace root."""

import ctypes
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def check_snapshot(library):
    handle = ctypes.CDLL(str(library.resolve()))
    version = handle.emf_abi_version
    version.argtypes = []
    version.restype = ctypes.c_uint32
    actual = version()
    if actual != 1:
        raise RuntimeError(f"{library}: expected snapshot ABI 1, got {actual}")
    print(f"{library}: emf_abi_version() = {actual}")
    return actual


def build(abi, target, version, revision, platform):
    snapshot = abi == "snapshot"
    crate = "eikogram-emf-snapshot-ffi" if snapshot else "eikogram-emf-ffi"
    prefix = "emf-rs-snapshot" if snapshot else "emf-rs"
    name = f"{prefix}-{version}-{target}"
    windows = "windows" in target
    stem = crate.replace("-", "_")
    suffix = "dylib" if "darwin" in target else "so"
    library = f"{stem}.dll" if windows else f"lib{stem}.{suffix}"

    subprocess.run(["cargo", "build", "--release", "-p", crate, "--target", target], check=True)
    output = Path("target", target, "release")
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--no-deps"]
    ))
    package = next(p for p in metadata["packages"] if p["name"] == crate)
    facts = {
        "target": target,
        "library": library,
        "library_sha256": sha256(output / library),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "cargo": subprocess.check_output(["cargo", "--version"], text=True).strip(),
        "cargo_lock_sha256": sha256(Path("Cargo.lock")),
        "crate": crate,
        "crate_version": package["version"],
        "revision": revision,
    }

    dest = Path("pkg")
    dest.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="target") as root:
        stage = Path(root, name)
        stage.mkdir()
        shutil.copy2(output / library, stage)
        if snapshot:
            facts.update(platform=platform, abi_version=check_snapshot(output / library))
            shutil.copy2(Path("crates", crate, "include", "emf.h"), stage)
            shutil.copy2(Path("crates", crate, "README.md"), stage)
        else:
            shutil.copy2("LICENSE.txt", stage)
            shutil.copy2("README.adoc", stage)
            static = f"{stem}.lib" if windows else f"lib{stem}.a"
            shutil.copy2(output / static, stage)
            # MSVC also emits an import library alongside the static library.
            if windows and (output / f"{library}.lib").exists():
                shutil.copy2(output / f"{library}.lib", stage)

        archive = shutil.make_archive(str(dest / name), "zip" if windows else "gztar", root, name)
    facts["archive"] = Path(archive).name
    (dest / f"{name}.provenance.json").write_text(json.dumps(facts, indent=2) + "\n")


if __name__ == "__main__":
    build(os.environ["ABI"], os.environ["TARGET"], os.environ["RELEASE_TAG"][1:],
          os.environ["GITHUB_SHA"], os.environ.get("GEM_PLATFORM"))

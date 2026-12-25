"""Compile the Windows installer from the clean release archive only."""

import os
import subprocess
import tempfile
import tomllib
import zipfile
from pathlib import Path

from package_studio import APP, NAME, RELEASE
from studio_updates import VERSION


def build_setup():
    output = RELEASE
    version = tomllib.loads((APP / "native/Cargo.toml").read_text(encoding="utf8"))["package"]["version"]
    if version != VERSION:
        raise ValueError("Rust and updater versions differ")
    compiler = next(
        Path(os.environ[key]) / "Inno Setup 6/ISCC.exe" if key != "LOCALAPPDATA" else
        Path(os.environ[key]) / "Programs/Inno Setup 6/ISCC.exe"
        for key in ("LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles")
        if (Path(os.environ[key]) / ("Programs/" if key == "LOCALAPPDATA" else "") / "Inno Setup 6/ISCC.exe").is_file()
    )
    with tempfile.TemporaryDirectory(dir=RELEASE) as temp:
        with zipfile.ZipFile(RELEASE / (NAME + ".zip")) as archive:
            for entry in archive.namelist():
                parts = Path(entry).parts
                if parts[0] != NAME or ".." in parts or any(
                    item.lower() in {"history.json", ".haru-pet", "auth.json", "credentials.json", "tokens.json"}
                    or item.lower().startswith(".env") for item in parts
                ):
                    raise ValueError("Unsafe release entry")
            archive.extractall(temp)
        folder = Path(temp) / NAME
        subprocess.run([compiler, "/Q", f"/DVersion={version}", f"/DPayload={folder}", f"/DRelease={output}",
                        APP / "studio.iss"], check=True)


if __name__ == "__main__":
    build_setup()

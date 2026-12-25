"""Build and verify the Windows Antigravity edition from an explicit list of runtime files."""

import shutil
import subprocess
import sys
import tempfile
import zipfile
from pathlib import Path

APP = Path(__file__).resolve().parent
NAME = "Haru-Studio-Antigravity-x64"
RELEASE = APP / "dist"
PYTHON = Path(sys.base_prefix)


def copy(source, dest):
    if not source.is_file() or source.is_symlink():
        raise ValueError(source.name)
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, dest)


def library(src, dest, suffixes):
    for file in src.rglob("*"):
        rel = file.relative_to(src)
        if set(rel.parts) & {"test", "tests", "__pycache__", "demos"} or file.is_symlink():
            continue
        if file.is_file() and (file.suffix in suffixes or file.name.startswith(("LICENSE", "license."))):
            copy(file, dest / rel)


def python_runtime(dest):
    if sys.version_info[:2] != (3, 11) or sys.platform != "win32":
        raise RuntimeError("Build with Windows Python 3.11")
    for item in ("python.exe", "python3.dll", "python311.dll", "vcruntime140.dll", "vcruntime140_1.dll", "LICENSE.txt"):
        copy(PYTHON / item, dest / item)
    library(PYTHON / "DLLs", dest / "DLLs", {".dll", ".pyd"})
    for name in ("tcl8", "tcl8.6", "tk8.6"):
        library(PYTHON / "tcl" / name, dest / "tcl" / name, {".tcl", ".enc", ".msg", ".txt", ".gif", ".png", ".tm"})
    lib = PYTHON / "Lib"
    for name in sys.stdlib_module_names | {"__future__", "_sysconfigdata"}:
        module = lib / name
        if module.is_dir():
            library(module, dest / "Lib" / name, {".py", ".txt", ".pem", ".cfg", ".xml", ".pickle"})
        elif module.with_suffix(".py").is_file():
            copy(module.with_suffix(".py"), dest / "Lib" / (name + ".py"))
    site = lib / "site-packages"
    library(site / "PIL", dest / "Lib/PIL", {".py", ".pyd", ".dll"})
    library(next(site.glob("pillow-*.dist-info")) / "licenses", dest / "Pillow", {".txt", ".md"})


def assemble(folder):
    folder.mkdir()
    for name in ("app.py", "providers.py", "studio_updates.py", "dual_agent_cli.py", "sync_chatgpt_context.py", "Haru.ico", "THIRD-PARTY.txt", "HUONG-DAN.txt"):
        copy(APP / name, folder / name)
    copy(APP / "native/target/release/HaruDualAgentStudio.exe", folder / "HaruDualAgentStudio.exe")
    workspace = folder / "Workspace"
    workspace.mkdir()
    for rule in ("AGENTS.md", "GEMINI.md"):
        (workspace / rule).write_text("Work only in this project. Never access private files or credentials.\n",
                                      encoding="utf8")
    copy(APP / "runtime/ffmpeg.exe", folder / "runtime/ffmpeg.exe")
    llama = Path("runtime/llama-b13494")
    if not (APP / llama / "llama-cli.exe").is_file():
        raise FileNotFoundError("Extract llama.cpp b13494 under runtime/llama-b13494 first")
    for pattern in ("ggml*.dll", "llama-cli.exe", "llama-cli-impl.dll", "llama-server-impl.dll", "llama-common.dll", "llama.dll",
                    "mtmd.dll", "libomp.dll", "LICENSE*"):
        for file in (APP / llama).glob(pattern):
            copy(file, folder / llama / file.name)
    python_runtime(folder / "runtime/python")


def build():
    RELEASE.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "build", "--locked", "--release", "--features", "antigravity"],
                   cwd=APP / "native", check=True)
    with tempfile.TemporaryDirectory(dir=RELEASE) as temp:
        root = Path(temp) / NAME
        assemble(root)
        archive = Path(temp) / (NAME + ".zip")
        with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED, compresslevel=3) as out:
            for file in sorted(root.rglob("*")):
                if file.is_file():
                    if file.name.lower() in {"history.json", "auth.json", ".env", "credentials.json", "tokens.json"}:
                        raise ValueError("Private data")
                    out.write(file, file.relative_to(root.parent))
        with zipfile.ZipFile(archive) as bundle:
            if bundle.testzip():
                raise RuntimeError("Invalid ZIP")
            print(len(bundle.namelist()), "files")
        archive.replace(RELEASE / archive.name)


if __name__ == "__main__":
    build()

# Haru Dual-Agent Studio

A Windows desktop app for Antigravity, OpenAI Codex and local GGUF models. The Rust interface talks to a Python worker over standard input and output. No browser server is required.

[Download the Windows x64 installer](https://github.com/le9k/Haru-Dual-Agents-Studio/releases/latest) · [Hướng dẫn tiếng Việt](HUONG-DAN.txt)

## Getting started

Install the official CLI for each cloud provider you use and sign in with its own login command. Local chat uses llama.cpp and a GGUF file you select. You can use one provider, pair Antigravity with Codex for review, or use two separate Codex profiles. The optional second Codex profile lives under `%LOCALAPPDATA%\HaruStudio\Codex\account-2`.

Open Settings to add a project. Start with read-only planning or review changes before allowing writes. Cloud requests can send chat, attachments and project contents to your chosen provider. Keep private files outside the selected project. Local history is stored next to the app.

## Build from source

Use Windows x64, Rust stable with the MSVC toolchain, Visual Studio C++ Build Tools with a Windows SDK and Python 3.11 with Tk on PATH. From the repository root run

~~~powershell
python -m unittest discover
cargo test --locked --manifest-path native/Cargo.toml
cargo build --release --locked --manifest-path native/Cargo.toml
Copy-Item native/target/release/HaruDualAgentStudio.exe .
.\HaruDualAgentStudio.exe
~~~

Install Pillow to enable image paste. For video wallpapers, put FFmpeg at runtime/ffmpeg.exe. For local inference, extract the Windows x64 llama.cpp b13494 binaries and DLLs into runtime/llama-b13494. See [runtime sources](THIRD-PARTY.txt).

## Package and update

With Python 3.11, Pillow, both runtimes and Inno Setup 6 installed, run these commands to create a ZIP and an unsigned local installer in dist.

~~~powershell
python package_studio.py
python build_setup.py
~~~

The **Cập nhật** button checks stable GitHub Releases on launch, every 24 hours and on demand. From v1.1.2, Studio automatically downloads and verifies newer signed installers under %LOCALAPPDATA%/HaruStudio/Updates. Select **Mở bộ cài** to verify again and launch the installer. Versions through v1.1.1 require a manual download via **Tải và mở bộ cài**. Each update needs a newer vX.Y.Z tag, a matching Haru-Studio-Antigravity-X.Y.Z-Setup-x64.exe and its .sig file. The updater verifies the signed filename and SHA-256 digest using the pinned publisher certificate before opening the installer. The certificate is self-signed. Windows may warn that the publisher is untrusted.

The initial v1.1.0 tag predates this source import. Use the source snapshot attached to the release or check out main. The public tree includes standalone build adjustments and omits private tooling and signing keys.

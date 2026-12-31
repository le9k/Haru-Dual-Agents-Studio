"""Check public GitHub Releases and authenticate the signed installer before opening it."""

import json
import os
import re
import shutil
import subprocess
import tempfile
import urllib.request
from pathlib import Path

REPO = "le9k/Haru-Dual-Agents-Studio"
VERSION = "1.1.2"
CERT_SHA256 = "67019920C7003CE31A3E63C70270C23ECC0071F33F7EF9F2FE45B0E479641762"
FLAGS = getattr(subprocess, "CREATE_NO_WINDOW", 0)
VERIFY = r"""
$ErrorActionPreference = 'Stop'
$file = $env:HARU_SETUP
$signer = (Get-AuthenticodeSignature -LiteralPath $file).SignerCertificate
if (!$signer -or [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($signer.RawData)).Replace('-','') -ne $env:HARU_PIN) {exit 2}
if ($signer.NotAfter -lt (Get-Date) -or $signer.NotBefore -gt (Get-Date)) {exit 3}
$key = [System.Security.Cryptography.X509Certificates.RSACertificateExtensions]::GetRSAPublicKey($signer)
$hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
$data = [Text.Encoding]::UTF8.GetBytes([IO.Path]::GetFileName($file) + ' ' + $hash)
$sig = [IO.File]::ReadAllBytes($file + '.sig')
if (!$key.VerifyData($data,$sig,[Security.Cryptography.HashAlgorithmName]::SHA256,[Security.Cryptography.RSASignaturePadding]::Pkcs1)) {exit 4}
"""


class UpdateError(Exception):
    """Public error messages safe for the Studio window."""


def version(value):
    if not isinstance(value, str) or not re.fullmatch(r"(?:0|[1-9][0-9]{0,6})(?:\.(?:0|[1-9][0-9]{0,6})){2}", value):
        raise UpdateError("Phiên bản không hợp lệ.")
    return tuple(map(int, value.split(".")))


def filename(value):
    version(value)
    return f"Haru-Studio-Antigravity-{value}-Setup-x64.exe"


def newest(releases):
    if not isinstance(releases, list):
        raise UpdateError("Không đọc được danh sách bản phát hành.")
    candidates = []
    for item in releases:
        if item.get("draft") or item.get("prerelease"):
            continue
        tag = item.get("tag_name", "")
        if not tag.startswith("v"):
            continue
        try:
            parsed = version(tag[1:])
        except UpdateError:
            continue
        if parsed > version(VERSION):
            candidates.append((parsed, item))
    if not candidates:
        return ""
    _, release = max(candidates, key=lambda pair: pair[0])
    value = release["tag_name"][1:]
    name = filename(value)
    assets = {a["name"]: a["size"] for a in release["assets"] if a.get("state") == "uploaded"}
    if not 0 < assets.get(name, 0) <= 512_000_000 or assets.get(name + ".sig") != 384:
        raise UpdateError(f"v{value} thiếu bộ cài hoặc chữ ký phù hợp. Giữ nguyên phiên bản hiện tại.")
    return value


def github(url, target=None, limit=4_000_000):
    request = urllib.request.Request(url, headers={"User-Agent": "Haru-Studio/" + VERSION})
    with urllib.request.urlopen(request, timeout=45) as response:
        if not response.geturl().startswith("https://"):
            raise UpdateError("Liên kết tải không an toàn.")
        if target is None:
            data = response.read(limit + 1)
            if len(data) > limit:
                raise UpdateError("Danh sách phát hành quá lớn.")
            return data
        with target.open("xb") as stream:
            while chunk := response.read(262144):
                limit -= len(chunk)
                if limit < 0:
                    raise UpdateError("Tệp cập nhật quá lớn.")
                stream.write(chunk)


def check():
    return newest(json.loads(github(f"https://api.github.com/repos/{REPO}/releases?per_page=100")))


def verify(path):
    powershell = Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    result = subprocess.run(
        [str(powershell), "-NoProfile", "-NonInteractive", "-Command", VERIFY],
        env=dict({k:v for k,v in os.environ.items() if k.upper() != "PSMODULEPATH"}, HARU_SETUP=str(path), HARU_PIN=CERT_SHA256),
        stdin=subprocess.DEVNULL, capture_output=True, timeout=45, creationflags=FLAGS,
    )
    if result.returncode:
        raise UpdateError("Không xác minh được chữ ký của le9k. Đã chặn bộ cài.")


def prefetch():
    """Download a verified stable update without launching the installer."""
    latest = check()
    if latest:
        download(latest)
    return latest


def download(value):
    if version(value) <= version(VERSION) or check() != value:
        raise UpdateError("Bản phát hành đã thay đổi. Hãy kiểm tra lại.")
    name = filename(value)
    root = Path(os.environ["LOCALAPPDATA"]) / "HaruStudio/Updates"
    root.mkdir(parents=True, exist_ok=True)
    for cached in root.glob("tmp*/" + name):
        if cached.is_symlink() or cached.parent.is_symlink() or not cached.is_file():
            continue
        if not cached.with_suffix(".exe.sig").is_file():
            continue
        try:
            verify(cached)
        except UpdateError:
            continue
        return cached
    folder = Path(tempfile.mkdtemp(dir=root))
    try:
        url = f"https://github.com/{REPO}/releases/download/v{value}/{name}"
        github(url + ".sig", folder / (name + ".sig"), 384)
        github(url, folder / name, 512_000_000)
        path = folder / name
        verify(path)
        return path
    except Exception:
        shutil.rmtree(folder)
        raise

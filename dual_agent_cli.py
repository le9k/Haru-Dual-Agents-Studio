import datetime
import os
import shutil
import sys
from pathlib import Path

WORKSPACE_ROOT = Path(__file__).resolve().parent / "Workspace"
AGENTS_DIR = WORKSPACE_ROOT / ".agents"
HANDOFF_PATH = AGENTS_DIR / "dual_agent_handoff.md"
MAX_ROUNDS = 2

sys.path.insert(0, str(Path(__file__).resolve().parent))
import sync_chatgpt_context as sync_mod


def resolve_cli_binary(name: str) -> str | None:
    """Locate official `codex` or `agy` CLI executable on Windows/Linux."""
    direct = shutil.which(name)
    if direct:
        return direct
    appdata = os.environ.get("APPDATA", "")
    local_app = os.environ.get("LOCALAPPDATA", "")
    user_home = str(Path.home())

    if name == "codex":
        candidates = [
            os.path.join(appdata, "npm", "codex.cmd"),
            os.path.join(appdata, "npm", "codex"),

        ]
    elif name == "agy":
        candidates = [
            os.path.join(local_app, "Programs", "antigravity", "bin", "agy.cmd"),
            os.path.join(local_app, "Programs", "antigravity", "bin", "agy.exe"),
            os.path.join(local_app, "Programs", "Antigravity", "bin", "agy.cmd"),
            os.path.join(user_home, ".local", "bin", "agy.exe"),
            os.path.join(user_home, ".gemini", "antigravity-cli", "agy.exe"),
        ]
    else:
        candidates = []

    for cand in candidates:
        if cand and os.path.isfile(cand):
            return cand
    return None


def build_codex_exec_cmd(binary: str, prompt: str, workspace: Path = WORKSPACE_ROOT, read_only: bool = True) -> list[str]:
    """Build official non-interactive `codex exec` command scoped to the local workspace."""
    cmd = [binary, "exec", "-C", str(workspace)]
    if read_only:
        cmd.extend(["-s", "read-only"])
    cmd.append(prompt)
    return cmd


def build_agy_print_cmd(binary: str, prompt: str, mode: str = "") -> list[str]:
    """Build official non-interactive `agy -p` command."""
    cmd = [binary, "-p", prompt, "--output-format", "text"]
    if mode:
        cmd.extend(["--mode", mode])
    return cmd


def write_handoff_report(
    task: str,
    sections: list[tuple[str, str]],
    workspace: Path = WORKSPACE_ROOT,
    output_path: Path = HANDOFF_PATH,
) -> Path:
    """Save sanitized multi-agent collaboration notes to `.agents/dual_agent_handoff.md`."""
    env_values = []
    now_str = datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S")
    lines = [
        "# Dual-Agent Collaboration Handoff (`agy` ↔ `codex`)",
        "",
        f"- **Updated:** `{now_str}`",
        f"- **Task:** {task}",
        "- **Security:** `.env` excluded; secrets redacted; official CLIs only.",
    ]
    for title, body in sections:
        lines.extend(["", f"## {title}", "", body.strip() or "(No output)"])
    output_path.parent.mkdir(parents=True, exist_ok=True)
    output_path.write_text(sync_mod.redact_secrets("\n".join(lines) + "\n", env_values), encoding="utf-8")
    return output_path

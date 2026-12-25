"""Model and quota discovery via the two authenticated CLI processes."""

import datetime
import json
import math
import mmap
import os
import queue
import re
import subprocess
import sys
import threading
import time
import uuid
from pathlib import Path


def codex_plan(data):
    names = {
        "free": "Free",
        "go": "Go",
        "plus": "Plus",
        "pro": "Pro",
        "prolite": "Pro Lite",
        "team": "Business",
        "business": "Business",
        "enterprise": "Enterprise",
        "edu": "Edu",
        "education": "Edu",
        "k12": "K-12",
        "healthcare": "Healthcare",
    }
    primary = data.get("rateLimits") or {}
    buckets = data.get("rateLimitsByLimitId") or {}
    for item in (buckets.get("codex") or {}, primary, data):
        tier = item.get("planType")
        if isinstance(tier, str):
            value = names.get(re.sub(r"[\s_-]", "", tier.casefold()))
            if value:
                return value
    return ""


def agy_plan(value):
    if not isinstance(value, str):
        return ""
    tier = " ".join(value.split())
    if re.fullmatch(
        r"(?:Google AI (?:Free|Plus|Pro|Ultra)(?: \(\d{1,3}x\))?|Google Workspace(?: (?:Business|Enterprise))?"
        r"|Gemini (?:Enterprise|Standard|Business|Teams?)|Free|Standard|Premium|Pro|Ultra|Enterprise)",
        tier,
        re.IGNORECASE,
    ):
        return tier
    return {"g1-pro-tier": "Google AI Pro", "g1-ultra-tier": "Google AI Ultra", "free-tier": "Free"}.get(tier, "")


def agy_usage_plan(payload):
    data = payload.get("command", {}).get("data", {})
    for scope in (data, payload):
        for key in ("plan_tier", "planTier", "plan_name", "planName", "subscription_tier"):
            label = agy_plan(scope.get(key))
            if label:
                return label
    return ""


def share_status_plan(channel, source):
    """Pass only the recognized tier to the parent Studio instance."""
    if not re.fullmatch(r"HaruPlan[0-9a-f]{32}", channel):
        return
    tier = agy_plan(json.load(source).get("plan_tier"))
    if tier:
        encoded = tier.encode("ascii")
        with mmap.mmap(-1, 128, tagname=channel) as slot:
            slot[1 : len(encoded) + 1] = encoded
            slot[0] = len(encoded)


class PlanProbe:
    """Read the official CLI status line in a private Windows console for this launch only."""

    def __init__(self):
        self.stopped = threading.Event()
        self.guard = threading.Lock()

    def close(self):
        """Cancel the probe and wait until its hidden CLI process is closed."""
        self.stopped.set()
        with self.guard:
            return

    def read(self, exe, options, kill, timeout=12):
        if os.name != "nt" or self.stopped.is_set():
            return ""
        channel = "HaruPlan" + uuid.uuid4().hex
        script = Path(__file__).resolve()
        if Path(options["cwd"]).resolve() != script.parent:
            raise ValueError("The status line must run in the Studio directory.")
        args = [sys.executable, "-I", "-S", script.name, "--status-plan", channel]
        if any(re.search(r'[%!&|<>^"\r\n]', arg) for arg in args):
            return ""
        command = subprocess.list2cmdline(args)
        settings = json.dumps({"statusLine": {"type": "command", "command": command}}, separators=(",", ":"))
        with self.guard, mmap.mmap(-1, 128, tagname=channel) as slot:
            if self.stopped.is_set():
                return ""
            with subprocess.Popen([exe, "--no-server", "--settings", settings], **options) as proc:
                deadline = time.monotonic() + timeout
                try:
                    while not self.stopped.is_set() and proc.poll() is None:
                        length = slot[0]
                        if 0 < length < len(slot):
                            return agy_plan(slot[1 : length + 1].decode("ascii", "replace"))
                        remaining = deadline - time.monotonic()
                        if remaining <= 0:
                            break
                        self.stopped.wait(min(0.1, remaining))
                finally:
                    kill(proc)
        return ""


def window_label(value):
    if isinstance(value, int) and value > 0:
        if value % 10080 == 0:
            return f"{value // 10080} tuần"
        if value % 1440 == 0:
            return f"{value // 1440} ngày"
        if value % 60 == 0:
            return f"{value // 60} giờ"
        return f"{value} phút"
    return {"weekly": "1 tuần", "daily": "1 ngày", "5h": "5 giờ"}.get(value, str(value or "Hạn mức"))


def quota(group, window, remaining, reset):
    if not isinstance(remaining, (int, float)) or not math.isfinite(remaining):
        return None
    try:
        if isinstance(reset, str):
            when = datetime.datetime.fromisoformat(reset)
        elif type(reset) in (int, float) and reset > 0:
            when = datetime.datetime.fromtimestamp(reset, datetime.timezone.utc)
        else:
            raise ValueError("Missing reset")
        epoch = int(when.timestamp())
        if epoch <= 0:
            raise ValueError("Invalid reset")
        label = when.astimezone().strftime("%H:%M · %d/%m")
    except (TypeError, ValueError, OSError, OverflowError):
        label, epoch = "", None
    return dict(
        group=group,
        window=window_label(window),
        percent=round(min(100, max(0, remaining)), 1),
        reset=label,
        reset_at=epoch,
    )


def agy_quotas(payload):
    items = []
    for group in payload["command"]["data"]["groups"]:
        title = group["name"]
        group_name = {"Gemini Models": "Gemini", "Claude and GPT models": "Claude + GPT · chung"}.get(title, title)
        for row in group["buckets"]:
            fraction = row.get("remaining_fraction")
            if isinstance(fraction, (int, float)):
                items.append(
                    quota(group_name, row.get("window") or row.get("name"), 100 * fraction, row.get("reset_time"))
                )
    return [item for item in items if item]


def codex_quotas(data):
    limits = dict(data.get("rateLimitsByLimitId") or {})
    main = data.get("rateLimits")
    if main:
        limits.setdefault(main.get("limitId") or "codex", main)
    items = []
    for key, row in limits.items():
        title = "ChatGPT · Codex" if key == "codex" else (row.get("limitName") or key)
        for field in ("primary", "secondary"):
            entry = row.get(field) or {}
            used = entry.get("usedPercent")
            if isinstance(used, (int, float)):
                items.append(quota(title, entry.get("windowDurationMins") or field, 100 - used, entry.get("resetsAt")))
    return [item for item in items if item]


def model_id(text):
    return isinstance(text, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}", text) is not None


def agy_models(text):
    result = {}
    for line in text.splitlines():
        key, sep, label = line.strip().partition("\t")
        if sep and model_id(key) and key.lower() not in {"id", "model", "name"}:
            result[key] = label.strip() or key
    return result


def effort_id(value):
    return isinstance(value, str) and re.fullmatch(r"[a-z][a-z0-9_-]{0,31}", value) is not None


def codex_models(rows):
    models, reasoning = {}, {}
    default_model = ""
    for model in rows:
        key = model.get("model") or model.get("id")
        if not model_id(key) or model.get("hidden"):
            continue
        models[key] = model.get("displayName") or key
        levels = []
        for item in model.get("supportedReasoningEfforts") or []:
            level = item.get("reasoningEffort") if isinstance(item, dict) else item
            if effort_id(level) and level not in levels:
                levels.append(level)
        default = model.get("defaultReasoningEffort")
        reasoning[key] = {"levels": levels, "default": default if default in levels else ""}
        tiers = model.get("additionalSpeedTiers") or []
        services = model.get("serviceTiers") or []
        if (isinstance(tiers, list) and "fast" in tiers) or (
            isinstance(services, list)
            and any(isinstance(t, dict) and t.get("id") in ("priority", "fast") for t in services)
        ):
            reasoning[key]["fast"] = True
        if model.get("isDefault"):
            default_model = key
    return models, reasoning, default_model


def codex_catalog(exe, opts, kill):
    events = queue.Queue()
    models, reasoning, default_model = codex_models([])
    quotas = []
    plan = ""
    with subprocess.Popen(
        [exe, "app-server", "--stdio"], **opts, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL
    ) as proc:

        def read():
            for line in proc.stdout:
                try:
                    message = json.loads(line)
                except (json.JSONDecodeError, UnicodeDecodeError):
                    continue
                if message.get("id") in (1, 2, 3):
                    events.put(message)
            events.put(None)

        def send(method, request_id=None, params=None):
            msg = {"method": method}
            if request_id is not None:
                msg["id"] = request_id
            if params is not None:
                msg["params"] = params
            proc.stdin.write(json.dumps(msg).encode() + b"\n")
            proc.stdin.flush()

        threading.Thread(target=read, daemon=True).start()
        try:
            send("initialize", 1, {"clientInfo": {"name": "haru_studio", "title": "Haru Studio", "version": "1.1.0"}})
            hello = events.get(timeout=8)
            if not hello or "result" not in hello:
                return models, quotas, reasoning, default_model, plan
            send("initialized")
            send("model/list", 2, {"limit": 100})
            send("account/rateLimits/read", 3)
            for _ in range(2):
                message = events.get(timeout=12)
                if not message:
                    break
                data = message.get("result") or {}
                if message["id"] == 2:
                    models, reasoning, default_model = codex_models(data.get("data", []))
                if message["id"] == 3:
                    plan = codex_plan(data)
                    quotas = codex_quotas(data)
        except queue.Empty:
            return models, quotas, reasoning, default_model, plan
        finally:
            proc.stdin.close()
            try:
                proc.wait(timeout=2)
            except subprocess.TimeoutExpired:
                kill(proc)
    return models, quotas, reasoning, default_model, plan


if __name__ == "__main__" and len(sys.argv) == 3 and sys.argv[1] == "--status-plan":
    share_status_plan(sys.argv[2], sys.stdin.buffer)

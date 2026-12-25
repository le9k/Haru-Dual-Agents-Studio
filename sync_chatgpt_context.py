import re
SECRET_PATTERNS = [
    re.compile(r"\b(?:sk|pk|gsk|csk|rk|xoxb|xoxp|ghp|gho)_[A-Za-z0-9_\-]{12,}\b"),
    re.compile(r"\bsk-[A-Za-z0-9_\-]{16,}\b"),
    re.compile(r"\bAIza[0-9A-Za-z_\-]{20,}\b"),
    re.compile(r"\b[A-Za-z0-9_\-]{24,}\.[A-Za-z0-9_\-]{6}\.[A-Za-z0-9_\-]{20,}\b"),
    re.compile(r"(?i)(api[_-]?key|token|secret|password)\s*[:=]\s*['\"]?[A-Za-z0-9_\-\.]{12,}['\"]?"),
]


def redact_secrets(text: str, env_values: list[str] | None = None) -> str:
    """Redact common credential patterns and explicitly supplied values."""
    cleaned = text
    if env_values:
        for secret_val in env_values:
            if len(secret_val) >= 8:
                cleaned = cleaned.replace(secret_val, "[REDACTED_ENV_VALUE]")
    for pattern in SECRET_PATTERNS:
        cleaned = pattern.sub("[REDACTED_SECRET]", cleaned)
    return cleaned

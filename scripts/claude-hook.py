"""Adaptateur facultatif Claude Code. Installation manuelle, voir docs/usage.md."""
import json
import os
import re
import stat
import sys
import time


def deposit():
    now = time.time_ns()
    base = os.environ.get("XDG_CONFIG_HOME", "")
    if not os.path.isabs(base):
        base = os.path.join(os.environ["HOME"], ".config")
    if not os.path.isabs(base):
        return
    directory = os.path.join(base, "agent-replay", "hooks")
    flags = os.O_NOFOLLOW | os.O_NONBLOCK
    fd = os.open(os.path.join(directory, "claude.json"), os.O_RDONLY | flags)
    with os.fdopen(fd, "rb") as config:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_size > 1048576:
            return
        windows = json.loads(config.read(1048577))

    payload = sys.stdin.buffer.read(1048577)
    if len(payload) > 1048576:
        return
    event = json.loads(payload)
    hook = event["hook_event_name"]
    if hook not in ("PostToolUse", "PostToolUseFailure", "UserPromptSubmit"):
        return
    session = event["session_id"]
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", session):
        return
    active = [w["start"] for w in windows if w["project"] == event["cwd"]
              and w["hook"] == hook and w["end"] is None and not w["removed"]]
    if len(active) != 1 or type(active[0]) is not int or not 0 < active[0] <= now:
        return
    record = {"at": now, "hook": hook}
    if hook != "UserPromptSubmit":
        tool = event["tool_use_id"]
        if not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", tool):
            return
        record["tool"] = tool
    elif event.get("agent_id"):
        return

    line = (json.dumps(record, separators=(",", ":")) + "\n").encode("ascii")
    path = os.path.join(directory, f"{active[0]}-{session}.jsonl")
    fd = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_APPEND | flags, 0o600)
    try:
        info = os.fstat(fd)
        if stat.S_ISREG(info.st_mode) and info.st_size + len(line) <= 4194304:
            os.write(fd, line)
    finally:
        os.close(fd)


if __name__ == "__main__":
    try:
        deposit()
    except Exception:
        # Aucune sortie, même en cas d'entrée malformée ou de dépôt indisponible.
        pass

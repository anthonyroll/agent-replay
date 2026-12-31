"""Dépôt facultatif local. Le nom historique conserve les installations Claude."""
import json
import os
import re
import stat
import sys
import time


COPILOT = {
    "postToolUse": "PostToolUse",
    "postToolUseFailure": "PostToolUseFailure",
    "userPromptSubmitted": "UserPromptSubmit",
}


def metadata(args, event, now):
    # La commande installée détermine le profil, jamais une valeur du journal.
    if not args:
        harness = "claude"
        hook = event["hook_event_name"]
        if hook not in COPILOT.values() or "turn_id" in event or "timestamp" in event:
            return
    elif args == ["codex"]:
        harness = "codex"
        hook = event["hook_event_name"]
        if hook not in ("PreToolUse", "PostToolUse", "UserPromptSubmit"):
            return
        if (not event.get("turn_id") or event.get("tool_target_is_remote")
                or event.get("review_only")):
            return
        if (event.get("workspace_cwd") or event["cwd"]) != event["cwd"]:
            return
    elif len(args) == 2 and args[0] == "copilot":
        # Format natif camelCase. L'événement est fourni par la configuration.
        hook = COPILOT[args[1]]
        stamp = event["timestamp"]
        if type(stamp) is not int or abs(now - stamp * 1_000_000) > 30_000_000_000:
            return
        if hook == "UserPromptSubmit":
            if not isinstance(event.get("prompt"), str) or event.get("agentId"):
                return
        elif not event.get("toolName"):
            return
        elif hook == "PostToolUse" and event["toolResult"]["resultType"] != "success":
            return
        elif hook == "PostToolUseFailure" and not isinstance(event.get("error"), str):
            return
        return "copilot", event["sessionId"], hook, stamp * 1_000_000, event.get("toolCallId")
    else:
        return
    if hook == "UserPromptSubmit":
        if event.get("agent_id"):
            return
        tool = None
    else:
        tool = event["tool_use_id"]
        if not tool:
            return
    return harness, event["session_id"], hook, now, tool


def deposit():
    payload = sys.stdin.buffer.read(1048577)
    if len(payload) > 1048576:
        return
    event = json.loads(payload)
    fields = metadata(sys.argv[1:], event, time.time_ns())
    if not fields:
        return
    harness, session, hook, stamp, tool = fields
    if not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", session):
        return
    record = {"at": stamp, "hook": hook}
    if tool is not None:
        if hook == "UserPromptSubmit" or not re.fullmatch(r"[a-zA-Z0-9_-]{1,128}", tool):
            return
        record["tool"] = tool

    base = os.environ.get("XDG_CONFIG_HOME", "")
    if not os.path.isabs(base):
        base = os.path.join(os.environ["HOME"], ".config")
    if not os.path.isabs(base):
        return
    directory = os.path.join(base, "agent-replay", "hooks")
    if harness != "claude":
        directory = os.path.join(directory, harness)
    flags = os.O_NOFOLLOW | os.O_NONBLOCK
    fd = os.open(os.path.join(directory, harness + ".json"), os.O_RDONLY | flags)
    with os.fdopen(fd, "rb") as config:
        info = os.fstat(fd)
        if not stat.S_ISREG(info.st_mode) or info.st_size > 1048576:
            return
        windows = json.loads(config.read(1048577))
    active = [w["start"] for w in windows if w["project"] == event["cwd"]
              and w["hook"] == hook and w["end"] is None and not w["removed"]]
    if len(active) != 1 or type(active[0]) is not int or not 0 < active[0] <= stamp:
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

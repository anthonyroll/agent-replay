"""Mesure locale du processus de dépôt, sur deux projets entièrement fictifs."""
import json
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time

ADAPTER = Path(__file__).with_name("claude-hook.py").resolve()
START = time.time_ns()
HOOK = "PostToolUseFailure"
EVENT = dict(cwd="/demo/a", session_id="s1", hook_event_name=HOOK,
             tool_use_id="toolu_demo", prompt="SECRET", tool_input={"command": "SECRET"},
             error="SECRET", tool_response="SECRET")


def run(folder, event):
    return subprocess.run(
        [sys.executable, "-IS", ADAPTER],
        env={"XDG_CONFIG_HOME": str(folder)},
        input=json.dumps(event).encode(), timeout=2, capture_output=True, check=True,
    )


def measure(folder, mode, reader):
    directory = folder / "agent-replay" / "hooks"
    directory.mkdir(parents=True)
    enabled = mode == "actif"
    config = directory / "claude.json"
    target = directory / f"{START}-s1.jsonl"
    config.write_text(json.dumps([dict(project="/demo/a", start=START,
                                       end=None if enabled else START, hook=HOOK, removed=False)]))
    samples = []
    for i in range(30):
        event = dict(EVENT, tool_use_id=f"toolu_{i:03d}")
        begin = time.perf_counter_ns()
        if mode != "absent":
            run(folder, event)
        samples.append((time.perf_counter_ns() - begin) / 1e6)
        # Le second projet possède le même script mais aucune autorisation.
        # Le harness incompatible ne lance aucune commande.
        if mode != "absent":
            run(folder, dict(event, cwd="/demo/b", session_id="s2"))
        if reader and target.exists():
            for line in target.read_bytes().splitlines():
                json.loads(line)
    data = target.read_bytes() if target.exists() else b""
    print(mode, "lecture" if reader else "fermé",
          f"{statistics.median(samples):.3f} ms", len(data.splitlines()), "dépôts", len(data), "octets",
          "autre projet", sum(p.stat().st_size for p in directory.glob("*-s2.jsonl")), "octets")
    if enabled:
        target.rename(directory / "archive")
        target.mkdir()
        begin = time.perf_counter_ns()
        run(folder, EVENT)
        print(f"dépôt indisponible {(time.perf_counter_ns() - begin)/1e6:.3f} ms")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as root:
        for reader in (False, True):
            for mode in ("absent", "suspendu", "actif"):
                measure(Path(root) / str(reader) / mode, mode, reader)

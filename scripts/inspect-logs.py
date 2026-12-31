#!/usr/bin/env python3
"""Diagnostic local des schémas JSONL. Voir docs/inspection-journaux.md."""
import argparse
from collections import Counter, defaultdict
from contextlib import contextmanager
import json
import os
from pathlib import Path
import re
import stat
import sys

MAX_LINE = 8 * 1024 * 1024
MAX_INDEX = 32 * 1024 * 1024
MAX_TOKEN = 2**64 - 1
INDEX_FORMAT = 9  # src/imports/index.rs

# Liste fermée : même un nom de clé ou un type d'événement peut être un secret.
EVENTS = {
    "unknown": [],
    "codex": """session_meta turn_context event_msg response_item compacted
        thread.started turn.started turn.completed turn.failed item.started
        item.completed item.updated error""".split(),
    "copilot": """session.start session.resume session.shutdown session.usage_info
        session.usage_checkpoint session.error session.model_change session.compaction_start
        session.compaction_complete session.skills_loaded session.tool_baseline
        assistant.turn_start assistant.turn_end assistant.message assistant.usage
        user.message tool.execution_start tool.execution_complete skill.invoked
        subagent.started subagent.completed subagent.failed""".split(),
    "claude": "user assistant system summary progress file-history-snapshot custom-title".split(),
    "antigravity": "USER_INPUT PLANNER_RESPONSE CODE_ACTION RUN_COMMAND GENERIC".split(),
}
SUBTYPES = """token_count task_started task_complete turn_started turn_completed
    context_compacted context_compaction compact_boundary message function_call
    function_call_output custom_tool_call custom_tool_call_output exec_command_end
    patch_apply_end mcp_tool_call_begin mcp_tool_call_end error""".split()
USAGE = """input_tokens output_tokens total_tokens cached_input_tokens cache_write_input_tokens
    reasoning_output_tokens cache_read_input_tokens cache_creation_input_tokens billed_tokens"""
# Seuls ces objets structurels sont parcourus. Les textes et cartes
# dynamiques (arguments, outils, chemins, modèles...) restent opaques.
SCHEMA = {
    "": """type subtype timestamp created_at version id sessionId agentId isSidechain
        thread_id message payload data usage model step_index tool_calls input_tokens output_tokens""",
    "payload": """type id thread_id model cli_version timestamp turn_id call_id success status info
        usage pre_compaction_tokens post_compaction_tokens""",
    "payload.info": """context_tokens model_context_window total_token_usage
        last_token_usage last_usage_includes_reasoning""",
    "payload.info.total_token_usage": USAGE,
    "payload.info.last_token_usage": USAGE,
    "payload.usage": USAGE,
    "usage": USAGE,
    "message": "id model role usage content",
    "message.usage": USAGE,
    "message.content[]": "type id role",
    "data": """sessionId timestamp model version copilotVersion turnId toolCallId success
        tokenLimit currentTokens systemTokens conversationTokens toolDefinitionsTokens
        messagesLength isInitial inputTokens outputTokens billedTokens cacheReadTokens
        cacheWriteTokens preCompactionTokens postCompactionTokens modelMetrics""",
}
SCHEMA = {path: set(fields.split()) for path, fields in SCHEMA.items()}
TYPES = {dict: "object", list: "array", str: "string", bool: "boolean",
         int: "integer", float: "number", type(None): "null"}


def obj(value):
    return value if isinstance(value, dict) else {}


def number(value):
    return type(value) is int and 0 <= value <= MAX_TOKEN


def event_name(harness, row):
    name = row.get("type")
    if name not in EVENTS[harness]:
        return "other"
    if name in ("event_msg", "response_item"):
        sub = obj(row.get("payload")).get("type")
        return name + "." + (sub if sub in SUBTYPES else "other")
    if name == "system" and row.get("subtype") == "compact_boundary":
        return "system.compact_boundary"
    return name


def fields(row, path=""):
    unknown = False
    for key, value in row.items():
        if key not in SCHEMA[path]:
            unknown = True
            continue
        child = path + "." + key if path else key
        yield child, TYPES[type(value)]
        if child in SCHEMA and isinstance(value, dict):
            yield from fields(value, child)
        if child + "[]" in SCHEMA and isinstance(value, list):
            for item in value:
                if isinstance(item, dict):
                    yield from fields(item, child + "[]")
    if unknown:
        yield (path + "." if path else "") + "*", "masked"


@contextmanager
def open_local(path):
    # Ouvrir chaque composant relativement au descripteur du parent déjà vérifié.
    if ".." in path.parts or not path.name or os.name != "posix":
        raise ValueError
    flags = os.O_RDONLY | os.O_NOFOLLOW
    directory = os.open(path.anchor or ".", flags | os.O_DIRECTORY)
    try:
        for part in path.parts[int(path.is_absolute()):-1]:
            child = os.open(part, flags | os.O_DIRECTORY, dir_fd=directory)
            os.close(directory)
            directory = child
        if not stat.S_ISREG(os.stat(path.name, dir_fd=directory, follow_symlinks=False).st_mode):
            raise ValueError
        fd = os.open(path.name, flags | os.O_NONBLOCK, dir_fd=directory)
    finally:
        os.close(directory)
    with os.fdopen(fd, "rb") as stream:
        before = os.fstat(fd)
        if not stat.S_ISREG(before.st_mode):
            raise ValueError
        yield stream, before
        if stamp(before) != stamp(os.fstat(fd)):
            raise ValueError


def stamp(info):
    return dict(device=info.st_dev, inode=info.st_ino, size=info.st_size,
                modified=list(divmod(info.st_mtime_ns, 10**9)),
                changed=list(divmod(info.st_ctime_ns, 10**9)))


def reject(_):
    raise ValueError


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError
        result[key] = value
    return result


def decode(raw):
    return json.loads(raw.decode("utf-8"), parse_constant=reject, object_pairs_hook=unique)


def rows(stream, skipped, suffix):
    if suffix == ".json":
        raw = stream.read(MAX_LINE + 1)
        if len(raw) > MAX_LINE:
            skipped["oversized"] += 1
            return
        try:
            value = decode(raw)
        except (ValueError, RecursionError):
            skipped["invalid"] += 1
            return
        for row in value if isinstance(value, list) else [value]:
            if isinstance(row, dict):
                yield row
            else:
                skipped["invalid"] += 1
        return
    while line := stream.readline(MAX_LINE + 1):
        if len(line) > MAX_LINE:
            skipped["oversized"] += 1
            while line and not line.endswith(b"\n"):
                line = stream.readline(MAX_LINE + 1)
            continue
        if not line.strip():
            continue
        try:
            row = decode(line)
            if not isinstance(row, dict):
                raise ValueError
        except (ValueError, RecursionError):
            skipped["invalid"] += 1
            continue
        yield row


class Usage:
    """Référence indépendante pour les seuls compteurs comparables du fichier."""

    def __init__(self):
        self.seen = {}
        self.totals = None
        self.mode = None
        self.uncertain = False

    def observe(self, name, row):
        payload = obj(row.get("payload"))
        data = obj(row.get("data"))
        keys = ("input_tokens", "output_tokens")
        identity = None
        if name == "event_msg.token_count":
            info = obj(payload.get("info"))
            if not info:
                return
            usage = obj(info.get("total_token_usage"))
        elif name == "turn.completed":
            usage = obj(row.get("usage", payload.get("usage")))
        elif name == "assistant":
            message = obj(row.get("message"))
            identity = message.get("id")
            usage = obj(message.get("usage"))
            keys += ("cache_read_input_tokens", "cache_creation_input_tokens")
            if not row.get("sessionId") or not identity:
                self.uncertain = True
        elif name == "assistant.usage" and not row.get("agentId"):
            identity = row.get("id")
            usage = data
            keys = ("inputTokens", "outputTokens")
        elif name == "PLANNER_RESPONSE":
            usage = row
        else:
            if name == "session.shutdown" and data.get("modelMetrics"):
                self.uncertain = True  # Bilan final potentiellement agrégé.
            return

        values = tuple(usage.get(key) for key in keys)
        if not all(map(number, values)) or self.mode not in (None, name):
            self.uncertain = True
            return
        self.mode = name
        if identity:
            if not isinstance(identity, str) or len(identity) > 256:
                self.uncertain = True
                return
            if identity in self.seen:
                self.uncertain |= self.seen[identity] != values
                return
            self.seen[identity] = values
        incoming, outgoing, *cache = values
        pair = incoming + sum(cache), outgoing
        if self.totals is None:
            self.totals = pair
        elif name == "event_msg.token_count":
            self.uncertain |= any(a < b for a, b in zip(pair, self.totals))
            self.totals = pair
        else:
            self.totals = tuple(a + b for a, b in zip(pair, self.totals))
        self.uncertain |= not all(map(number, self.totals))


def read_index(path, harness):
    with open_local(path) as (stream, info):
        if info.st_size > MAX_INDEX:
            raise ValueError
        raw = stream.read(MAX_INDEX + 1)
        if len(raw) != info.st_size:
            raise ValueError
        index = obj(decode(raw))
    parts = index.get("contributions")
    if index.get("format") != INDEX_FORMAT or not isinstance(parts, list):
        raise ValueError
    # Vérifier le même checksum que le cache Rust. Jamais de lecture des chemins décrits.
    checksum = 0xcbf29ce484222325
    for byte in json.dumps(parts, ensure_ascii=False, separators=(",", ":")).encode():
        checksum = (checksum ^ byte) * 0x100000001b3 & MAX_TOKEN
    if checksum != index.get("checksum"):
        raise ValueError
    by_path = defaultdict(list)
    for part in parts:
        files = obj(part).get("files")
        if not isinstance(files, list) or len(files) != 1:
            continue
        source = obj(files[0])
        if source.get("kind") == harness.capitalize() and isinstance(source.get("path"), str):
            by_path[source["path"]].append((source, part))
    return by_path


def compare(index, path, info, usage, skipped):
    matches = index.get(str(path.absolute()), [])
    if len(matches) != 1:
        return "missing" if not matches else "ambiguous"
    source, part = matches[0]
    if obj(source.get("stamp")).get("File") != stamp(info):
        return "stale"
    sessions = part.get("sessions")
    if skipped or not isinstance(sessions, list) or len(sessions) != 1 or part.get("warnings"):
        return "incomplete"
    if usage.uncertain or usage.totals is None:
        return "unverifiable"
    stats = obj(obj(sessions[0]).get("stats"))
    if stats.get("incomplete") or stats.get("ambiguous_usage"):
        return "incomplete"
    metrics = [obj(stats.get(k)) for k in ("input", "output")]
    values = tuple(m.get("value") for m in metrics)
    if not all(map(number, values)):
        return "unverifiable"
    partial = any(m.get("partial") is not False for m in metrics)
    return ("partial_" if partial else "") + ("match" if values == usage.totals else "difference")


def signals(name, row):
    """Présence d'un signal dans un fichier, sans conclure à sa complétude."""
    payload = obj(row.get("payload"))
    data = obj(row.get("data"))
    usage = {}
    if name == "event_msg.token_count":
        info = obj(payload.get("info"))
        if number(info.get("model_context_window")):
            yield "context_capacity"
        if number(info.get("context_tokens")):
            yield "context_reading"
        for key in ("last_token_usage", "total_token_usage"):
            if number(obj(info.get(key)).get("input_tokens")):
                yield key
        usage = obj(info.get("total_token_usage"))
    elif name == "turn.completed":
        usage = obj(row.get("usage", payload.get("usage")))
    elif name == "session.usage_info":
        if number(data.get("currentTokens")):
            yield "context_reading"
            if data.get("isInitial") is True:
                yield "initial_context"
        if number(data.get("tokenLimit")):
            yield "context_capacity"
    elif name == "assistant":
        usage = obj(obj(row.get("message")).get("usage"))
    elif name == "assistant.usage":
        usage = {"input_tokens": data.get("inputTokens"), "output_tokens": data.get("outputTokens")}
    elif name == "PLANNER_RESPONSE":
        usage = row
    for key in ("input_tokens", "output_tokens", "cache_read_input_tokens",
                "cache_creation_input_tokens", "cached_input_tokens", "cache_write_input_tokens"):
        if number(usage.get(key)):
            yield key
    for key in ("preCompactionTokens", "postCompactionTokens"):
        if name in ("session.compaction_start", "session.compaction_complete") and number(data.get(key)):
            yield key
    if name in ("compacted", "event_msg.context_compacted", "response_item.context_compaction",
                "system.compact_boundary", "session.compaction_start", "session.compaction_complete"):
        yield "compaction_marker"


def detect(row):
    for harness, names in EVENTS.items():
        if row.get("type") in names:
            return harness
    if any(key in row for key in ("resourceSpans", "scopeSpans", "spans")):
        return "copilot"
    if "role" in row and ("content" in row or "parts" in row):
        return "antigravity"
    return "unknown"


def files(paths):
    for path in paths:
        if ".." in path.parts or any(p.is_symlink() for p in (path, *path.parents)):
            raise ValueError
        if path.is_dir():
            for root, dirs, names in os.walk(path, onerror=reject):
                dirs.sort()
                for name in sorted(names):
                    candidate = Path(root) / name
                    if candidate.suffix.lower() in (".jsonl", ".ndjson", ".json"):
                        yield candidate
        elif path.suffix.lower() in (".jsonl", ".ndjson", ".json"):
            yield path
        else:
            raise ValueError


def version(row, name):
    # Seules les métadonnées du client peuvent identifier une version.
    if name == "session_meta":
        value = obj(row.get("payload")).get("cli_version")
    elif name == "session.start":
        data = obj(row.get("data"))
        value = data.get("copilotVersion", data.get("version"))
    elif name in EVENTS["claude"] or name in EVENTS["antigravity"]:
        value = row.get("version")
    else:
        return None
    if isinstance(value, str) and re.fullmatch(r"v?\d{1,5}(?:\.\d{1,5}){1,2}", value, re.ASCII):
        return tuple(map(int, value.lstrip("v").split(".")))


def identity(row, name):
    payload = obj(row.get("payload"))
    if name == "session_meta":
        value = payload.get("id")
    elif name == "thread.started":
        value = row.get("thread_id", payload.get("thread_id"))
    elif name == "session.start":
        value = obj(row.get("data")).get("sessionId")
    elif row.get("isSidechain") is True:
        value = row.get("agentId")
    else:
        for key in ("sessionId", "session_id", "threadId", "thread_id",
                    "conversationId", "conversation_id", "thread"):
            if key in row:
                value = row[key]
                break
        else:
            return None
    if isinstance(value, str) and 0 < len(value) <= 256:
        return value


class Schema:
    def __init__(self):
        self.count = 0
        self.present = Counter()
        self.types = defaultdict(Counter)

    def add(self, observed):
        self.count += 1
        self.present.update({field for field, _ in observed})
        for field, kind in observed:
            self.types[field][kind] += 1

    def report(self):
        return {"records": self.count, "fields": {
            k: dict(present=n, presence=round(100 * n / self.count, 2),
                    types=sorted(self.types[k]), type_counts=self.types[k])
            for k, n in self.present.items()
        }}


class Session:
    def __init__(self):
        self.usage = Usage()
        self.ids = set()
        self.compactions = 0
        self.peak = None
        self.pending = False

    def observe(self, row, name):
        key = identity(row, name)
        if key:
            self.ids.add(key)
        if row.get("agentId") and name in EVENTS["copilot"]:
            return
        self.usage.observe(name, row)
        data = obj(row.get("data"))
        info = obj(obj(row.get("payload")).get("info"))
        if name == "session.compaction_start":
            self.pending = True
        if name in ("session.compaction_complete", "system.compact_boundary", "compacted",
                    "event_msg.context_compacted", "response_item.context_compaction"):
            self.compactions += 1
            self.pending = False
        if name == "session.usage_info":
            tokens = data.get("currentTokens")
        elif name == "event_msg.token_count":
            tokens = info.get("context_tokens")
        elif name in ("session.compaction_start", "session.compaction_complete"):
            for key in ("preCompactionTokens", "postCompactionTokens"):
                if number(data.get(key)):
                    self.peak = max(self.peak or 0, data[key])
            return
        else:
            return
        if number(tokens):
            self.peak = max(self.peak or 0, tokens)

    def reference(self, harness):
        result = {"peak_context": self.peak}
        if not self.usage.uncertain and self.usage.totals is not None:
            result["input_tokens"], result["output_tokens"] = self.usage.totals
        # Les notifications Codex d'un même compactage peuvent se recouvrir.
        if harness in ("claude", "copilot") and not self.pending:
            result["compactions"] = self.compactions
        return result


def compare_results(path, sessions, limit):
    expected = {}
    errors = Counter()
    with open_local(path) as (stream, _):
        for i, row in enumerate(rows(stream, errors, path.suffix.lower())):
            if i >= limit:
                raise ValueError
            key = identity(row, "")
            if key is None:
                errors["no_identity"] += 1
            elif key in expected:
                expected[key] = None
            else:
                expected[key] = {k: row[k] for k in ("input_tokens", "output_tokens",
                                                      "peak_context", "compactions") if k in row}
    common = sessions.keys() & expected.keys()
    checks = defaultdict(Counter)
    ambiguous = 0
    for key in common:
        if sessions[key] is None or expected[key] is None:
            ambiguous += 1
            continue
        for metric, value in expected[key].items():
            reference = sessions[key].get(metric)
            status = "unverifiable"
            if number(reference) and number(value):
                status = "match" if reference == value else "difference"
            checks[metric][status] += 1
    return dict(parse_errors=sum(errors.values()), reported_session_count=len(expected),
                log_session_count=len(sessions), matched_session_count=len(common),
                result_only_session_count=len(expected) - len(common),
                log_only_session_count=len(sessions) - len(common),
                ambiguous=ambiguous, metrics=checks)


def inspect(args):
    index = read_index(args.index, args.harness) if args.index else None
    sessions, seen = {}, set()
    overall = defaultdict(Schema)
    groups = defaultdict(lambda: defaultdict(Schema))
    versions = defaultdict(Counter)
    signatures = defaultdict(lambda: defaultdict(set))
    coverage = defaultdict(Counter)
    skipped, checks = Counter(), Counter()
    count = 0
    truncated = False
    excluded = {p.absolute() for p in (args.index, args.compare_results) if p}
    for path in files(args.paths):
        if path.absolute() in excluded:
            continue
        if len(seen) >= args.max_files or count >= args.max_records:
            truncated = True
            break
        errors = Counter()
        session = Session()
        detected = set()
        available = defaultdict(set)
        file_versions = defaultdict(set)
        shapes = defaultdict(set)
        with open_local(path) as (stream, info):
            key = info.st_dev, info.st_ino
            if key in seen:
                continue
            seen.add(key)
            for row in rows(stream, errors, path.suffix.lower()):
                if count >= args.max_records:
                    truncated = True
                    errors["truncated"] += 1
                    break
                count += 1
                h = detect(row) if args.harness == "auto" else args.harness
                name = event_name(h, row)
                detected.add(h)
                observed = set(fields(row))
                groups[h][name].add(observed)
                overall[h].add(observed)
                shapes[h].update(f"{name}/{p}:{t}" for p, t in observed)
                v = version(row, name)
                if v:
                    file_versions[h].add(v)
                available[h].update(signals(name, row))
                if args.compare_results or index is not None:
                    session.observe(row, name)

        skipped.update(errors)
        for h in detected:
            coverage[h].update(available[h])
            choices = file_versions[h]
            if len(choices) == 1:
                v = next(iter(choices))
                if len(signatures[h]) >= 64 and v not in signatures[h]:
                    raise ValueError
                signatures[h][v].update(shapes[h])
                versions[h][v] += 1
            else:
                versions[h]["mixed" if choices else "unknown"] += 1
        if args.compare_results:
            for sid in session.ids:
                ref = None
                if not errors and len(session.ids) == len(detected) == 1 and sid not in sessions:
                    ref = session.reference(next(iter(detected)))
                sessions[sid] = ref
        if index is not None:
            status = compare(index, path, info, session.usage, errors)
            checks["ambiguous" if len(session.ids) > 1 else status] += 1

    if not seen:
        raise ValueError
    diffs = defaultdict(list)
    for h, shapes in signatures.items():
        ordered = sorted(shapes)
        labels = {v: f"v{i}" for i, v in enumerate(ordered, 1)}
        for v in ordered:
            versions[h][labels[v]] = versions[h].pop(v)
        for a, b in zip(ordered, ordered[1:]):
            diffs[h].append({"from": labels[a], "to": labels[b],
                             "added": sorted(shapes[b] - shapes[a]),
                             "removed": sorted(shapes[a] - shapes[b])})
    events = {h: {n: s.count for n, s in group.items()} for h, group in groups.items()}
    schemas = {}
    if not args.summary:
        for h, group in groups.items():
            schemas[h] = overall[h].report()
            schemas[h]["by_event"] = {n: s.report() for n, s in group.items()}
    comparison = None
    if args.compare_results:
        comparison = compare_results(args.compare_results, sessions, args.max_records)
    warnings = []
    if truncated:
        warnings.append("Sample truncated. Counts describe only the inspected subset.")
    if skipped or "unknown" in events or any("other" in group for group in events.values()):
        warnings.append("Incomplete coverage. Check skipped records and unknown formats.")
    for h, header in (("codex", {"session_meta", "thread.started"}), ("copilot", {"session.start"}),
                      ("claude", {"user", "assistant"})):
        if h in events and not header.intersection(events[h]):
            warnings.append(f"{h}: expected session or message events missing.")
    return dict(files_inspected=len(seen), records_inspected=count, unreadable_records=sum(skipped.values()),
                skipped=skipped, harnesses=sorted(groups), events=events,
                schemas=schemas, metrics=coverage, versions=versions,
                format_diffs=diffs, warnings=warnings, comparison=comparison, index_checks=checks)


class Parser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "Invalid arguments. See --help.\n")


def main():
    parser = Parser(description=__doc__, allow_abbrev=False, prog="inspect-logs.py")
    parser.add_argument("paths", type=Path, nargs="+")
    parser.add_argument("--harness", choices=["auto", "codex", "copilot", "claude", "antigravity"],
                        default="auto")
    parser.add_argument("--max-files", type=int, default=1000)
    parser.add_argument("--max-records", type=int, default=100000)
    parser.add_argument("--compare-results", type=Path)
    parser.add_argument("--index", type=Path)
    parser.add_argument("--summary", action="store_true", help="omit per-event fields")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    if min(args.max_files, args.max_records) < 1 or (args.index and args.harness == "auto"):
        parser.error("limits or harness")
    report = inspect(args)
    if args.json:
        print(json.dumps(report, sort_keys=True))
    else:
        print("AgentReplay local log inspection")
        for label, value in report.items():
            if value or isinstance(value, int):
                print(label.replace("_", " ").capitalize(), json.dumps(value, indent=2))


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, RecursionError, OverflowError, MemoryError):
        sys.exit("Inspection failed. Check local files, scope and index format.")

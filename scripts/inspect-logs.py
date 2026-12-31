#!/usr/bin/env python3
"""Read-only, privacy-preserving inspection of local agent logs."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path
from typing import Iterable, Iterator


EXTENSIONS = {".json", ".jsonl", ".ndjson"}
VERSION_KEYS = re.compile(
    r"(?:^|[_.-])(version|copilot.?version|codex.?version|claude.?version)$",
    re.IGNORECASE,
)
METRIC_PARTS = re.compile(
    r"(usage|tokens?|input|output|cache|cost|latency|duration|elapsed|model|count|rate|bytes?|price)",
    re.IGNORECASE,
)
SAFE_VERSION = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.+-]{0,63}")
SESSION_KEYS = {
    "sessionid",
    "session_id",
    "threadid",
    "thread_id",
    "conversationid",
    "conversation_id",
}
PARSE_ERROR = object()


def json_type(value: object) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "boolean"
    if isinstance(value, int) or isinstance(value, float):
        return "number"
    if isinstance(value, str):
        return "string"
    if isinstance(value, list):
        return "array"
    if isinstance(value, dict):
        return "object"
    return type(value).__name__


def safe_field_key(key: object) -> str:
    text = str(key)
    if (
        "/" in text
        or "\\" in text
        or text.startswith(".")
        or re.search(r"\s", text)
        or len(text) > 128
    ):
        return "<dynamic-field>"
    return text


class Schema:
    def __init__(self) -> None:
        self.count = 0
        self.presence: Counter[str] = Counter()
        self.types: dict[str, set[str]] = defaultdict(set)
        self.versions: Counter[str] = Counter()

    def add(self, value: object) -> None:
        self.count += 1
        self._visit(value, "")

    def _visit(self, value: object, prefix: str) -> None:
        kind = json_type(value)
        if prefix:
            self.presence[prefix] += 1
            self.types[prefix].add(kind)

        if isinstance(value, dict):
            for key, child in value.items():
                safe_key = safe_field_key(key)
                path = f"{prefix}.{safe_key}" if prefix else safe_key
                self._visit(child, path)
        elif isinstance(value, list):
            for child in value:
                item_path = f"{prefix}[]" if prefix else "[]"
                self._visit(child, item_path)

    def report(self) -> dict[str, object]:
        fields = {}
        for path in sorted(self.presence):
            fields[path] = {
                "presence": round(100 * self.presence[path] / self.count, 2),
                "types": sorted(self.types[path]),
            }
        return {"records": self.count, "fields": fields}


def iter_records(path: Path, max_records: int) -> Iterator[tuple[int, object]]:
    if path.name == "-" or not path.exists():
        return
    try:
        with path.open("r", encoding="utf-8") as handle:
            if path.suffix.lower() in {".jsonl", ".ndjson"}:
                for line_number, line in enumerate(handle, 1):
                    if not line.strip():
                        continue
                    try:
                        yield line_number, json.loads(line)
                    except json.JSONDecodeError:
                        yield line_number, PARSE_ERROR
                        continue
            else:
                try:
                    value = json.load(handle)
                except json.JSONDecodeError:
                    yield 1, PARSE_ERROR
                    return
                if isinstance(value, list):
                    for index, item in enumerate(value):
                        if index >= max_records:
                            return
                        yield index + 1, item
                else:
                    yield 1, value
    except (OSError, UnicodeDecodeError):
        return


def iter_files(paths: Iterable[Path], max_files: int) -> Iterator[Path]:
    yielded = 0
    for supplied in paths:
        if yielded >= max_files:
            return
        if supplied == Path("-"):
            continue
        if supplied.is_file():
            if supplied.suffix.lower() in EXTENSIONS:
                yield supplied
                yielded += 1
        elif supplied.is_dir():
            for candidate in sorted(supplied.rglob("*")):
                if yielded >= max_files:
                    return
                if candidate.is_file() and candidate.suffix.lower() in EXTENSIONS:
                    yield candidate
                    yielded += 1


def detect_harness(record: object) -> str:
    if not isinstance(record, dict):
        return "unknown"
    if "resourceSpans" in record or "scopeSpans" in record or "spans" in record:
        return "copilot"
    kind = record.get("type")
    if kind == "session.start" or (
        isinstance(kind, str) and kind.startswith(("session.", "tool.", "skill.", "subagent.", "permission.", "assistant."))
    ):
        return "copilot"
    if kind in {"session_meta", "turn_context", "event_msg", "response_item", "thread.started", "item.completed"}:
        return "codex"
    if kind in {"user", "assistant", "system", "progress", "file-history-snapshot", "summary"}:
        if "sessionId" in record or "message" in record:
            return "claude"
    if "role" in record and ("content" in record or "parts" in record):
        return "antigravity"
    return "unknown"


def event_label(record: object) -> str:
    if not isinstance(record, dict):
        return "non-object"
    top = record.get("type")
    if isinstance(top, str):
        payload = record.get("payload")
        subtype = payload.get("type") if isinstance(payload, dict) else None
        if subtype and top in {"event_msg", "response_item"}:
            return f"{top}/{subtype}"
        if top == "session.start" and isinstance(record.get("data"), dict):
            return top
        return top
    if isinstance(record.get("role"), str):
        return f"role/{record['role']}"
    return "unknown"


def walk(value: object) -> Iterator[tuple[str, object]]:
    if isinstance(value, dict):
        for key, child in value.items():
            yield str(key), child
            yield from walk(child)
    elif isinstance(value, list):
        for child in value:
            yield from walk(child)


def sanitized_version(value: object) -> str | None:
    if not isinstance(value, (str, int, float)):
        return None
    text = str(value).strip()
    match = SAFE_VERSION.fullmatch(text)
    return match.group(0) if match else "<redacted>"


def session_hashes(records: Iterable[object]) -> set[str]:
    hashes = set()
    for record in records:
        for key, value in walk(record):
            if key.lower().replace("-", "_") in SESSION_KEYS and isinstance(value, (str, int)):
                text = str(value).strip()
                if text:
                    hashes.add(hashlib.sha256(text.encode("utf-8")).hexdigest())
    return hashes


def compare_results(result_path: Path, log_records: Iterable[object]) -> dict[str, object]:
    result_records = []
    parse_errors = 0
    if result_path.is_file():
        with result_path.open("r", encoding="utf-8") as handle:
            if result_path.suffix.lower() in {".jsonl", ".ndjson"}:
                for line in handle:
                    if not line.strip():
                        continue
                    try:
                        result_records.append(json.loads(line))
                    except json.JSONDecodeError:
                        parse_errors += 1
            else:
                try:
                    value = json.load(handle)
                    result_records = value if isinstance(value, list) else [value]
                except json.JSONDecodeError:
                    parse_errors += 1

    result_ids = session_hashes(result_records)
    log_ids = session_hashes(log_records)
    return {
        "parse_errors": parse_errors,
        "reported_session_count": len(result_ids),
        "log_session_count": len(log_ids),
        "matched_session_count": len(result_ids & log_ids),
        "result_only_session_count": len(result_ids - log_ids),
        "log_only_session_count": len(log_ids - result_ids),
    }


def parser_warnings(harness: str, event_counts: Counter[str], schema: Schema) -> list[str]:
    warnings = []
    fields = set(schema.presence)
    if harness == "copilot":
        if "session.start" not in event_counts:
            warnings.append("No session.start event; start model and session metadata may be missing.")
        if not any(field.endswith("data.sessionId") or field.endswith("data.session_id") for field in fields):
            warnings.append("No Copilot session identity field was observed.")
    elif harness == "codex":
        if "session_meta" not in event_counts and "thread.started" not in event_counts:
            warnings.append("No Codex session_meta/thread.started event was observed.")
        if not any(field.endswith("payload.id") or field.endswith("payload.thread_id") for field in fields):
            warnings.append("No Codex thread identifier field was observed.")
    elif harness == "claude":
        if "user" not in event_counts and "assistant" not in event_counts:
            warnings.append("No Claude user/assistant exchange event was observed.")
        if not any(field.endswith("sessionId") or field.endswith("session_id") for field in fields):
            warnings.append("No Claude session identity field was observed.")
    return warnings


def metric_report(schema: Schema) -> dict[str, object]:
    metrics = {}
    for path in sorted(schema.presence):
        leaf = path.rsplit(".", 1)[-1].lower()
        if METRIC_PARTS.search(leaf):
            metrics[path] = {
                "presence": round(100 * schema.presence[path] / schema.count, 2),
                "types": sorted(schema.types[path]),
            }
    return metrics


def text_output(report: dict[str, object]) -> None:
    print("AgentReplay local log inspection")
    print("Privacy: no raw prompts, source text, credentials or tool output values were emitted.")
    print(f"Files inspected: {report['files_inspected']}")
    print(f"Records inspected: {report['records_inspected']}")
    print(f"Records unreadable: {report['unreadable_records']}")
    print(f"Harnesses: {', '.join(report['harnesses']) or 'none detected'}")

    print("\nEvent types:")
    for harness, events in report["events"].items():
        if not events:
            continue
        print(f"  {harness}:")
        for name, count in sorted(events.items(), key=lambda item: (-item[1], item[0])):
            print(f"    {name}: {count}")

    print("\nJSON fields:")
    for harness, schema in report["schemas"].items():
        print(f"  {harness}:")
        for name, details in schema["fields"].items():
            print(
                f"    {name}: {','.join(details['types'])} "
                f"({details['presence']}% presence)"
            )

    print("\nAvailable metrics:")
    for harness, metrics in report["metrics"].items():
        print(f"  {harness}:")
        if metrics:
            for name, details in metrics.items():
                print(
                    f"    {name}: {','.join(details['types'])} "
                    f"({details['presence']}% presence)"
                )
        else:
            print("    none identified")

    if report["versions"]:
        print("\nDetected versions:")
        for harness, versions in report["versions"].items():
            for version, count in sorted(versions.items()):
                print(f"  {harness} {version}: {count} records")

    if report["format_diffs"]:
        print("\nCross-version format differences:")
        for harness, diffs in report["format_diffs"].items():
            for diff in diffs:
                print(f"  {harness} {diff}")

    if report["warnings"]:
        print("\nParser-format warnings:")
        for harness, warnings in report["warnings"].items():
            for warning in warnings:
                print(f"  {harness}: {warning}")

    if report["comparison"] is not None:
        print("\nAgentReplay result comparison:")
        comparison = report["comparison"]
        for name, value in comparison.items():
            print(f"  {name}: {value}")


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Inspect local agent logs without exposing raw record values."
    )
    parser.add_argument(
        "paths",
        nargs="*",
        type=Path,
        help="Files or directories to inspect; defaults to the current directory.",
    )
    parser.add_argument(
        "--harness",
        choices=["auto", "copilot", "codex", "claude", "antigravity"],
        default="auto",
        help="Force a harness instead of detecting it per record.",
    )
    parser.add_argument("--json", action="store_true", help="Emit machine-readable JSON.")
    parser.add_argument(
        "--compare-results",
        type=Path,
        help="Compare session identities with an AgentReplay JSON or JSONL report.",
    )
    parser.add_argument("--max-files", type=int, default=1000)
    parser.add_argument("--max-records", type=int, default=100000)
    args = parser.parse_args()

    if args.max_files < 1 or args.max_records < 1:
        parser.error("--max-files and --max-records must be positive")

    paths = args.paths or [Path.cwd()]
    files = list(iter_files(paths, args.max_files))

    harness_schemas = defaultdict(Schema)
    harness_events: dict[str, Counter[str]] = defaultdict(Counter)
    harness_versions: dict[str, Counter[str]] = defaultdict(Counter)
    harness_records: dict[str, list[object]] = defaultdict(list)
    records_inspected = 0
    unreadable_records = 0

    for file in files:
        record_index = 0
        for line_number, record in iter_records(file, args.max_records - record_index):
            if record_index >= args.max_records:
                break
            record_index += 1
            if record is PARSE_ERROR:
                unreadable_records += 1
                continue
            if records_inspected >= args.max_records:
                break
            records_inspected += 1
            harness = args.harness if args.harness != "auto" else detect_harness(record)
            harness_schemas[harness].add(record)
            harness_events[harness][event_label(record)] += 1
            harness_records[harness].append(record)

            if isinstance(record, dict):
                for key, value in walk(record):
                    if key.lower().replace("-", "_").endswith("version") or VERSION_KEYS.search(key):
                        version = sanitized_version(value)
                        if version:
                            harness_versions[harness][version] += 1

    comparison = None
    if args.compare_results:
        all_records = [
            record
            for records in harness_records.values()
            for record in records
        ]
        comparison = compare_results(args.compare_results, all_records)

    warnings = {}
    format_diffs = {}
    for harness, schema in harness_schemas.items():
        parser_warning = parser_warnings(harness, harness_events[harness], schema)
        if parser_warning:
            warnings[harness] = parser_warning

        by_version: dict[str, Schema] = {}
        for record in harness_records[harness]:
            version = "<unknown>"
            if isinstance(record, dict):
                for key, value in walk(record):
                    if key.lower().replace("-", "_").endswith("version") or VERSION_KEYS.search(key):
                        version = sanitized_version(value) or version
                        break
            by_version.setdefault(version, Schema()).add(record)

        diffs = []
        if len(by_version) > 1:
            ordered = sorted(by_version)
            baseline_name = ordered[0]
            baseline = by_version[baseline_name]
            for name in ordered[1:]:
                schema_for_version = by_version[name]
                added = sorted(set(schema_for_version.presence) - set(baseline.presence))
                removed = sorted(set(baseline.presence) - set(schema_for_version.presence))
                changed = sorted(
                    path
                    for path in set(baseline.types) & set(schema_for_version.types)
                    if baseline.types[path] != schema_for_version.types[path]
                )
                if added or removed or changed:
                    diffs.append(
                        f"{baseline_name}->{name}: "
                        f"{len(added)} added, {len(removed)} removed, {len(changed)} type changes"
                    )
        if diffs:
            format_diffs[harness] = diffs

    report = {
        "files_inspected": len(files),
        "records_inspected": records_inspected,
        "unreadable_records": unreadable_records,
        "harnesses": sorted(harness_schemas),
        "events": {
            harness: dict(events)
            for harness, events in sorted(harness_events.items())
        },
        "schemas": {
            harness: schema.report()
            for harness, schema in sorted(harness_schemas.items())
        },
        "metrics": {
            harness: metric_report(schema)
            for harness, schema in sorted(harness_schemas.items())
        },
        "versions": {
            harness: dict(sorted(versions.items()))
            for harness, versions in sorted(harness_versions.items())
        },
        "format_diffs": format_diffs,
        "warnings": warnings,
        "comparison": comparison,
    }

    if args.json:
        json.dump(report, sys.stdout, ensure_ascii=False, indent=2)
        sys.stdout.write("\n")
    else:
        text_output(report)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

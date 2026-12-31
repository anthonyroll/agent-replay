"""Contrat de sortie et confidentialité du diagnostic, uniquement sur données fictives."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "inspect-logs.py"
FIXTURES = ROOT / "tests" / "fixtures"
SECRET = "NE_PAS_AFFICHER"


class InspectLogs(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folder = Path(temp.name).resolve()
        self.log = self.folder / (SECRET + ".jsonl")
        self.index = self.folder / "index.json"

    def cli(self, *args, fail=False):
        result = subprocess.run([sys.executable, "-IS", SCRIPT, "--json", *args],
                                capture_output=True, timeout=10)
        output = result.stdout + result.stderr
        for word in (SECRET, "_PRIVE", str(self.folder), "Traceback"):
            self.assertNotIn(word.encode(), output)
        if fail:
            self.assertNotEqual(result.returncode, 0)
            self.assertFalse(result.stdout)
        else:
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertFalse(result.stderr)
            return json.loads(result.stdout)

    def test_four_formats_and_signal_coverage(self):
        for harness, path, signal in (
            ("codex", "triplet/rollout-a.jsonl", "total_token_usage"),
            ("copilot", "analysis/events.jsonl", "context_reading"),
            ("claude", "claude/projet/shared.jsonl", "input_tokens"),
            ("antigravity", "antigravity-cli/brain/shared/.system_generated/logs/transcript.jsonl",
             "output_tokens"),
        ):
            with self.subTest(harness=harness):
                f = FIXTURES / path
                current = self.cli("--harness", harness, f, f)
                self.assertEqual(current["files_inspected"], 1)
                if harness == "antigravity":
                    self.assertEqual(current["events"][harness]["PLANNER_RESPONSE"], 3)
                    self.assertNotIn(signal, current["metrics"][harness])
                else:
                    self.assertEqual(current["metrics"][harness][signal], 1)
                if harness == "codex":
                    self.assertNotIn("context_reading", current["metrics"][harness])

    def test_hostile_names_content_and_invalid_lines(self):
        row = dict(type="event_msg", payload={"type": SECRET, SECRET: SECRET},
                   prompt=SECRET, command=SECRET, **{SECRET: [SECRET]})
        valid = [row, {"type": SECRET}, {"type": ["bad"]},
                 {"type": "assistant", "message": {"content": [{"text": SECRET}]}}]
        self.log.write_bytes(b"\xff\n" + b"x" * (8 * 1024 * 1024 + 2) + b"\n" +
                             b"".join(json.dumps(r).encode() + b"\n" for r in valid) +
                             b'{"type":1,"type":2}\n{"broken":')
        before = self.log.read_bytes()
        out = self.cli("--harness", "codex", self.log)
        self.assertEqual(out["skipped"], {"invalid": 3, "oversized": 1})
        self.assertEqual(out["events"]["codex"]["other"], 3)
        self.assertIn("payload.*", out["schemas"]["codex"]["by_event"]["event_msg.other"]["fields"])
        self.assertEqual(self.log.read_bytes(), before)

    def test_diff_distinguishes_zero_null_absence_and_changed_type(self):
        base = self.folder / "base.jsonl"
        def log(path, version, values):
            start = {"type": "session.start", "data": {"copilotVersion": version}}
            path.write_text("\n".join(json.dumps(r) for r in [start] + [
                dict(type="session.usage_info", data=d) for d in values]))
        log(base, "1.9.0", [{"currentTokens": "secret"}])
        log(self.log, "1.10.0", [{"currentTokens": 0}, {"currentTokens": None}, {}, {}])
        current = self.cli(self.log)
        self.assertEqual(current["metrics"]["copilot"], {"context_reading": 1})
        fields = current["schemas"]["copilot"]["by_event"]["session.usage_info"]["fields"]
        self.assertEqual(fields["data.currentTokens"],
                         dict(present=2, presence=50, types=["integer", "null"], type_counts={"integer": 1, "null": 1}))
        self.assertFalse(current["format_diffs"])
        delta, = self.cli(self.folder)["format_diffs"]["copilot"]
        self.assertIn("session.usage_info/data.currentTokens:integer", delta["added"])
        self.assertIn("session.usage_info/data.currentTokens:string", delta["removed"])

    def test_auto_and_report_metrics(self):
        report = self.folder / "result.json"
        report.write_text(json.dumps([dict(sessionId="demo-a", input_tokens=120,
                                           output_tokens=999, peak_context=10)]))
        result = self.cli(FIXTURES / "triplet/rollout-a.jsonl",
                          "--compare-results", report)["comparison"]
        self.assertEqual(result["matched_session_count"], 1)
        self.assertEqual(result["metrics"], {"input_tokens": {"match": 1},
                                             "output_tokens": {"difference": 1},
                                             "peak_context": {"unverifiable": 1}})
        events = self.cli(FIXTURES / "antigravity-cli")["events"]
        self.assertEqual(events["antigravity"]["PLANNER_RESPONSE"], 3)

    def test_repeated_array_paths_and_version_values(self):
        item = {"type": SECRET, SECRET: SECRET}
        self.log.write_text(json.dumps(dict(type="assistant", version=SECRET,
                                          message=dict(content=[item, item]))))
        schema = self.cli(self.log)["schemas"]["claude"]["by_event"]["assistant"]["fields"]
        self.assertEqual(schema["message.content[].type"]["presence"], 100)
        self.assertEqual(schema["message.content[].*"]["presence"], 100)

    def test_comparison_excludes_report_and_checks_peak_and_compaction(self):
        report = self.folder / "result.jsonl"
        report.write_text(json.dumps(dict(sessionId="demo-revision", compactions=2,
                                          peak_context=10000, input_tokens=1800, output_tokens=250)))
        self.log.write_bytes((FIXTURES / "analysis/events.jsonl").read_bytes())
        out = self.cli(self.folder, "--compare-results", report)
        self.assertEqual(out["files_inspected"], 1)
        self.assertEqual(out["comparison"]["metrics"],
                         {k: {"match": 1} for k in ("input_tokens", "output_tokens",
                                                    "compactions", "peak_context")})

    def test_limits_and_json_array(self):
        source = self.folder / "input.json"
        source.write_text(json.dumps([{"type": "user"}, {"type": "assistant"}]))
        report = self.cli(source, "--max-records", "1")
        self.assertEqual(report["records_inspected"], 1)
        self.assertTrue(report["warnings"])

    def test_reject_paths_and_bad_options_without_echoing_arguments(self):
        self.log.write_text("{}")
        link = self.folder / "link"
        link.symlink_to(self.log)
        parent = self.folder / "parent"
        parent.symlink_to(self.folder, target_is_directory=True)
        fifo = self.folder / "fifo"
        os.mkfifo(fifo)
        for path in (link, parent / self.log.name, fifo, self.index):
            self.cli("--harness", "claude", path, fail=True)
        self.cli("--" + SECRET, fail=True)
        self.cli("--harness", "claude", self.log, "--codex", self.log, fail=True)
        self.cli(fail=True)

    def test_summary_separates_context_from_compaction_and_consumption(self):
        self.log.write_text('{"type":"session.compaction_complete","data":{"postCompactionTokens":20}}')
        out = self.cli("--harness", "copilot", self.log, "--summary")
        self.assertEqual(out["metrics"]["copilot"], {"compaction_marker": 1, "postCompactionTokens": 1})
        self.assertEqual(out["events"]["copilot"]["session.compaction_complete"], 1)
        self.log.write_text('{"type":"PLANNER_RESPONSE","input_tokens":true,"output_tokens":0}')
        out = self.cli("--harness", "antigravity", self.log)
        self.assertEqual(out["metrics"]["antigravity"], {"output_tokens": 1})

    def make_index(self, incoming, partial=False, kind="Claude", output=5):
        st = self.log.stat()
        file = dict(device=st.st_dev, inode=st.st_ino, size=st.st_size,
                    modified=divmod(st.st_mtime_ns, 10**9), changed=divmod(st.st_ctime_ns, 10**9))
        source = dict(path=str(self.log), kind=kind, stamp={"File": file})
        stats = dict(input=dict(value=incoming, partial=partial), output=dict(value=output, partial=False))
        parts = [dict(files=[source], sessions=[dict(title=SECRET, stats=stats)], warnings=[])]
        checksum = 0xcbf29ce484222325
        for byte in json.dumps(parts, ensure_ascii=False, separators=(",", ":")).encode():
            checksum = (checksum ^ byte) * 0x100000001b3 % (2**64)
        self.index.write_text(json.dumps(dict(format=9, checksum=checksum, contributions=parts)))

    def test_index_counts_cumulative_once_and_separates_copilot_agents(self):
        def check(harness, rows, expected):
            self.log.write_text("".join(json.dumps(row) + "\n" for row in rows))
            self.make_index(20, kind=harness.capitalize())
            result = self.cli("--harness", harness, self.log, "--index", self.index)
            self.assertEqual(result["index_checks"], {expected: 1})

        def codex(n):
            info = dict(total_token_usage=dict(input_tokens=n, output_tokens=5))
            return dict(type="event_msg", payload=dict(type="token_count", info=info))

        check("codex", [codex(10), codex(20), codex(20)], "match")
        check("codex", [codex(20), codex(10)], "unverifiable")
        event = dict(type="assistant.usage", id="a", data=dict(inputTokens=20, outputTokens=5))
        check("copilot", [event, event, dict(event, id="b", agentId=SECRET)], "match")
        check("antigravity", [dict(type="PLANNER_RESPONSE", input_tokens=2, output_tokens=5)],
              "difference")

    def test_cache_difference_duplicate_conflict_and_stale_index(self):
        def message(n):
            usage = dict(input_tokens=n, output_tokens=5, cache_read_input_tokens=80,
                         cache_creation_input_tokens=10)
            return json.dumps(dict(type="assistant", sessionId=SECRET,
                                   message=dict(id=SECRET, usage=usage))) + "\n"

        def check(status):
            checks = self.cli("--harness", "claude", self.log, "--index", self.index)["index_checks"]
            self.assertEqual(checks, {status: 1})

        self.log.write_text(message(10) * 2)
        self.make_index(10, partial=True)
        check("partial_difference")
        self.make_index(100)
        check("match")
        self.log.write_text(message(10) + message(11))
        check("stale")
        self.make_index(100)
        check("unverifiable")
        index = json.loads(self.index.read_text())
        index["checksum"] += 1
        self.index.write_text(json.dumps(index))
        self.cli("--harness", "claude", self.log, "--index", self.index, fail=True)


if __name__ == "__main__":
    unittest.main()

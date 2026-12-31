# AgentReplay

## Understand and optimize coding workflows

AgentReplay brings together sessions from multiple harnesses to provide a clear breakdown of every session, including comparisons, token usage, and tool activity. This makes it easier to identify ways to optimize harnesses and workflows—not just review sessions.

<a name="lancement-depuis-windows"></a>

## Installing on WSL

Open an Ubuntu 24.04 terminal in WSL 2. [WSLg](https://learn.microsoft.com/en-us/windows/wsl/tutorials/gui-apps) is required to display the application window, and [rustup](https://rustup.rs/) is required to install the Rust version specified by the project.

```bash
sudo apt update
sudo apt install git build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libegl1 libgl1-mesa-dri

git clone https://github.com/anthonyroll/agent-replay.git
cd agent-replay
cargo install --path . --locked
agent-replay
```

By default, `agent-replay` opens locally available sessions. To try the app with the sample sessions in this repository, run this command from the project root.

```bash
agent-replay --codex tests/fixtures/analysis --copilot tests/fixtures/analysis
```

The [user guide](docs/usage.md) explains how to import other logs,
<a name="statistiques-et-comparaison"></a>[compare sessions](docs/usage.md#statistiques-et-comparaison), and understand data about
<a name="compactages"></a>[compactions](docs/usage.md#compactages) and
<a name="coûts-observés"></a>[observed costs](docs/usage.md#coûts-observés).

On the home screen (**Accueil**), **Vider le cache** clears the [local session indexes](docs/usage.md#index-local). The logs and preferences stay in place. The next refresh can rebuild the indexes.

## Inspect real log structures locally

The read-only inspection tool can summarize locally stored session formats without printing prompt text or tool output:

```bash
python3 scripts/inspect-logs.py --harness auto /path/to/relevant/log-directory
```

Use `--json` for machine-readable aggregated output and `--compare-results` to compare session identities from an AgentReplay JSON or JSONL report. The script reports event types, JSON schemas and field presence rates, version differences, harness metrics and parser-format warnings. Raw record values are not emitted. Never pass real logs to automated tests or CI.

<a name="vérification"></a>[Run the tests](docs/usage.md#vérification) · [View the specifications](docs/specs/README.md)

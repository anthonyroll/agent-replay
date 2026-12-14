# AgentReplay

## C’est quoi ?

AgentReplay est une application de bureau pour relire tes sessions Codex (Desktop et CLI) et GitHub Copilot CLI. Tu peux retrouver le diff d’un fichier et voir si c’est l’agent principal ou un sous-agent qui l’a modifié. L’onglet **Statistiques** te permet aussi de comparer la consommation de tokens de deux sessions.

Tes journaux restent sur ta machine. AgentReplay les lit sans exécuter les commandes qu’ils contiennent. Un [index local](docs/usage.md#index-local) permet de retrouver les sessions au démarrage. Quand tu ouvres une édition, AgentReplay relit son diff dans le journal d’origine.

<a name="lancement-depuis-windows"></a>

## Installation sous WSL

Ouvre un terminal Ubuntu 24.04 sous WSL 2. Il te faut [WSLg](https://learn.microsoft.com/fr-fr/windows/wsl/tutorials/gui-apps) pour afficher la fenêtre et [rustup](https://rustup.rs/) pour installer la version de Rust prévue par le projet.

```bash
sudo apt update
sudo apt install git build-essential pkg-config libfontconfig-dev \
  libwayland-dev libxkbcommon-dev libegl1 libgl1-mesa-dri

git clone https://github.com/anthonyroll/agent-replay.git
cd agent-replay
cargo install --path . --locked
agent-replay
```

Par défaut, `agent-replay` ouvre tes sessions locales. Pour l’essayer avec les sessions fictives du dépôt, lance cette commande depuis la racine du projet.

```bash
agent-replay --codex tests/fixtures/analysis --copilot tests/fixtures/analysis
```

Le [guide d’utilisation](docs/usage.md) explique comment importer d’autres journaux,
<a name="statistiques-et-comparaison"></a>[comparer des sessions](docs/usage.md#statistiques-et-comparaison) et lire les données sur les
<a name="compactages"></a>[compactages](docs/usage.md#compactages) et les
<a name="coûts-observés"></a>[coûts observés](docs/usage.md#coûts-observés).

<a name="vérification"></a>[Lancer les tests](docs/usage.md#vérification) · [Consulter les spécifications](docs/specs/README.md)

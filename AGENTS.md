# AgentReplay

## Au début d’une session ou après un compactage

1. Lire [Reprise de session](PLAN.md#reprise-de-session) et le bilan qui suit. `PLAN.md` est le journal de travail unique du projet.
2. Identifier la demande en cours. Relire la section correspondante des [tâches à faire](PLAN.md#tâches-à-faire) et les dernières décisions utiles du [journal](PLAN.md#journal-de-travail). Les cases ouvertes sont des pistes à traiter selon la demande de l’utilisateur.
3. Vérifier les fichiers concernés et les changements locaux avant d’éditer. Préserver le travail déjà présent. Si la spécification actuelle contredit le code, signaler l’écart avant de poursuivre. Les entrées historiques décrivent l’état à leur date.
4. Pour une tâche non triviale, préciser la spécification et le plan dans `PLAN.md`, puis implémenter et vérifier. Regrouper les questions si une décision manque. Répondre en français, de façon concise.

## Repères dans le projet

| Emplacement | Rôle |
| --- | --- |
| [README.md](README.md) | Lancement, sources acceptées, options d’import et parcours utilisateur. |
| [src/main.rs](src/main.rs) | Arguments, polices intégrées et fenêtre GPUI. |
| [src/imports/](src/imports/) | Découverte dans `sources.rs`, lecteurs Copilot, OpenTelemetry et Codex, fusion des sessions et classement par activité. |
| [src/ui/](src/ui/) | Navigation dans `mod.rs`, accueil, sessions et sous-agents, lecteur de diff commun et thèmes. |
| [src/model/](src/model/) | Scénarios synthétiques et contrôles simulés. La mention `AGENTS.md:12` dans les démos est fictive et indépendante du présent fichier. |
| [tests/fixtures/](tests/fixtures/) | Journaux fictifs à utiliser pour les essais et les captures. Les tests unitaires se trouvent dans les modules Rust. |

## Décisions à préserver

- Lire les journaux locaux sans lancer les harness, modifier leurs réglages, contacter un service ou exécuter les commandes trouvées dans les traces. Un import explicite limite les deux bibliothèques aux sources indiquées.
- Garder les données personnelles hors des tests, captures et comptes rendus. Ne pas recopier de prompts, raisonnements, commandes ni sorties brutes. Les diffs peuvent contenir du code sensible.
- L’accueil regroupe Codex Desktop et CLI dans une entrée et garde Copilot CLI séparé. L’activité des sous-agents contribue à la date du parent. Leurs contextes et éditions restent distincts.
- Distinguer les faits observés des résultats simulés. Une donnée absente reste inconnue. Un appel d’outil réussi ne démontre pas la conformité d’un diff.
- Conserver une interface sobre, Inter pour l’interface et JetBrains Mono pour le code. Les thèmes se règlent séparément. Préserver la navigation au clavier et la lisibilité à 820 × 480.
- Demander l’accord avant d’ajouter une dépendance, de changer une API publique, un schéma partagé, la CI ou l’infrastructure.
- Dans ce dépôt, les commits et les push Git ordinaires liés à la tâche demandée ne nécessitent pas de confirmation supplémentaire. Garder une confirmation explicite pour les commandes destructives, le force-push et les mises en production.

## Vérifier depuis Windows

Exécuter Cargo depuis PowerShell à la racine du projet via Ubuntu 24.04 sous WSL 2. Respecter [rust-toolchain.toml](rust-toolchain.toml) et [Cargo.toml](Cargo.toml). GPUI utilise Wayland uniquement. Pour réutiliser les artefacts de compilation Linux, lancer les commandes suivantes dans la même session PowerShell.

```powershell
$cargoEnv = 'export CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6'
wsl.exe -d Ubuntu-24.04 -- bash -lc "$cargoEnv && cargo fmt --check && cargo check --locked && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings"
```

Pour vérifier l’interface sous WSLg avec les seules données fictives et des préférences isolées, ouvrir **Accueil** depuis la barre de navigation après le lancement.

```powershell
$demo = 'XDG_CONFIG_HOME="$HOME/.cache/agent-replay/ui-check" cargo run --locked -- --copilot tests/fixtures/copilot --otel tests/fixtures/copilot/otel.jsonl --codex tests/fixtures/codex --codex tests/fixtures/codex/exec.jsonl'
wsl.exe -d Ubuntu-24.04 -- bash -lc "$cargoEnv && $demo"
```

## Avant de terminer ou de passer la main

- Mettre à jour le point de reprise de `PLAN.md` en remplaçant le précédent. Indiquer la date, la demande active, ce qui a été fait, ce qui reste, les blocages et la prochaine action si elle est connue.
- Actualiser le bilan et les cases concernées. Consigner dans le journal les décisions, leurs conséquences, les fichiers en cours et leurs responsables en cas de travail partagé. Distinguer les contrôles réellement exécutés des vérifications restantes.
- Pour une modification documentaire, vérifier les liens et la cohérence du texte. Pour une modification de code, exécuter les contrôles Rust et vérifier les parcours touchés. Actualiser le README lorsque l’usage change.

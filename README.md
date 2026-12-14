# AgentReplay

AgentReplay affiche les sessions locales de **GitHub Copilot CLI**, **Codex Desktop** et **Codex CLI**, leurs diffs et leurs statistiques. Il permet de comparer plusieurs sessions. Deux démos synthétiques illustrent trois questions indépendantes. La consigne a-t-elle été transmise au modèle ? Le changement la respecte-t-il ? Un contrôle a-t-il réussi pour cette version précise ?

L’application lit les traces en mémoire. Elle ne lance ni Copilot ni Codex, ne modifie pas leurs réglages et ne contacte aucun service. Seules les démos comportent des verdicts et des contrôles simulés.

## Lancement depuis Windows

Depuis la racine du projet dans PowerShell, lancer le binaire Linux dans Ubuntu 24.04 sous WSL 2. La fenêtre s’affiche sur le bureau Windows avec [WSLg](https://learn.microsoft.com/fr-fr/windows/wsl/tutorials/gui-apps).

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo run --locked'
```

Le projet utilise Rust 1.100.1, sélectionné par `rust-toolchain.toml`, et GPUI 0.3.0 avec [Wayland uniquement](https://gpui.rs/docs/platforms/linux/). La distribution doit disposer de rustup, des outils de compilation, de pkg-config, de Fontconfig, de Wayland, de xkbcommon et d’un pilote graphique compatible. Le premier lancement télécharge les composants Rust et les dépendances manquants.

Pour conserver les fichiers de compilation sur le système de fichiers Linux quand les sources sont sur le disque Windows, utiliser cette variante. Elle réutilise le cache des essais de la V0.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6 cargo run --locked'
```

## Accueil et apparence

Sans argument, AgentReplay ouvre **Accueil** et lit les deux bibliothèques en arrière-plan. **Copilot CLI** et **Codex** ont chacun une ligne. Pour Codex, les sessions Desktop et CLI sont classées ensemble. Cliquer sur une ligne ouvre la dernière édition de la conversation ou son contexte si aucune édition n’est disponible. **Actualiser** relit les deux bibliothèques. Les onglets de navigation donnent accès à toutes les sessions.

Le classement retient la dernière activité consignée en UTC, y compris celle des sous-agents rattachés au fil. À date égale, l’identifiant départage les sessions. Si plusieurs conversations sont disponibles sans date exploitable, l’accueil le signale et donne accès à la liste.

**Apparence** permet de choisir indépendamment le thème de l’interface (**Sombre** ou **Clair**) et celui du code (**Sombre**, **Clair** ou **Minuit**). Le résultat est visible immédiatement. Le choix est enregistré dans `$XDG_CONFIG_HOME/agent-replay/appearance.json` ou, par défaut, dans `~/.config/agent-replay/appearance.json` sous WSL. Seuls les deux noms de thèmes y figurent.

Les diffs affichent le fichier, les décomptes des ajouts et suppressions et, lorsque le patch les précise, les numéros de ligne avant et après modification. Les signes + et − distinguent les changements même sans couleur. Les lignes longues s’adaptent à la largeur du panneau. Le signe ↳ indique la suite d’une ligne.

Le binaire embarque [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1) pour l’interface et [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/tree/v2.304) pour le code, sous licence OFL ([Inter](assets/inter/OFL.txt), [JetBrains Mono](assets/jetbrains-mono/OFL.txt)). Les icônes proviennent de [GitHub Octicons](https://github.com/primer/octicons/blob/main/icons/copilot-24.svg) ([licence](assets/icons/LICENSE-octicons)) et de [Lobe Icons](https://github.com/lobehub/lobe-icons/blob/master/packages/static-svg/icons/codex.svg) ([licence](assets/icons/LICENSE-lobe-icons)).

## Lire une session Codex Desktop ou CLI

Dans **Codex**, la barre latérale distingue Desktop et CLI d’après les métadonnées du fil. **Actualiser** relit les fichiers et conserve la sélection si elle existe toujours.

- **Contexte** présente les modèles et les appels d’outils, y compris les appels MCP identifiés. Le lecteur ne déduit pas l’utilisation de skills à partir des messages.
- **Modifications** présente les éditions du fil sélectionné. Les créations, suppressions et mises à jour sont lisibles quand le journal contient le code correspondant. Une opération échouée ou simplement demandée ne compte pas comme une édition.
- **Sous-agents** apparaît si des fils enfants sont rattachés à la conversation. La liste indique leurs noms, les fichiers concernés, les modèles et le nombre d’éditions. Cliquer sur une ligne ouvre le contexte et les diffs de cet agent. **← Sous-agents** revient à la liste. Les compteurs du parent excluent les éditions des enfants.

L’import automatique recherche les [journaux locaux de Codex](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs) dans `sessions` et `archived_sessions` sous `~/.codex` ou `$CODEX_HOME` dans WSL. Depuis un projet sous `/mnt/c/Users/<profil>/`, il consulte également `/mnt/c/Users/<profil>/.codex`. Il ignore les fils internes de contrôle. Un sous-agent dont le parent est absent reste consultable séparément.

Pour essayer la vue avec les journaux fictifs du projet, lancer cette commande dans PowerShell.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6 cargo run --locked -- --codex tests/fixtures/codex --codex tests/fixtures/codex/exec.jsonl'
```

`--codex` accepte un journal JSONL, un dossier de sessions, un dossier daté ou le dossier `.codex`. Dans un dossier, la découverte vise les fichiers `rollout-*.jsonl`. Pour retrouver les sous-agents, inclure leurs journaux dans l’import. Pour lire une [sortie JSONL de `codex exec --json`](https://developers.openai.com/codex/noninteractive/), indiquer directement son fichier. Si le flux ne contient que les chemins modifiés, AgentReplay affiche leurs noms et signale l’absence de diff.

## Lire une session Copilot CLI

Dans **Copilot CLI**, sélectionner **Actualiser** pour relire les fichiers. Depuis la racine du projet sous Windows, le lecteur cherche les [journaux de session](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference) dans les deux environnements.

- Sous Ubuntu, il utilise `~/.copilot/session-state` ou `$COPILOT_HOME/session-state` si la variable est définie dans WSL.
- Dans un projet sous `/mnt/c/Users/<profil>/`, il consulte aussi `/mnt/c/Users/<profil>/.copilot/session-state`.
- Si `COPILOT_OTEL_FILE_EXPORTER_PATH` est définie dans WSL, il lit aussi cet [export OpenTelemetry](https://docs.github.com/en/copilot/reference/enterprise-administrators/opentelemetry-reference).

Pour ouvrir uniquement les deux sessions fictives du projet, lancer cette commande depuis PowerShell.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6 cargo run --locked -- --copilot tests/fixtures/copilot --otel tests/fixtures/copilot/otel.jsonl'
```

Chaque option est répétable et peut être utilisée seule ou avec `--codex`. Dès qu’une source est indiquée, AgentReplay lit uniquement les sources explicites, dans les deux onglets. La présence de `--codex` ouvre **Codex** au démarrage. Les chemins WSL et les chemins Windows absolus avec lettre de lecteur sont acceptés.

| Option | Source |
| --- | --- |
| `--copilot` | Un fichier `events.jsonl`, son dossier ou le dossier `session-state` qui contient les sessions. |
| `--otel` | Un fichier JSONL de spans Copilot ou de lots OTLP JSON avec `resourceSpans`. Pour un export réparti sur plusieurs fichiers, répéter l’option pour chaque fichier. |

**Contexte** regroupe les modèles, skills, serveurs MCP et outils consignés pour la session. Le journal et les exports sont rapprochés par identifiant de session. Une opération sans cet identifiant peut être rattachée par son `traceId` si la trace ne désigne qu’une session. Une absence dans la liste ne permet pas de conclure qu’un outil était indisponible ou inutilisé.

**Modifications** présente les éditions attestées par le journal et les diffs unifiés lisibles. Un appel d’outil ou une commande réussie ne valide aucune règle. Le lecteur ne reconstitue pas le contenu manquant depuis le dépôt. Il n’affiche ni les prompts ni les sorties brutes des outils. **Les diffs peuvent eux-mêmes contenir du code sensible et des chemins locaux.**

Au-dessus de chaque diff, **Appel** situe le début de l’édition dans le fil. **Confirmation** indique que seul le résultat a pu être rattaché. Selon les données disponibles, la vue précise le tour, l’heure UTC, le modèle, l’outil, le dernier volume de contexte relevé, les compactages signalés et les skills invoqués dans ce tour depuis le dernier compactage. Ces observations ne prouvent pas qu’une consigne a été transmise au modèle.

Le lecteur ignore les exports de métriques OpenTelemetry et les lignes vides. Il lit les attributs des spans. Il signale les lignes JSON invalides ou supérieures à 8 Mio. L’aperçu d’un diff est limité à 2 000 lignes et 4 096 octets par ligne.

## Statistiques et comparaison

Sélectionner un fil puis **Statistiques**. La fiche affiche d’abord la durée, les tokens entrants et sortants et les erreurs. Elle détaille ensuite l’activité, les modifications, les compactages et les coûts observés. Les compteurs du fil principal excluent les sous-agents. Pour consulter un enfant, ouvrir **Sous-agents**, choisir un agent puis **Statistiques**.

Pour comparer des sessions, cliquer sur **Comparer**, ajouter au moins un fil et choisir **Terminer**. La première colonne garde la référence. **Préc.** et **Suiv.** font défiler les autres colonnes quand la largeur est insuffisante. **Modifier** rouvre la sélection. **Quitter** ramène à la fiche du même fil. Tab et Entrée permettent de choisir les contrôles. Page précédente et Page suivante font défiler la fiche. Échap ferme le sélecteur en conservant les choix.

- Un tiret indique une valeur indisponible. Un astérisque indique un total partiel. La durée couvre les horodatages observés dans le fil. Les lignes sont comptées sur les diffs disponibles avant la limite d’aperçu et les fichiers par chemin distinct.
- Les écarts représentent la session comparée moins la référence. Ils sont omis pour les données absentes ou partielles et entre un fil principal et un sous-agent. Les tours de Copilot, les invocations OpenTelemetry et les tours Codex ont des définitions différentes. Aucun pourcentage n’est calculé sur une référence nulle.
- Le lecteur rapproche les appels par identifiant. En cas de chevauchement incertain avec un export, il conserve le décompte du journal et le signale comme partiel. Les cumuls de tokens ne sont pas additionnés aux relevés qu’ils recouvrent.

### Compactages

Chaque marqueur indique sa position dans le fil, son état, la date UTC et le modèle lorsqu’ils sont connus. Le pourcentage de réduction exige deux relevés de contexte et une valeur initiale non nulle. Un nombre de messages retirés ne suffit pas à identifier les consignes perdues. Seules les références explicites à des lignes d’`AGENTS.md` sont affichées.

Sur la fiche, **Comparer les périodes** affiche les tours terminés les plus proches du compactage, en nombre égal de chaque côté, jusqu’à trois. Un tour qui traverse le compactage est exclu. La comparaison s’arrête au compactage suivant ou à une interruption dans la suite des tours. Le tableau indique les numéros de tours, leur durée cumulée, les tokens consommés, les appels supplémentaires au même nom d’outil et le nombre d’essais jusqu’à la première édition confirmée. L’écart correspond à la valeur après moins celle d’avant. Aucun lien de causalité n’est établi. Sans mesure comparable, la fiche indique **Impact indéterminé**.

### Coûts observés

La fiche distingue les tokens attribués aux skills, aux compactages et aux sorties d’outils des volumes de texte en octets UTF-8. Les catégories peuvent recouvrir une partie de la consommation du fil. Elles ne s’ajoutent pas à son total. Seules les données explicitement fournies renseignent la facturation et les économies estimées par RTK. AgentReplay ne consulte aucune base RTK et ne déduit aucune économie des tokens facturés.

Les [exemples fictifs](tests/fixtures/analysis) illustrent des champs facultatifs tels que `tokenCount`, `outputTokens`, `billedTokens` et `rtk.saved_tokens`. Leur présence dépend de la source. Pour les essayer, utiliser la commande ci-dessous en remplaçant les deux occurrences de `tests/fixtures/statistics` par `tests/fixtures/analysis`. La session Copilot passe de 10 000 à 6 000 tokens de contexte au premier compactage. Le second termine le fil principal.

### Essai de comparaison

Pour essayer la comparaison sur les [données fictives](tests/fixtures/statistics), ouvrir **Statistiques** dans Codex, puis ajouter la session Copilot. La référence dure 40 secondes, la session Copilot 30 secondes et le sous-agent Codex 11 secondes.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6 XDG_CONFIG_HOME="$HOME/.cache/agent-replay/ui-check" cargo run --locked -- --copilot tests/fixtures/statistics --codex tests/fixtures/statistics --codex tests/fixtures/codex/exec.jsonl'
```

## Lire une démo

Ouvrir **Démos**. Dans **PY-1**, une commande est enregistrée à travers une abstraction du domaine. Sélectionner **PY-2** pour voir le changement suivant, qui importe directement le stockage SQLite. Le succès simulé de PY-1 reste dans l’historique. Aucun contrôle ne valide PY-2.

Passer à **TypeScript** ouvre **TS-1**, conforme malgré une transmission inconnue et un contrôle sauté. Sur **TS-2**, la consigne a été transmise, le diff la viole et le contrôle échoue. Revenir à Python ouvre à nouveau PY-1.

Python et TypeScript servent uniquement à illustrer la même règle. Le modèle Rust traite les diffs comme du texte et fonde ses décisions sur les preuves, annotations et contrôles du scénario. Aucun interpréteur Python, environnement Node.js ou serveur de base de données n’est requis.

## Vérification

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo fmt --check && cargo check --locked && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings'
```

Les [cas attendus et les parcours de vérification](PLAN.md) couvrent les démos et l’import. Les tests utilisent des traces fictives [Copilot](tests/fixtures/copilot) et [Codex](tests/fixtures/codex) et ne lisent pas les journaux personnels.

Pour mesurer les lectures, exécuter séparément cet essai graphique sous WSLg. Il ouvre l’accueil sur le jeu fixe de journaux fictifs, lance **Actualiser** puis ferme la fenêtre. Chaque passage indique le délai avant import, le temps d’import des deux bibliothèques en parallèle, le délai total jusqu’à la trame suivant le rendu des deux dernières sessions et les octets lus. Le délai au démarrage inclut l’initialisation de GPUI. Il exclut la compilation.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'CARGO_TARGET_DIR="$HOME/.cache/agent-replay/target" CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=6 XDG_CONFIG_HOME="$HOME/.cache/agent-replay/ui-check" cargo test --locked ui::measurement::measure_home -- --ignored --nocapture'
```

## Feuille de route

Les prochaines étapes suivent l’[ordre validé](PLAN.md#ordre-validé). Elles couvrent le cache local, les contrôles associés aux règles, la comparaison de trois exécutions et les animations.

# AgentReplay

AgentReplay permet de parcourir les sessions locales de Copilot CLI et de Codex, de lire leurs diffs et de comparer leurs statistiques. Deux démos illustrent trois questions indépendantes. La consigne a-t-elle été transmise au modèle ? Le changement la respecte-t-il ? Un contrôle a-t-il réussi pour ce snapshot précis ?

## Reprise de session

**14 décembre 2026.** Les [tâches 20 à 22](#harness-et-configuration) sont spécifiées. Les issues [#9](https://github.com/anthonyroll/agent-replay/issues/9), [#10](https://github.com/anthonyroll/agent-replay/issues/10) et [#11](https://github.com/anthonyroll/agent-replay/issues/11) sont ouvertes. Les trois fonctionnalités restent à implémenter. Aucun blocage pour la suite du plan.

**Prochaine étape.** [Tâche 12 — Actualiser les sessions quand les sources changent](docs/specs/12-changements-sources.spec.md) ([issue #3](https://github.com/anthonyroll/agent-replay/issues/3)). Son prérequis est satisfait. Commencer par comparer l’actualisation avec cache à un import complet après modification d’une copie des journaux fictifs. Vérifier ensemble les tâches 10 à 12 sur les mêmes données.

**Suite du plan.** Il reste onze tâches ouvertes, dont six dans l’ordre validé. Les tâches 18 à 22 restent sans priorité fixée. Pour la [tâche 19](docs/specs/19-statistiques-et-sessions.spec.md), conserver **Synthèse** et les indicateurs neutres avec couleur facultative. Vérifier les métadonnées de titre par source avant l’implémentation.

## État au 14 décembre 2026

**8 lots livrés**

- [x] **V0** — Application native Rust et GPUI sous WSLg, deux démos et quatre snapshots avec contrôles simulés.
- [x] **Copilot CLI** — Lecture locale des journaux `events.jsonl` et des exports OpenTelemetry, rapprochement des sources, contexte et modifications.
- [x] **Codex Desktop et CLI** — Bibliothèque commune, origine du fil et navigation dans les sous-agents depuis leur conversation parente.
- [x] **Accueil et navigation** — Dernière session de chaque groupe selon son activité, actualisation des deux bibliothèques et icônes des harness.
- [x] **Apparence et diffs** — Inter pour l’interface, JetBrains Mono pour le code, thèmes indépendants et persistants, numéros de ligne, compteurs et retours visuels.
- [x] **Mesures et statistiques** — Essai reproductible du chargement, statistiques par fil, repérage des compactages et [comparaison de sessions](docs/usage.md#statistiques-et-comparaison).
- [x] **Analyse du fil** — Fiche individuelle, contexte par édition, [réduction et activité autour des compactages](docs/usage.md#compactages) et [coûts observés](docs/usage.md#coûts-observés).
- [x] **Index local** — Restauration des bibliothèques inchangées, lecture des diffs à la demande, reconstruction automatique et [vidage du cache](docs/usage.md#index-local).

La dernière vérification a validé 98 tests, le formatage, la compilation et Clippy. Les deux essais graphiques ont réussi séparément. Le [journal de travail](#journal-de-travail) détaille les essais sous WSLg et leurs limites.

**11 [tâches à faire](#tâches-à-faire)**

| Chantier | Tâches | Travail restant |
| --- | ---: | --- |
| [Cache local](#cache-local-des-sessions) | 1 | Détecter les changements de sources et recalculer les sessions concernées. |
| [Statistiques et sessions](#statistiques-et-comparaison-de-sessions) | 1 | Mettre en place la synthèse avec couleurs facultatives, détecter RTK et retrouver une session par son titre. |
| [Autres tâches](#autres-tâches-déjà-prévues) | 2 | Relier les règles à des contrôles et comparer trois exécutions. |
| [Animations](#animations-fluides-dans-toute-lapplication) | 3 | Couvrir les interactions, harmoniser les transitions et respecter la préférence de réduction des animations. |
| [Distribution](#exécutables-windows-et-linux) | 1 | Fournir deux exécutables natifs prêts à lancer. |
| [Harness et configuration](#harness-et-configuration) | 3 | Ajouter Claude Code et Antigravity, configurer les favoris au premier lancement et regrouper les réglages. |

### Ordre validé

| Rang | Tâches dans l’ordre validé | Motif |
| --- | --- | --- |
| 1 | Mesurer le démarrage et l’actualisation. | Conserver une référence avant d’enrichir les imports. |
| 2 à 5 | Calculer les statistiques par fil sans doublons, détecter les compactages, afficher la vue Statistiques, puis comparer les sessions. | La fiche et la comparaison doivent utiliser les mêmes calculs. |
| 5 bis | Simplifier la fiche de session et ouvrir la comparaison sur demande. | Donner la priorité aux mesures essentielles. |
| 6 à 9 | Préciser le contexte par modification, mesurer la réduction du contexte, comparer les périodes avant et après compactage, puis estimer les coûts observables. | Ces analyses partagent la chronologie des événements. La comparaison des périodes reste possible sans mesure du volume de contexte. |
| 10 à 12 | Indexer les sessions avec chargement des diffs à la demande, gérer l’invalidation et la reconstruction, puis détecter les changements des sources. | Stabiliser d’abord les métadonnées utiles. Vérifier les trois tâches ensemble par comparaison avec un import complet. |
| 13 et 14 | Relier les règles aux contrôles et à leurs résultats, puis comparer les trois exécutions. | Réutiliser la comparaison de sessions et rattacher chaque résultat au bon snapshot. Ce chantier est indépendant du cache. |
| 15 à 17 | Prendre en charge la réduction des animations, ajouter les retours d’interaction, puis harmoniser les transitions. | La préférence peut être prise en charge dès le début. Finaliser les transitions une fois les nouvelles vues disponibles. |

### Tâches 1 à 5

**Spécification.** Mesurer sur les mêmes données fictives le délai de rendu des deux dernières sessions, la durée de l’import et les octets lus au démarrage puis à l’actualisation. Pour chaque fil, présenter les métriques observées et les compactages successifs avec leur position et leur modèle si connu. Conserver les données manquantes et les résultats partiels comme tels. La comparaison de plusieurs sessions doit reprendre les mêmes mesures que la fiche de référence, indiquer l’origine, les modèles et le périmètre, et exclure les écarts non comparables et les pourcentages sans dénominateur.

**Plan et vérification.**

1. Instrumenter un essai reproductible sous WSLg sur les fixtures existantes et relever la référence avant modification des lecteurs.
2. Isoler les observations par fil et par source. Vérifier les doublons, les erreurs, les compteurs cumulés et les diffs incomplets.
3. Rattacher les compactages à leur fil sans conserver le contenu du contexte. Tester les marqueurs successifs et les sous-agents.
4. Afficher les statistiques dans la navigation existante, y compris pour un sous-agent. Préserver la sélection à l’actualisation.
5. Ajouter la sélection de plusieurs sessions et les écarts. Vérifier l’identité des valeurs, les absences et les zéros, refaire les mesures et les contrôles Rust, vérifier le rendu sous WSLg et documenter l’usage.

### Tâches 5 bis à 9

**Spécification.** La fiche seule met en avant durée, tokens et erreurs dès 820 × 480. La comparaison reste accessible sur demande. Chaque édition montre le contexte observé dans son fil au moment de l’appel, ou à la confirmation si le début manque. La présence d’un outil ou d’un skill ne prouve pas la transmission d’une consigne.

Pour chaque compactage, distinguer les volumes de contexte attestés, les éléments retirés explicitement signalés et les variations d’activité. Comparer au plus trois tours terminés de chaque côté, en nombre égal, sans traverser un autre compactage ni inclure un tour à cheval sur celui-ci. Afficher les bornes, le nombre d’observations et les valeurs manquantes. Séparer consommation attribuable, volume de données, facturation explicite et économies estimées par RTK. Aucune lecture de base RTK ni estimation monétaire.

**Plan et vérification.**

1. Séparer la fiche du tableau comparatif et vérifier le retour à la même session.
2. Relier les éditions aux appels par identifiant, conserver uniquement des métadonnées et isoler chaque fil.
3. Enrichir les marqueurs de compactage, calculer les périodes comparables et relever les coûts sans sommer deux représentations d’une opération.
4. Tester les données absentes, les doublons, les compactages successifs et terminaux, les changements de modèle et les sous-agents sur données fictives. Vérifier les parcours GPUI sous WSLg, les contrôles Rust et la documentation.

### Tâche 10

**Spécification.** La [fiche 10](docs/specs/10-index-local.spec.md) fait de l’import complet la référence. Après redémarrage, l’accueil et les deux bibliothèques doivent restituer les mêmes fils, indicateurs, avertissements et éditions sans lire le contenu des sources inchangées. Seule l’ouverture d’une édition demande son diff. Les journaux, les contenus et les diffs restent hors de l’index, y compris pendant son écriture.

**Plan et vérification.**

1. Redécouvrir le périmètre avant chaque lecture. Comparer les sources locales et leurs métadonnées par bibliothèque, puis restaurer le résultat de la fusion ou reprendre l’import complet. Comparer deux processus sur les fixtures et vérifier les octets lus.
2. Garder la position des événements portant les diffs. Relire l’événement demandé après contrôle de la source. Vérifier les éditions partielles, absentes, inversées, les sous-agents et le remplacement ou la suppression du journal.
3. Raccorder le lecteur asynchrone à la sélection visible, y compris depuis l’accueil. Écarter les réponses tardives. Vérifier l’isolation des imports explicites et l’absence de contenus sensibles sur disque.
4. Mesurer plusieurs paires de démarrages sous WSLg, documenter le comportement et exécuter les contrôles Rust.

**Résultats du 14 décembre 2026.** Chaque série comporte cinq paires de processus sous WSLg, espacés de deux secondes, avec les mêmes [sources fictives](docs/usage.md#vérification). Chaque paire commence avec un index vide. Le tableau donne les médianes et compte uniquement les octets lus dans les journaux.

| Démarrage | Avant import | Import | Jusqu’à l’accueil | Octets lus |
| --- | ---: | ---: | ---: | ---: |
| Avant revue, à froid | 242,5 ms | 114,0 ms | 425,3 ms | 5 654 |
| Avant revue, à chaud | 214,7 ms | 70,5 ms | 375,2 ms | 0 |
| Après correction, à froid | 234,8 ms | 112,7 ms | 423,8 ms | 5 654 |
| Après correction, à chaud | 234,2 ms | 75,0 ms | 398,7 ms | 0 |

Les vingt actualisations ont relu zéro octet. Dans la dernière série, l’accueil est apparu plus vite à chaud dans quatre paires sur cinq. L’ouverture depuis l’accueil a lu 299 octets pour la dernière édition Codex à chaque essai. L’initialisation de GPUI varie aussi entre les lancements. Ces résultats portent sur ce jeu de données uniquement.

### Tâche 11

**Spécification.** La [fiche 11](docs/specs/11-reconstruction-cache.spec.md) exige que les bibliothèques, avertissements et diffs restent ceux de l’import complet pour le périmètre choisi. Un index absent, endommagé ou incompatible doit pouvoir être reconstruit. Un cache indisponible ne doit pas bloquer la lecture. Depuis l’accueil, le vidage doit signaler son résultat et préserver les sources, les préférences et les fichiers étrangers à l’index. Une actualisation antérieure ne doit pas annuler le vidage.

**Plan et vérification.**

1. Comparer les ouvertures de bibliothèques et les diffs à la lecture directe sur les fixtures. Vérifier le format de lecture et l’intégrité avant réutilisation, puis mesurer les lectures après reconstruction dans un nouveau processus.
2. Isoler les erreurs de cache des avertissements d’import. Tester un emplacement indisponible et un périmètre réduit.
3. Borner le vidage aux index et à leurs fichiers temporaires. Vérifier le double vidage, les collisions, les échecs et une actualisation en cours.
4. Raccorder le bouton et son résultat à l’accueil, documenter le parcours, exécuter les contrôles Rust et les essais WSLg isolés, puis relire le commit.

## Démos de la V0

- À la première ouverture de **Démos**, la fenêtre affiche PY-1. On peut sélectionner une démo et un diff. La vue indique que les données en mémoire sont synthétiques et que chaque résultat est simulé.
- Le diff unifié, les trois états et la consigne fictive `AGENTS.md:12` restent visibles ensemble. « Le cœur métier ne doit pas dépendre de l’infrastructure. »
- Chaque démo présente **deux snapshots successifs** du même changement métier. PY-1 et TS-1 introduisent une abstraction du domaine. PY-2 et TS-2 montrent le diff depuis le premier snapshot de leur démo et remplacent cette abstraction par un import direct de l’infrastructure.
- Le modèle Rust indépendant de GPUI relie règles, snapshots, preuves, annotations et contrôles. Une seule vue présente ses décisions. Le diff reste du texte opaque et le langage une métadonnée facultative.

## Cas attendus

| Snapshot | Transmission | Conformité du diff | Contrôle simulé |
| --- | --- | --- | --- |
| PY-1 | Transmise | Conforme | Réussi sur PY-1 |
| PY-2 | Inconnue | Violation | Aucun sur PY-2. Succès antérieur sur PY-1. |
| TS-1 | Inconnue | Conforme | Sauté sur TS-1 |
| TS-2 | Transmise | Violation | Échoué sur TS-2 |

La transmission exige une preuve dans le contexte qui a produit le diff. La conformité reprend l’annotation et la justification du scénario, sans attribuer d’intention à l’agent. Seul un succès pour la règle et le snapshot sélectionnés valide le contrôle. L’historique reste distinct du résultat courant.

## Conception

L’exemple commun est l’enregistrement d’une commande. Le premier diff passe par un dépôt de commandes défini dans le domaine. Le deuxième le remplace par un accès direct à une implémentation SQLite fictive. Aucune base n’est créée.

### Fenêtre unique

L’interface utilise Inter pour la lecture et les contrôles et JetBrains Mono pour le diff. Des séparateurs discrets délimitent la consigne, le diff et les trois réponses. Les signes + et − accompagnent les couleurs des ajouts et suppressions. Les états restent lisibles en toutes lettres.

Exemple de lecture après le passage de PY-1 à PY-2. Les crochets repèrent la sélection. Le diff est abrégé dans ce croquis.

```text
AgentReplay                                         Données synthétiques
Démo   [Python]  TypeScript                          Diff   PY-1  [PY-2]

AGENTS.md:12    Le cœur métier ne doit pas dépendre de l’infrastructure.

Diff unifié · PY-2                      Transmission    Inconnue
                                        Conformité      Violation
- from domain import OrderRepository    Le domaine importe directement
+ from infra import SqliteOrderStore    le stockage SQLite.

                                        Contrôle simulé   Aucun sur PY-2
                                        Historique        Succès simulé sur PY-1
```

### Contrat Rust interne

- `Replay::synthetic()` construit les données en mémoire. `Replay::demos()` expose les démos, leurs libellés, leur langage facultatif et leurs snapshots ordonnés. La vue conserve uniquement la sélection en plus du jeu de données. Le changement de démo ouvre son premier snapshot.
- `Replay::review(snapshot_id)` renvoie un `Review` pour la règle du scénario. Il contient l’identité du snapshot, le diff brut, la source et le texte de la règle, la transmission, la conformité, sa justification, le contrôle courant et l’historique.
- Le modèle relie la preuve à la règle et au contexte de production du snapshot. Il sélectionne le résultat courant par couple règle et snapshot. L’historique provient des snapshots antérieurs de la même démo pour cette règle, indépendamment de l’ordre des clics.
- Sur PY-2, le contrôle courant est absent. Le succès simulé de PY-1 figure dans l’historique même si on ouvre PY-2 plusieurs fois. Revenir à PY-1 ne fait apparaître aucun résultat futur. La vue se limite au rendu des champs fournis.

Le modèle expose les signatures suivantes aux deux agents. Les identifiants passés à `review` proviennent exclusivement de `demos`.

| Accès | Données exposées à la vue |
| --- | --- |
| `Replay::synthetic() -> Self` | Jeu de données en mémoire. |
| `Replay::demos(&self) -> &[Demo]` | Chaque démo expose `label: &'static str`, `language: Option<&'static str>` et `snapshots` ordonnés. Chaque snapshot expose `id: &'static str`. |
| `Replay::review(&self, snapshot_id: &str) -> Review` | Les champs `snapshot_id`, `diff`, `rule_source`, `rule_text` et `justification` sont des `&'static str`. Les autres champs sont `transmission: Transmission`, `compliance: Compliance`, `current: Option<CheckStatus>` et `history: Vec<HistoricalCheck>`. |
| États | `Transmission::{Sent, Unknown}`, `Compliance::{Compliant, Violation}`, `CheckStatus::{Passed, Skipped, Failed}`. Chaque `HistoricalCheck` expose `snapshot_id: &'static str` et `status: CheckStatus`. |

## Exécution depuis Windows

**Codex reste sous Windows.** PowerShell appelle `wsl.exe` pour toutes les commandes Cargo. Ubuntu 24.04 sous WSL 2 compile un exécutable Linux dans le projet existant, sur le disque C. [WSLg](https://learn.microsoft.com/fr-fr/windows/wsl/tutorials/gui-apps) affiche sa fenêtre sur le bureau Windows. La compilation native Windows reste hors périmètre.

**Dépendances actuelles.** Le projet utilise `gpui` et `gpui_platform` en version exacte `0.3.0`, avec [Wayland comme seul backend Linux](https://gpui.rs/docs/platforms/linux/). Les options par défaut sont désactivées et `wayland` est activé sur `gpui_platform`. Les imports JSON utilisent `serde_json` 1.0.

**Version de Rust.** `gpui-macros` 0.3.0 utilise [`str::trim_prefix`](https://doc.rust-lang.org/stable/std/primitive.str.html#method.trim_prefix), stabilisée en Rust 1.100. Le fichier `rust-toolchain.toml` sélectionne Rust 1.100.1 pour AgentReplay.

## Étapes réalisées pour la V0

### 1. Vérifier la compilation et le rendu sous WSLg

Le projet Rust et son fichier de verrouillage ont été initialisés dans le dossier courant. La vérification avec [cargo tree](https://doc.rust-lang.org/cargo/commands/cargo-tree.html) a confirmé que `wayland` est actif et `x11` absent pour `gpui`, `gpui_platform` et `gpui_platform_linux`.

Le premier essai a confirmé la lisibilité du texte accentué dans une fenêtre GPUI sous WSLg.

### 2. Développer le modèle et la vue en parallèle

- **Modèle** — `src/model/` construit les deux démos et calcule les champs de `Review`. Les tests couvrent les quatre cas attendus, une preuve issue d’un autre contexte, un succès pour une autre règle et l’absence de métadonnée de langage. Ils vérifient que l’historique reste identique quel que soit l’ordre des sélections.
- **Interface** — `src/main.rs` ouvre la fenêtre et `src/ui/` affiche les champs fournis par le modèle et gère les sélections. Les décisions métier restent dans le modèle.

### 3. Vérifier la V0 et documenter le lancement

Exécuter ces commandes PowerShell depuis la racine du projet pour reproduire les vérifications sous WSL.

```powershell
wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo tree -e features -i gpui -i gpui_platform -i gpui_platform_linux'
wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo fmt --check && cargo check --locked && cargo test --locked && cargo clippy --locked --all-targets -- -D warnings'
wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo run --locked'
```

| Parcours à vérifier | Résultat attendu |
| --- | --- |
| Lancement sans argument → Accueil | Les lignes Copilot CLI et Codex indiquent la dernière session disponible ou l’état de la lecture. |
| Accueil → Démos → PY-1 | La règle, le diff et les trois états sont visibles ensemble. Les données synthétiques et la simulation sont signalées. |
| PY-1 → PY-2 → PY-2 | Le contrôle courant reste absent. Le succès de PY-1 apparaît une seule fois dans l’historique. |
| PY-2 → PY-1 | Aucun résultat futur ne figure dans l’historique. |
| PY-2 → TypeScript → TS-2 | La démo s’ouvre sur TS-1 avec un contrôle sauté. TS-2 affiche un échec et conserve TS-1 dans l’historique, sans résultat Python. |
| TS-2 → Python | La sélection revient à PY-1. Les trois états correspondent au tableau des cas attendus. |

Le [README](README.md#installing-on-wsl) indique comment installer et lancer l’application sous WSL. Le [guide](docs/usage.md#démos-et-apparence) présente les démos Python et TypeScript. Le bilan distingue les contrôles automatisés, les parcours réellement observés et les vérifications bloquées.

## Premier harness · Copilot CLI

### Spécification

Lire les journaux locaux `events.jsonl` de Copilot CLI et les exports OpenTelemetry en JSONL. L’application ne lance pas Copilot, ne change aucun de ses réglages et n’envoie rien sur le réseau. Les démos restent accessibles dans leur onglet.

- Depuis Windows avec WSL, retrouver les sessions Ubuntu et celles du profil Windows du projet. Permettre aussi de passer explicitement un fichier ou un dossier de sessions et des exports OTel au lancement.
- Présenter les sessions et leurs sources, les modèles, les outils, les skills, les serveurs MCP et les diffs réellement consignés. Distinguer une disponibilité déclarée, un chargement et un appel observé. Signaler les données absentes ou partielles.
- Rapprocher les traces par identifiant de session explicite. Une opération réussie ne valide aucune règle. Aucune annotation, preuve ni donnée de démonstration ne doit se retrouver dans une session importée.
- Lire uniquement les journaux sélectionnés. Ne jamais ouvrir les fichiers ou exécuter les commandes qu’ils mentionnent. Ne pas afficher les prompts, raisonnements, arguments ou résultats bruts. Seuls les diffs attribuables à une édition et les métadonnées utiles font partie de la vue.

### Plan et vérification

1. Isoler la lecture des fichiers et le modèle d’observation de GPUI. Déclarer `serde_json` déjà verrouillé, avec l’accord de l’utilisateur.
2. Normaliser séparément les événements Copilot et les traces OTel. Tester les appels, les diffs, le rattachement aux sessions, les doublons, les traces incomplètes et le traitement des champs absents.
3. Ajouter une vue Copilot CLI avec sélection de session, consultation du contexte et des modifications. Conserver Inter, la palette neutre et les démos. Documenter les sources et les limites.
4. Exécuter les tests, le formatage et Clippy via WSL. Vérifier les journaux locaux par compteurs sans divulguer leur contenu et parcourir des exemples anonymes sous WSLg.

## Deuxième harness · Codex Desktop et Codex CLI

### Spécification

Lire les sessions locales des deux clients dans un onglet Codex. Identifier l’origine par les métadonnées du fil, en distinguant Desktop, CLI et les origines non identifiées. Conserver les démos, l’import Copilot et la lecture seule. Aucune exécution de Codex, ouverture du dépôt, connexion réseau ou lecture de la base de données de Codex.

- Trouver les journaux `rollout-*.jsonl` sous Windows et WSL. Accepter des fichiers et des dossiers explicites avec `--codex`. Si des sources sont indiquées, ne découvrir aucun autre journal automatiquement.
- Lire les métadonnées des modèles et outils et les événements de modification effectivement terminés. Ne conserver ni messages, ni instructions, ni raisonnements, ni commandes, ni résultats bruts. Ne pas attribuer à un fil les opérations d’un autre.
- Restituer les changements consignés et signaler les données manquantes. Ne pas interpréter une demande d’édition comme une preuve de réussite. Conserver la séparation entre observations, conformité et contrôle.
- **Précision de l’utilisateur.** Intégrer les sous-agents à la session en cours d’analyse. Dans l’onglet Sous-agents de la conversation, afficher le nom, le modèle et les éditions de chaque fil enfant. Permettre de consulter séparément son contexte et ses modifications, puis de revenir à la liste. Écarter les fils internes de contrôle et ne rattacher aucun enfant sur la seule base de l’heure ou du nom.

### Plan et vérification

1. Partager le modèle de session, la lecture JSONL bornée et la vue existante. Isoler les deux imports et leurs sélections, y compris lors des chargements asynchrones.
2. Décoder les journaux Desktop et CLI et le flux JSONL de `codex exec --json`. Tester sur des exemples fictifs les variantes de format, les doublons, les liens de fil, les statuts, les données manquantes et l’isolation des sources.
3. Vérifier les compteurs d’import locaux sans divulguer le contenu. Relire le rendu sous WSLg sur des exemples fictifs, documenter le lancement, puis vérifier le formatage, les tests et Clippy via WSL.

## Refonte de l’interface et accueil

### Spécification

Sans argument, l’application ouvre **Accueil** et charge les deux bibliothèques en arrière-plan. Copilot CLI et Codex ont chacun une entrée. Codex regroupe Desktop et CLI. Chaque entrée ouvre la dernière édition de la conversation la plus récemment active, ou son contexte si aucune édition n’est disponible. Une session reprise remonte selon son activité. Un sous-agent ne remplace jamais la conversation principale. Les erreurs et absences de données restent visibles. Un import explicite ouvre l’onglet demandé et limite la lecture aux sources indiquées.

La navigation présente les icônes SVG des deux harness et garde les démos accessibles. L’interface conserve Inter. Les diffs utilisent JetBrains Mono et une présentation commune avec noms des fichiers, compteurs, numéros de ligne, marques + et −, contexte et séparateurs de blocs. Les informations techniques du patch ne doivent pas masquer les changements. Les contrôles et les preuves restent distincts des observations.

Deux réglages indépendants permettent de choisir l’apparence de l’interface et celle du code. L’affichage doit rester lisible dans chaque combinaison, à la taille minimale et au clavier. Les journaux, les réglages des harness et les dépôts restent en lecture seule.

### Plan et vérification

1. Vérifier les horodatages et calculer la dernière activité par bibliothèque. Tester les reprises de session, doublons, fusions et fils enfants.
2. Intégrer la police et les SVG au binaire. Mutualiser les couleurs, la navigation et les contrôles. Construire l’accueil, les états de chargement et l’accès direct aux sessions.
3. Utiliser un lecteur de diff unique dans les imports, les sous-agents et les démos. Préserver les données manquantes, l’indentation, les numéros et la sélection. Vérifier les contrastes et les cas limites par tests.
4. Exécuter le formatage, les tests et Clippy dans WSL. Contrôler sous WSLg la navigation et les thèmes sur des sessions fictives. Mettre à jour le README.

## Journal de travail

- **Cadrage terminé.** Les deux snapshots successifs par démo, la session Windows et les deux dépendances avec Wayland uniquement sont validés. Aucune question de conception ne reste ouverte.
- **Prérequis revérifiés le 14 décembre 2026.** Le sous-agent WSL et le principal ont confirmé la distribution `Ubuntu-24.04`, le dossier du projet, Cargo et rustc 1.95.0. Le principal a vérifié l’empreinte identique de `PLAN.md` des deux côtés, rustfmt, Clippy et le socket `wayland-0`. Le bac à sable a nécessité une autorisation pour appeler `wsl.exe`.
- **Implémentation autorisée le 14 décembre 2026.** Le principal a initialisé le projet Rust dans le dossier courant. Le cache de compilation des essais est dans `~/.cache/agent-replay/target` sous Ubuntu.
- **Premier essai.** Cargo a résolu les dépendances. La compilation de `gpui-macros` a échoué avec Rust 1.95.0 (E0658). Rust 1.100.1 a été installé dans WSL via rustup pour ce projet, avec rustfmt et Clippy.
- **Fenêtre de test validée.** `cargo tree` confirme Wayland sans X11 pour les trois paquets GPUI. Malgré les messages de Mesa à l’initialisation, WSLg a présenté les images et une capture de la fenêtre a confirmé la lisibilité du texte accentué.
- **Assemblage effectué.** Modèle a livré `src/model/` et cinq tests. Interface a assemblé les contributions dans `src/main.rs` et `src/ui/`. Le principal a repris les fichiers pour la finition et les vérifications.
- **Interface simplifiée.** À la demande de l’utilisateur, le principal a intégré Inter, retiré les cartes et les pastilles et rapproché la justification du verdict. Les sélecteurs réutilisent les interactions GPUI. L’ajout de GPUI Kit ne s’est pas avéré nécessaire.
- **Contrôles automatisés réussis.** Formatage, `cargo check`, cinq tests et Clippy avec refus des avertissements ont réussi sous Ubuntu. Les quatre fichiers de diff sont reconnus par `git apply --numstat`. Une vérification en mémoire a confirmé que les suppressions et le contexte de chaque deuxième diff correspondent au premier snapshot.
- **Parcours vérifiés sous WSLg.** Les quatre vues ont été contrôlées par capture à 1 080 × 620. PY-2 affiche un seul succès antérieur après deux sélections et aucun résultat courant. Le retour à PY-1 efface l’historique. Chaque changement de démo ouvre son premier snapshot. La touche Tab déplace le focus et Entrée active la sélection. La fermeture de la fenêtre termine le processus normalement.
- **V0 terminée.** La [commande PowerShell qui réutilise le cache Linux](AGENTS.md#vérifier-depuis-windows) a été testée. Mesa émet des messages EGL et Zink au démarrage sur cette machine. Ils n’ont empêché aucun des parcours vérifiés.

- **Copilot CLI.** L’utilisateur a validé les deux sources en lecture seule et `serde_json` 1.0.157 déjà verrouillé. Modèle a livré le décodage du journal natif et WSL celui des traces OTel. Le principal a repris et intégré les deux lecteurs dans `src/copilot/`, branché les sources et la vue GPUI et assuré la vérification.
- **Décisions d’import.** Avant la refonte de l’accueil, la lecture automatique commençait à l’ouverture de l’onglet. Les options explicites limitent l’import aux fichiers indiqués. Les traces réparties entre plusieurs exports sont regroupées avant le rattachement des opérations. Une trace ambiguë reste sans attribution. Si un journal existe en plusieurs exemplaires, le lecteur retient la liste d’éditions la plus longue pour éviter de les compter deux fois.
- **Vérification locale.** Les essais sous Windows et WSL ont permis de prendre en charge le marqueur interne de Copilot pour les créations et suppressions. Les exemples livrés dans le projet sont fictifs.
- **Parcours WSLg.** Le principal a vérifié l’ouverture d’une session issue des deux sources, les onglets Contexte et Modifications, le passage à l’édition sans diff et le retour, le cas d’une session OpenTelemetry seule, l’actualisation et le retour aux démos. Le contexte de session ne sert jamais de preuve pour un diff précis.
- **Premier harness terminé.** Formatage, compilation, 28 tests et Clippy avec refus des avertissements ont réussi sous WSL. Les journaux natifs ont aussi été vérifiés sur les sessions locales. Aucun export OpenTelemetry réel n’était disponible pour l’essai. Les tests de ce format couvrent les spans JSONL, les lots OTLP JSON, la rotation entre fichiers et les cas de rattachement ambigu sur des données fictives.

- **Codex Desktop et CLI.** Interface et Modèle ont terminé la relecture des vues et du lecteur Copilot. Le principal a regroupé les imports dans `src/imports/`, intégré les deux variantes de Codex et réutilisé les onglets GPUI existants. Les deux bibliothèques et leurs sélections restent indépendantes. Les dépendances sont inchangées.
- **Sous-agents.** L’utilisateur demande une navigation dans la session parente. Le principal conserve cette intégration. Les fils internes de contrôle sont exclus dès la lecture de leurs métadonnées. Le lecteur ne mélange pas les diffs des agents avec ceux du parent.
- **Essai local du 14 décembre 2026.** Le lecteur a identifié les sessions Desktop et leurs sous-agents sans doublon ni avertissement. Les diffs des conversations et des agents étaient lisibles. Aucun journal CLI réel n’était disponible. Les exemples CLI couvrent le journal natif et la sortie JSONL d’une exécution.
- **Vérification WSLg.** Sur les journaux fictifs, la sélection d’un sous-agent ouvre son contexte et ses diffs au sein de la session. Retour à la liste, passage au second diff, actualisation, détour par Copilot et retour à Codex ont été vérifiés. La sortie CLI sans diff présente le nom du fichier et signale le contenu manquant.
- **Intégration terminée.** Sous Ubuntu, le formatage, la compilation, les 38 tests et Clippy avec refus des avertissements ont réussi. L’application a été relancée en mode normal. Les avertissements Mesa déjà observés avec la V0 persistent au démarrage.

- **Refonte de l’interface.** L’utilisateur a choisi les deux groupes de sessions et les thèmes indépendants. Interface a relu la navigation. Modèle a livré le calcul de l’activité et les tests dans `src/imports/`. Le principal a repris ces fichiers, intégré les vues et les ressources et assuré la vérification. Aucune nouvelle dépendance Rust.
- **Accueil.** Le chargement automatique des deux bibliothèques en arrière-plan remplace le chargement à l’ouverture d’un onglet. Le démarrage sur un import explicite reste limité aux sources indiquées. Le classement en UTC tient compte des reprises, des exports OpenTelemetry et de l’activité des sous-agents. L’identifiant départage les dates égales. Un agent orphelin reste consultable dans Codex sans remplacer une conversation sur l’accueil.
- **Apparence.** Les deux thèmes d’interface et les trois thèmes de code sont indépendants. Les noms des deux thèmes sont enregistrés dans le profil WSL à la sélection. Les vérifications utilisent un dossier de configuration isolé. Le diff commun utilise JetBrains Mono sans ligatures, les numéros avant et après le changement et des fonds de ligne sur toute la largeur. Les retours visuels sur les lignes longues ne créent aucune édition.

- **Refonte vérifiée le 14 décembre 2026.** Formatage, compilation, 55 tests et Clippy avec refus des avertissements ont réussi sous WSL. Sous WSLg, le principal a vérifié les six combinaisons de thèmes, leur persistance après relance, le focus avec Tab, la sélection par Entrée et la fermeture du réglage par Échap. Les captures à 820 × 480 et 1 080 × 620 utilisent des journaux fictifs. L’accueil, l’actualisation, la dernière édition, les diffs absents, le passage aux sous-agents et les démos ont été contrôlés. L’application relancée sans argument répond malgré les messages Mesa au démarrage.

- **Plan mis à jour le 14 décembre 2026.** Le principal a consolidé le bilan et ajouté les chantiers du compactage, des statistiques et comparaisons et des animations.
- **Continuité du projet le 14 décembre 2026.** Le principal a créé `AGENTS.md`, ajouté le point de reprise en tête du plan et précisé les critères du futur cache local. Seule la documentation a changé. Le format du cache reste à choisir.
- **Inventaire du 14 décembre 2026.** Après relecture du journal par un sous-agent, le principal a rapproché les cases du bilan et des tâches à faire dans `PLAN.md`. Les lots livrés regroupent plusieurs fonctionnalités. Leur nombre ne permet pas de calculer un pourcentage d’avancement à partir des tâches ouvertes.
- **Ordre proposé le 14 décembre 2026.** Le principal a examiné les structures d’import et consigné une recommandation dans `PLAN.md`. L’inventaire actuel distingue les outils invoqués mais ne compte pas les appels répétés. Le calcul par fil précède donc les comparaisons. Les 17 cases restent ouvertes.

- **Lancement des tâches 1 à 5 le 14 décembre 2026.** Ordre validé par l’utilisateur. Le principal pilote la mesure, le modèle, l’intégration, l’interface et la documentation. Lecture Copilot et Lecture diffs examinent les lecteurs en lecture seule. Aucune dépendance ni modification des sources locales des utilisateurs.
- **Référence avant évolution des lecteurs.** Médianes de trois essais WSLg sur le même jeu de journaux fictifs. Démarrage, 80,2 ms d’import et 433,9 ms jusqu’à la trame suivant le rendu de l’accueil. Actualisation, 60,3 ms et 76,6 ms. Chaque lecture a consommé 5 654 octets. L’import commence au lancement des deux lectures en parallèle. Le délai au démarrage inclut l’initialisation de GPUI. Le cache du système n’est pas purgé.
- **Répartition.** Durée prend `src/imports/time.rs`, Lecture diffs prend `src/imports/diff_stats.rs` et `codex/changes.rs`, Codex prend son lecteur et ses tests. Le principal reste responsable des autres fichiers et de la vérification d’ensemble.
- **Intégration des tâches 2 à 5.** Le principal a repris et intégré les contributions dans `src/imports/`, ajouté la vue dans `src/ui/sessions/statistics.rs` et documenté le parcours dans le README. Les identifiants rapprochent les appels. Si un chevauchement reste incertain, les mesures du journal priment et le total concerné est marqué partiel. Les statistiques sont calculées avant le classement des parents par activité des enfants. La fiche et la comparaison utilisent les mêmes valeurs. Aucun fichier ne reste en cours de modification par les sous-agents.
- **Vérification du 14 décembre 2026.** Formatage, compilation, 70 tests et Clippy sans avertissement validés sous WSL. Sous WSLg, les [sessions fictives](tests/fixtures/statistics) ont permis de vérifier la fiche, le choix de plusieurs sessions, les écarts entre Copilot et Codex, la pagination à 820 × 480, l’actualisation, la navigation dans les sous-agents et le détail des compactages. À 1 080 × 620, Tab, Entrée, Échap et le défilement par pages ont été vérifiés. Les 40 secondes du parent restent distinctes des 11 secondes de son sous-agent. Les contrôles ne portent pas sur des journaux personnels.

- **Mesures après intégration.** Trois lancements enchaînés ont donné une médiane de 72,2 ms pour l’import et 2 159 ms pour l’affichage initial, avec des délais d’affichage de 386 à 2 731 ms. L’actualisation a pris 59,0 ms d’import et 74,5 ms jusqu’au rendu. Les deux pics au démarrage se situent hors de la lecture des journaux. Leur cause exacte reste inconnue.
- **Contre-essai.** Le test distingue désormais le délai avant import. Sur trois lancements espacés de deux secondes, les médianes au démarrage sont de 219,4 ms avant import, 72,4 ms d’import et 408,9 ms jusqu’à l’affichage. À l’actualisation, elles sont de 62,3 ms d’import et 77,9 ms jusqu’à l’affichage. Chaque passage a relu 5 654 octets. Ces petits échantillons ne permettent pas de conclure à un gain de performance. Reprendre le [protocole de mesure](docs/usage.md#vérification) pour le futur cache.

- **Lisibilité des statistiques le 14 décembre 2026.** La fiche actuelle affiche la mention « Référence » même lorsqu’une seule session est visible. Une tâche de présentation a été ajoutée dans `PLAN.md`. L’ordre validé des 17 tâches initiales reste inchangé.

- **Lancement des tâches 5 bis à 9 le 14 décembre 2026.** Le principal tient le modèle, les lecteurs, les vues et la documentation. Lecture Copilot et Codex ont relu les points de rattachement. Durée prend le calcul isolé des périodes dans `src/imports/windows.rs`. Le principal intègre et vérifie l’ensemble.

- **Intégration des tâches 5 bis à 9 le 14 décembre 2026.** Le principal a repris et vérifié le calcul des périodes, intégré les lecteurs dans `src/imports/`, adapté les vues dans `src/ui/sessions.rs` et `src/ui/sessions/statistics/`, ajouté les [journaux fictifs](tests/fixtures/analysis) et actualisé le README. Aucun fichier ne reste délégué. Les quatre indicateurs tiennent sur une ligne à 820 × 480. Les détails chiffrés s’affichent à la demande. Les graphiques n’apportaient pas de série supplémentaire à lire. Aucune dépendance ajoutée.
- **Interprétation.** Chaque édition reprend l’état observé à l’appel ou, à défaut, à sa confirmation. Un compactage délimite les périodes sans prouver de perte de consigne. Les périodes retiennent de un à trois tours terminés de chaque côté et excluent les tours qui chevauchent la limite. Les répétitions portent sur le nom d’outil et les essais s’arrêtent à la première édition confirmée. Un cumul sans point de départ fiable ne donne aucun écart de consommation. Le rapprochement des coûts par identifiant conserve les données complémentaires. Les économies RTK restent séparées de la facturation.
- **Vérification du lot.** Sous WSL, formatage, compilation, 85 tests et Clippy sans avertissement ont réussi. L’essai graphique séparé a relu 5 654 octets à chaque passage. Sur ce seul essai, l’accueil est apparu en 793,5 ms au lancement et en 73,5 ms à l’actualisation. Sous WSLg, les parcours ont couvert la fiche, le contexte d’appel et de confirmation, les coûts, la réduction de 40 % et un compactage terminal sans impact mesurable. À 820 × 480, le premier essai a montré une perte de focus après **Terminer**. Conserver l’identité de l’action a rétabli Échap. Le retour à la même fiche, Tab, Entrée et le défilement des périodes ont été vérifiés sur les données fictives.

- **Première publication du 14 décembre 2026.** Le principal a retiré le chemin du profil Windows et les compteurs d’activité personnelle de ce journal. Le fichier `.gitignore` exclut les artefacts de compilation, les journaux JSONL hors des exemples de test, les fichiers d’environnement locaux et les formats courants de clés privées. Le contrôle avant envoi porte sur le contenu du commit et l’identité de publication.

- **Documentation du 14 décembre 2026.** Les huit rubriques du README ont été relues et ramenées à deux. Les commandes du README et du guide s’exécutent directement sous WSL. L’URL du dépôt a été vérifiée et l’installation des paquets Ubuntu simulée. Un essai avec `cargo install` en profil de développement dans un dossier isolé a permis de vérifier l’aide et le lancement sur les données fictives. L’installation en profil de production sur un système vierge reste à vérifier.

- **Tâche 10 du 14 décembre 2026.** Le principal a tenu le plan et pris en charge les modifications, la confidentialité et l’intégration. Les agents Lecteurs et Navigation ont analysé en lecture seule `src/imports/` et `src/ui/`. L’utilisateur a autorisé la dépendance directe `serde` avec `derive` déjà verrouillée. L’index JSON reprend la bibliothèque après fusion. Chaque emplacement de diff identifie une ligne du journal dans la version indexée. Un changement de source impose une actualisation.
- **Vérifications de la tâche 10.** Les tests comparent deux processus à l’import complet, y compris les fils enfants, les indicateurs et les éditions. Ils couvrent aussi les avertissements, les réponses tardives, les fichiers remplacés ou supprimés, l’import limité après découverte et les marqueurs privés. Les [mesures](#tâche-10) excluent un premier essai dont le répertoire de cache n’était pas accessible. Le formatage, la compilation, les tests et Clippy ont réussi sous WSL.
- **Revue de la tâche 10.** Les agents Standards et Spec ont relu le commit `47c23b8` sans relever d’écart aux consignes ou à la fiche. Les lecteurs conservent leurs traitements distincts des avertissements et de la fin de session. Le principal a reproduit et corrigé une collision entre un journal indiqué explicitement et l’emplacement de l’index. Un test couvre les deux bibliothèques. Le lecteur vérifie également l’identité du fichier ouvert avant de relire l’événement. Aucun fichier ne reste délégué.
- **Introduction du README le 14 décembre 2026.** Le texte présente AgentReplay comme un outil d’analyse multi-harness et de synthèse par session, avec comparaison, consommation de tokens et utilisation des outils, pour aider à optimiser les workflows. Liens et cohérence relus ; aucun test requis pour cette modification documentaire.
- **Traduction du README le 14 décembre 2026.** Le fichier a été traduit en anglais avec une formulation neutre. Les ancres historiques et les destinations des liens vers le guide français ont été conservées. Aucun test requis pour cette modification documentaire.

- **Publication de la tâche 10 le 14 décembre 2026.** Après l’envoi des deux commits, la vérification distante a confirmé que `origin/main` pointe sur `fd13eea`. GitHub CLI a fermé l’issue #1 et confirmé son état `COMPLETED`. Les notes locales de ce journal restent hors de l’envoi.

- **Planification du 14 décembre 2026.** Ajout de la [fiche 18](docs/specs/18-binaires-natifs.spec.md) et de son entrée dans le [sommaire](docs/specs/README.md). L’ordre des tâches 1 à 17 reste inchangé. La demande porte sur la distribution des binaires. Aucune compilation ni publication sur GitHub.

- **Tâche 19, cadrage du 14 décembre 2026.** L’agent principal a rédigé la [fiche 19](docs/specs/19-statistiques-et-sessions.spec.md), mis à jour le sommaire et préparé deux variantes de la fiche de statistiques. L’agent Mesures a vérifié les indicateurs existants en lecture seule. La recherche porte sur le titre affiché. Dans la liste, l’identifiant devient secondaire et disparaît pour les sessions sans modification. Les métadonnées de titre disponibles restent à vérifier par source.
- **Vérifications de la tâche 19.** Sur données fictives, les deux variantes affichent les quatre indicateurs principaux à 820 × 480. Les essais de la maquette couvrent la recherche sans accents ni distinction de casse, le masquage de l’identifiant, les valeurs précises à la souris et au clavier, la comparaison et la présence simulée de RTK. Les liens locaux du plan, du sommaire et de la fiche ont été vérifiés. Aucun changement Rust ni essai de l’application pour cette tâche.
- **Choix du 14 décembre 2026.** L’utilisateur a retenu **Synthèse** avec une couleur facultative par indicateur. L’agent principal a actualisé la fiche 19 et la maquette. Les essais sur données fictives ont confirmé le départ neutre, les choix indépendants à la souris et au clavier, le retour au neutre et la comparaison en thèmes clair et sombre. Le lecteur de diff conserve son propre thème. Les contrôles portent sur la maquette et les liens locaux. L’implémentation dans l’application reste à faire.

- **Tâche 11 du 14 décembre 2026.** L’agent principal tient le plan et prend en charge les modifications dans `src/imports/`, `src/ui/` et la documentation. Les agents Imports et Navigation ont repéré en lecture seule les essais de redémarrage, la lecture différée et les points de lancement des actualisations. Le contenu de la fiche locale correspond à celui de GitHub.
- **Décisions de la tâche 11.** Le format du lecteur et une somme de contrôle protègent chaque bibliothèque. Les anciens index sont reconstruits. L’écriture reste temporaire jusqu’à la synchronisation et au renommage. L’accueil attend les deux imports avant de vider le cache. Un verrou sur le dossier évite une publication concurrente par une autre instance. Un conflit signale un échec et permet de réessayer. Le vidage cible les deux noms d’index et leurs temporaires, sans suppression récursive. Les collisions avec une source et les liens symboliques sont refusés.
- **Vérifications de la tâche 11.** Les tests ont reproduit la réutilisation d’un format incompatible et d’un index lisible mais incomplet. Après correction, chaque reconstruction est suivie d’un redémarrage sans lecture des journaux. Les essais couvrent les avertissements, les diffs, le périmètre explicite, les échecs de sauvegarde et le double vidage. Après un échec intermittent en parallèle, la libération explicite du verrou a permis trois passages consécutifs du module. Les contrôles Rust ont réussi sous WSL. Les [essais WSLg](docs/usage.md#vérification) ont vérifié l’ouverture d’un diff après vidage pendant l’actualisation. Une instrumentation temporaire à 820 × 480 a vérifié le succès en thème clair et l’échec en thème sombre, sur des données fictives. Les actions ont été déclenchées par le banc d’essai, sans saisie manuelle au clavier.

- **Revue de la tâche 11.** Les agents Standards et Spec ont relu `45be380` en lecture seule. Le principal a séparé le déroulement des scénarios WSLg du rendu et vérifié le conflit entre instances. Le vidage échoue sans rien retirer quand une autre instance détient le verrou, puis réussit après libération. La restauration compare bien les chemins, les types et les métadonnées des sources avant réutilisation. Un test supplémentaire a reproduit la création d’un index à l’emplacement d’un journal déclaré mais absent. Les chemins de l’index et du temporaire sont désormais protégés dans ce cas. Aucun fichier ne reste délégué.
- **Contrôles après revue.** Les 98 tests et les deux essais graphiques ont réussi. L’accueil a lu 5 654 octets à froid et zéro à chaud. Le diff Codex a lu 299 octets après vidage. Les avertissements Mesa n’ont pas interrompu les essais. Les liens ajoutés sont valides. Une ancre préexistante du guide vers l’installation dans le README reste à corriger hors de cette tâche.

- **Publication de la tâche 11 le 14 décembre 2026.** Les commits `45be380` et `c3a1b75` ont été poussés sur `main`. Après vérification de la branche distante à `c3a1b75`, l’agent principal a fermé l’issue #2 et vérifié son état `completed` sur GitHub. L’issue #3 est ouverte et prête à être traitée. Son implémentation reste à faire.

- **Cadrage des tâches 20 à 22 du 14 décembre 2026.** Le principal tient le plan, rédige les fiches et le sommaire, crée les issues et adapte la consigne de publication du dépôt. Les agents Détection et Préférences ont vérifié en lecture seule la découverte des journaux, les arguments de lancement et les réglages existants. Prévoir une fiche commune à Claude Code et Antigravity, une pour la première configuration et la détection des installations, puis une pour l’onglet Paramètres. Vérifier les liens et la correspondance des critères avec GitHub.

- **Fiches et issues créées.** Les issues #9, #10 et #11 reprennent chacune les sept critères de leur fiche. Le parcours prévu distingue une installation de la présence de journaux et respecte les lancements limités à des sources explicites. Le premier lancement et les paramètres partageront les mêmes favoris. L’ordre validé reste inchangé. Le principal a vérifié les 75 liens et ancres locaux des six fichiers modifiés et comparé les trois issues aux fiches. Aucun changement de code ni essai Rust pour ce cadrage.
- **Consigne du dépôt.** À la demande de l’utilisateur, les commits et les push ordinaires liés au travail demandé dans AgentReplay ne nécessitent plus de confirmation supplémentaire. Les protections concernant les commandes destructives, le force-push et la mise en production restent en vigueur.

## Tâches à faire

L’application lit les sources locales de Copilot CLI, Codex Desktop et Codex CLI. Elle n’ouvre aucun dépôt, n’analyse aucun code et n’exécute aucun contrôle. La collecte active de traces et le stockage en base restent hors périmètre.

### Impact du compactage sur le contexte et l’efficacité du modèle

- [x] Repérer chaque compactage signalé dans le journal. Le situer dans la session et indiquer le modèle et le fil concernés. Traiter séparément les compactages successifs et ceux des sous-agents.
- [x] Afficher le volume de contexte avant et après chaque compactage, en tokens et en pourcentage de réduction lorsque les deux mesures sont disponibles. Indiquer quelles consignes ou informations ont été perdues uniquement si les traces permettent de le vérifier.
- [x] Comparer des périodes de même durée ou de même nombre de tours avant et après le compactage. Afficher les variations observables de temps, de tokens consommés, d’appels répétés et de tentatives nécessaires pour aboutir à une édition réussie. Préciser la période et le nombre d’observations.

**Critère de validation.** Une réduction de 40 % du nombre de tokens ne suffit pas à conclure que le modèle a perdu 40 % de ses informations ou de son efficacité. Distinguer les pertes attestées, les variations observées et les effets impossibles à évaluer. Afficher « Impact indéterminé » si le journal s’arrête au compactage ou si les données manquent.

### Statistiques et comparaison de sessions

- [x] Ajouter une vue **Statistiques** à la session analysée. Présenter, selon les données disponibles, la durée observée, les modèles, les tours, les tokens en entrée et en sortie, les appels d’outils, les erreurs, les compactages, les fichiers modifiés et les lignes ajoutées ou supprimées.
- [x] Distinguer les statistiques du fil principal et de ses sous-agents. Identifier les totaux partiels et éviter de compter deux fois une opération présente dans le journal et dans un export OpenTelemetry.
- [x] Depuis une session de référence, sélectionner une ou plusieurs autres sessions Copilot CLI ou Codex. Afficher les valeurs côte à côte, les écarts et les différences de modèle, de harness et de périmètre qui influencent la comparaison.
- [x] Simplifier la vue **Statistiques**. À l’ouverture, afficher uniquement les statistiques de la session sélectionnée et mettre en avant les indicateurs essentiels. Utiliser des graphiques GPUI Kit uniquement lorsqu’ils facilitent la lecture, en gardant les valeurs et leurs unités accessibles. Afficher le tableau comparatif et les écarts seulement après une action sur **Comparer** et la sélection d’au moins une autre session.
- [ ] **[19. Lire les statistiques et retrouver une session par son titre](docs/specs/19-statistiques-et-sessions.spec.md)** — Adopter **Synthèse** avec des indicateurs neutres par défaut et une couleur au choix pour chacun. Abréger les tokens et les durées, montrer les valeurs exactes au survol et au clavier, et conditionner les économies RTK à sa détection. Rechercher une session par nom. Afficher le titre en premier et l’identifiant en plus petit uniquement si des fichiers ont été modifiés.

**Critère de lisibilité.** À 820 × 480, la durée, la consommation de tokens et les erreurs se repèrent dès l’ouverture de la fiche. La mention « Référence », les colonnes de comparaison et les écarts sont absents. Quitter la comparaison ramène à cette fiche sans changer de session.

**Critère de comparaison.** Les chiffres de la session de référence restent identiques entre sa fiche et la comparaison. Une mesure absente est indiquée comme indisponible. Les écarts ne sont calculés qu’entre mesures comparables et aucun pourcentage n’est calculé sur une référence nulle.

### Animations fluides dans toute l’application

- [ ] Prévoir un retour visuel discret pour chaque interaction à la souris et au clavier, du survol et de la prise de focus jusqu’au clic, à la sélection et au défilement.
- [ ] Harmoniser les transitions entre pages, onglets, sessions, sous-agents et diffs, ainsi que l’actualisation, l’ouverture et la fermeture des réglages et les changements de thème. S’appuyer sur le [guide des animations de GPUI Kit](https://gpui-kit.com/docs/animation/).
- [ ] Respecter la préférence de réduction des animations. Garder les sélections et le focus immédiatement visibles et préserver la lisibilité du code pendant les transitions.

**Critère de validation.** Sous WSLg, enchaîner rapidement les interactions sur un long diff, à la souris puis au clavier. La dernière action prend effet immédiatement, sans saut de défilement, perte de focus ni animation en attente. Le même parcours fonctionne avec les animations désactivées.

### Cache local des sessions

**Objectif.** Accélérer l’affichage de l’accueil et l’actualisation des bibliothèques Copilot CLI et Codex. L’[index local](docs/usage.md#index-local) se réutilise par bibliothèque entière. Le cache de compilation Cargo et les préférences d’apparence en sont indépendants.

- [x] Mesurer sur un même jeu de journaux fictifs le délai d’affichage des dernières sessions, le temps total d’import et le volume relu au démarrage et lors d’**Actualiser**.
- [x] Réutiliser entre deux lancements un index local des sessions inchangées. Limiter les données persistées aux métadonnées nécessaires et charger les diffs à la demande depuis les sources. Exclure les prompts, raisonnements, commandes, sorties brutes et contenus de fichiers.
- [ ] Détecter les nouveaux journaux, les ajouts en fin de fichier, les rotations, remplacements, troncatures et suppressions. Recalculer les sessions et rattachements concernés, y compris les sous-agents et les traces OpenTelemetry réparties sur plusieurs exports. Préserver le périmètre des imports explicites.
- [x] Invalider les entrées si le format de lecture change. Reconstruire un cache absent ou corrompu et permettre de le vider sans toucher aux journaux ni aux préférences. Si le cache est inaccessible, conserver la lecture directe.

**Critère de validation.** Comparer un import à froid et un second lancement sur les mêmes données. Le second affiche l’accueil plus vite sans relire le contenu des journaux inchangés. Après ajout, modification ou suppression d’une source, vérifier que les sessions, leur ordre, les sous-agents, les compteurs et les diffs correspondent à un import complet. Un import explicite ne doit jamais faire réapparaître une session hors de son périmètre.

### Autres tâches déjà prévues

- [x] Préciser le contexte observable pour chaque modification, au-delà des informations disponibles pour le fil entier.
- [x] Repérer les coûts des skills, des compactages et des sorties d’outils. Distinguer les économies estimées par RTK des tokens facturés.
- [ ] Aider à traduire les règles d’`AGENTS.md` en tests, lint, analyse statique ou CI adaptés au dépôt. Intégrer les résultats existants via des adaptateurs.
- [ ] Comparer trois exécutions avec la même tâche, le même modèle et la même révision initiale. Utiliser la consigne seule, la même consigne avec un test, puis une consigne courte avec le même test.

### Exécutables Windows et Linux

- [ ] **[18. Lancer AgentReplay sans compiler sous Windows et Linux](docs/specs/18-binaires-natifs.spec.md)** — Fournir `agent-replay.exe` pour Windows sans WSL et `agent-replay` pour Linux. Documenter le lancement direct de chaque binaire.

**Critère de validation.** Sur chaque système, lancer deux fois la même version hors du dépôt, sans Rust ni Cargo, et ouvrir un diff fictif sans déclencher de compilation.

### Harness et configuration

- [ ] **[20. Lire les sessions de Claude Code et de Google Antigravity](docs/specs/20-claude-code-antigravity.spec.md)** ([#9](https://github.com/anthonyroll/agent-replay/issues/9)) — Ajouter deux bibliothèques et intégrer les fils, les éditions, les statistiques et la comparaison dans les parcours existants.
- [ ] **[21. Configurer AgentReplay au premier lancement et détecter les harness installés](docs/specs/21-premier-lancement.spec.md)** ([#10](https://github.com/anthonyroll/agent-replay/issues/10)) — Proposer un choix manuel des favoris, une détection locale avec sélection modifiable et la possibilité de passer cette étape.
- [ ] **[22. Regrouper les réglages de l’application dans un onglet Paramètres](docs/specs/22-parametres.spec.md)** ([#11](https://github.com/anthonyroll/agent-replay/issues/11)) — Réunir les harness, les sources, l’apparence, l’accessibilité et la gestion du cache. Reprendre les choix du premier lancement.

**Critère de validation.** Sur un profil fictif, détecter les installations, corriger la sélection, ouvrir une session puis modifier les favoris depuis les paramètres. Vérifier leur persistance après redémarrage et l’isolation d’un import explicite. Les tâches 20 et 21 peuvent avancer séparément. La tâche 22 réutilise le vidage de la tâche 11 et la configuration de la tâche 21.

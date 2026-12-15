# AgentReplay

AgentReplay permet de parcourir les sessions locales de Copilot CLI, de Codex, de Claude Code et d’Antigravity, de lire leurs diffs et de comparer leurs statistiques. Deux démos illustrent trois questions indépendantes. La consigne a-t-elle été transmise au modèle ? Le changement la respecte-t-il ? Un contrôle a-t-il réussi pour ce snapshot précis ?

## Reprise de session

**15 décembre 2026 — [Tâche 20](docs/specs/20-claude-code-antigravity.spec.md) intégrée à `main` par la [PR #14](https://github.com/anthonyroll/agent-replay/pull/14).** Les quatre bibliothèques participent à l’accueil, à l’actualisation, à la comparaison et au vidage. Les options [`--claude` et `--antigravity`](docs/usage.md#choisir-les-journaux-à-ouvrir) limitent la lecture aux sources indiquées. La détection des installations est indépendante des journaux. Les favoris restent dans la tâche 21.

**15 décembre 2026.** La migration vers GPUI Kit 1.0.0 est validée sous WSLg. La revue a couvert l’accueil, les bibliothèques, le lecteur de diff, les statistiques, les démos et l’apparence. Lancer `.\scripts\check.ps1 -E2e` pour vérifier rapidement les [parcours au clavier et à la souris](src/ui/sessions/interaction.rs) sur données fictives, sans capture. Les [contrôles Windows](scripts/check.ps1) les incluent et ajoutent les essais WSLg avec `-Ui`. Les [fiches produit](docs/specs/README.md) et le journal restent consultables à la demande.

**Tâches 13 et 13.1 — [PR #15](https://github.com/anthonyroll/agent-replay/pull/15).** Dans **Modifications**, ouvrir **Règles** avec un document d’instructions et un [rapport JSONL facultatif](docs/usage.md#règles-et-contrôles). Les preuves restent hors du cache. [Issue #4](https://github.com/anthonyroll/agent-replay/issues/4).

**Détection des consignes.** Au clic sur une session Codex ou Copilot CLI, lire au plus un fichier de consignes dans son dossier de lancement. Dans [Modifications → Règles](docs/usage.md#règles-et-contrôles), les autres chemins attendent un choix explicite. La détection locale ne prouve pas la transmission. [Issue #13](https://github.com/anthonyroll/agent-replay/issues/13).

**Tâche 14 — Comparaison de trois exécutions.** Dans **Statistiques**, ajoutez deux fils à la comparaison, puis ouvrez le [protocole A/B/C](docs/usage.md#protocole-abc). Le rapport local déclare les conditions. La règle ouverte fournit les contrôles par snapshot. [Issue #5](https://github.com/anthonyroll/agent-replay/issues/5).

**Prochaine étape.** [Tâche 15 — Respecter la préférence de réduction des animations](docs/specs/15-reduction-animations.spec.md) ([issue #6](https://github.com/anthonyroll/agent-replay/issues/6)).

**Suite du plan.** Il reste sept tâches à réaliser, dont trois dans l’ordre validé. Les tâches 18, 19, 21 et 22 restent sans priorité fixée. Pour la [tâche 19](docs/specs/19-statistiques-et-sessions.spec.md), conserver **Synthèse** et les indicateurs neutres avec couleur facultative. Vérifier les métadonnées de titre par source avant l’implémentation.

## État au 15 décembre 2026

**11 lots livrés**

- [x] **V0** — Application native Rust et GPUI sous WSLg, deux démos et quatre snapshots avec contrôles simulés.
- [x] **Copilot CLI** — Lecture locale des journaux `events.jsonl` et des exports OpenTelemetry, rapprochement des sources, contexte et modifications.
- [x] **Codex Desktop et CLI** — Bibliothèque commune, origine du fil et navigation dans les sous-agents depuis leur conversation parente.
- [x] **Claude Code et Antigravity** — Journaux JSONL, éditions confirmées, sous-agents et statistiques par fil.
- [x] **Accueil et navigation** — Dernière session de chaque groupe selon son activité, actualisation des quatre bibliothèques et icônes des harness.
- [x] **Apparence et diffs** — Inter pour l’interface, JetBrains Mono pour le code, thèmes indépendants et persistants, numéros de ligne, compteurs et retours visuels.
- [x] **Mesures et statistiques** — Essai reproductible du chargement, statistiques par fil, repérage des compactages et [comparaison de sessions](docs/usage.md#statistiques-et-comparaison).
- [x] **Analyse du fil** — Fiche individuelle, contexte par édition, [réduction et activité autour des compactages](docs/usage.md#compactages) et [coûts observés](docs/usage.md#coûts-observés).
- [x] **Index local** — Réutilisation des journaux inchangés, actualisation des sessions, lecture des diffs à la demande, reconstruction automatique et [vidage du cache](docs/usage.md#index-local).
- [x] **Règles et contrôles** — [Revue locale par édition](docs/usage.md#règles-et-contrôles), propositions, preuves de transmission, annotations du diff et historique par fil.
- [x] **Protocole A/B/C** — [Comparaison de trois exécutions](docs/usage.md#protocole-abc), conditions de départ et contrôles du snapshot retenu.

La vérification couvre le formatage, la compilation, les tests Rust, les parcours E2E et Clippy. Les deux essais graphiques s’exécutent séparément avec `-Ui`. Le [journal de travail](#journal-de-travail) détaille les essais sous WSLg et leurs limites.

**7 [tâches à faire](#tâches-à-faire)**

| Chantier | Tâches | Travail restant |
| --- | ---: | --- |
| [Statistiques et sessions](#statistiques-et-comparaison-de-sessions) | 1 | Mettre en place la synthèse avec couleurs facultatives, détecter RTK et retrouver une session par son titre. |
| [Animations](#animations-fluides-dans-toute-lapplication) | 3 | Couvrir les interactions, harmoniser les transitions et respecter la préférence de réduction des animations. |
| [Distribution](#exécutables-windows-et-linux) | 1 | Fournir deux exécutables natifs prêts à lancer. |
| [Harness et configuration](#harness-et-configuration) | 2 | Configurer les favoris au premier lancement et regrouper les réglages. |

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

### Tâche 10

**Résultats du 14 décembre 2026.** Chaque série comporte cinq paires de processus sous WSLg, espacés de deux secondes, avec les mêmes [sources fictives](docs/usage.md#vérification). Chaque paire commence avec un index vide. Le tableau donne les médianes et compte uniquement les octets lus dans les journaux.

| Démarrage | Avant import | Import | Jusqu’à l’accueil | Octets lus |
| --- | ---: | ---: | ---: | ---: |
| Avant revue, à froid | 242,5 ms | 114,0 ms | 425,3 ms | 5 654 |
| Avant revue, à chaud | 214,7 ms | 70,5 ms | 375,2 ms | 0 |
| Après correction, à froid | 234,8 ms | 112,7 ms | 423,8 ms | 5 654 |
| Après correction, à chaud | 234,2 ms | 75,0 ms | 398,7 ms | 0 |

Les vingt actualisations ont relu zéro octet. Dans la dernière série, l’accueil est apparu plus vite à chaud dans quatre paires sur cinq. L’ouverture depuis l’accueil a lu 299 octets pour la dernière édition Codex à chaque essai. L’initialisation de GPUI varie aussi entre les lancements. Ces résultats portent sur ce jeu de données uniquement.

## Journal de travail

### 15 décembre 2026 — Intégration de la tâche 20 dans la PR #15

Après la vérification déléguée des imports, l’agent principal a intégré `main` (`419deb4`) en conservant la détection des installations et celle des consignes. Un nouveau parcours GPUI a reproduit une erreur d’attribution quand deux bibliothèques partagent les mêmes identifiants de fil et d’édition. La revue distingue désormais les preuves de Claude Code et d’Antigravity de celles de Codex. Pour ces deux nouvelles bibliothèques, le choix du fichier de consignes reste manuel.

**Vérifications.** Le formatage, la compilation, les 132 tests dont 20 parcours GPUI, Clippy et les deux essais WSLg séparés ont réussi sur données fictives. Les diagnostics Mesa n’ont pas interrompu les essais. Aucun journal personnel ni capture.

### 15 décembre 2026 — Sous-tâche 13.1, détection des consignes

Les deux lectures déléguées ont identifié les points d’ouverture du détail et l’absence de dossier de lancement dans l’index. L’agent principal a intégré la détection et les tests de la [sous-issue #13](https://github.com/anthonyroll/agent-replay/issues/13), rattachée à l’[issue #4](https://github.com/anthonyroll/agent-replay/issues/4).

**Décision.** Au clic, lire un seul fichier de consignes dans le dossier de lancement de la session. Privilégier `AGENTS.md`, puis `CLAUDE.md` pour Copilot si le premier est absent. Proposer les autres chemins sans lire leur contenu. Conserver le Markdown et réserver JSONL aux rapports choisis explicitement.

**Vérifications.** Les trois nouveaux parcours GPUI sur profils fictifs couvrent le choix au clavier et à la souris, les références circulaires, la séparation des preuves, le cache, les chemins interdits et les résultats tardifs. Le formatage, la compilation, les tests, Clippy et les deux essais WSLg passent. Aucun journal personnel ni capture.

**Revue du commit `843efa9`.** Après les deux revues, l’agent principal a corrigé la lecture des journaux dont l’en-tête suit un événement et empêché la réutilisation d’un même rapport de preuves pour deux documents pendant la revue d’un fil. Hors du [périmètre autorisé](docs/usage.md#règles-et-contrôles), conserver la sélection manuelle. Aucune publication demandée.

### 15 décembre 2026 — Tâche 14, comparaison de trois exécutions

**Objectif et décisions.** Après deux lectures déléguées sur la navigation et la revue, l’agent principal a intégré le protocole à la comparaison libre. Le [rapport fictif](tests/fixtures/triplet/conditions.jsonl) attribue les rôles par source, fil et parent. Les mesures couvrent le fil entier. Un modèle unique doit pouvoir lui être attribué. Les conditions et les contrôles restent hors de l’index.

**Vérifications.** À 820 × 480, les parcours GPUI couvrent les bases A puis B, les écarts de +6 s et −9 s, les conditions absentes ou incompatibles, les mesures partielles, l’historique des contrôles et la disparition d’un fil. L’actualisation revient à la fiche de départ si le triplet perd un candidat.

**Revue de la tâche 14.** Les variantes et les états du test fourni ont une représentation commune au calcul et à l’affichage. Seul le contrôle de même identifiant sur le snapshot choisi renseigne le résultat du test. La revue peut retrouver une édition omise si une seule correspondance est attestée. Un rapport illisible retire les écarts précédents.

### 15 décembre 2026 — Tâche 13, revue des règles

**Objectif et plan.** Pour l’édition sélectionnée, proposer un critère à partir d’un `AGENTS.md` choisi explicitement, puis séparer transmission, conformité et résultats par contrôle. Vérifier la revue rendue depuis des fichiers fictifs, la navigation dans les éditions et les quatre snapshots de démo. Terminer par les contrôles Rust et WSLg sans capture et la revue du diff.

**Responsabilités et décisions.** Les lectures déléguées ont vérifié les identifiants des imports et les parcours GPUI. Le principal a intégré le lecteur local, le rapprochement, la vue et les tests. Le rapport associe explicitement un snapshot à un identifiant d’édition unique dans un fil. Un appel réussi ne prouve ni l’envoi de la règle ni le respect de celle-ci. Les [exemples fictifs](tests/fixtures/review) couvrent les doublons, les conflits, les sous-agents et les propositions sans résultat.

**Après revue.** Le formulaire **Proposer…** permet de choisir la méthode et de préciser le contrôle sans rédiger de rapport. La saisie et le JSONL partagent les mêmes validations. Le lecteur rapproche les règles au même endroit et décode chaque ligne du rapport séparément. Un octet invalide ne masque plus les autres résultats.

**Vérifications.** Sur une copie limitée à la tâche 13, le formatage, la compilation, les 118 tests dont 13 parcours GPUI, Clippy et les deux essais WSLg séparés ont réussi. Les avertissements Mesa n’ont pas interrompu les essais. Aucun journal personnel ni capture. La prochaine étape est la tâche 14.

### 15 décembre 2026 — Import de Claude Code et d’Antigravity

Les quatre onglets conservent leur nom accessible. Un logo grisé permet de consulter des journaux sans installation détectée. Les tests sur données fictives couvrent la navigation au clavier et à la souris à 820 × 480, l’ouverture des diffs, les copies, le périmètre d’import et la restauration sans relecture des journaux. Les [limites des formats](docs/usage.md#claude-code-et-antigravity) sont documentées.

Après revue, le contrôle Windows avec `-Ui` sur la tâche isolée valide le formatage, la compilation, Clippy, 121 tests et deux essais WSLg. Sur ces quatre bibliothèques fictives, **Actualiser** a relu zéro octet. La revue a notamment couvert les compteurs de cache de Claude Code et la copie d’un transcript Antigravity hors de son dossier de conversation.

### 15 décembre 2026 — Tâche 12, actualisation des sessions

**Objectif et plan.** Comparer chaque actualisation à un import complet sur des copies temporaires des mêmes journaux fictifs. Mesurer les lectures avant l’ouverture des diffs, puis vérifier leur contenu. Traiter les changements Codex, les copies et les rotations Copilot, puis la sélection et la comparaison dans GPUI. Terminer par les contrôles des tâches 10 à 12 sous WSLg, sans capture.

**Responsabilités.** L’agent principal tient ce journal et prend en charge les tests, les modifications et l’intégration. Les deux lectures déléguées portent sur les fusions et la navigation. La fiche locale et l’issue #3 concordent.

**Décisions.** L’index de format 2 conserve les contributions avant fusion. Une taille croissante ne garantit pas la continuité du journal, donc toute modification déclenche sa relecture complète. Les exports OpenTelemetry forment un groupe car ils partagent les rattachements et les avertissements. La sélection suit l’identifiant d’appel dans le fil. Une édition disparue ramène le lecteur au contexte.

**Vérifications.** Les tests ont reproduit une relecture du journal indépendant, y compris en présence d’une source illisible, et la perte de sélection après insertion d’une édition du même fichier. Les comparaisons couvrent aussi la reconstruction, la ligne en deux écritures, les copies, les sous-agents, les rotations et le périmètre explicite. Les 110 tests, dont cinq parcours GPUI, le formatage, la compilation, Clippy et les liens passent. Les deux essais WSLg ont réussi malgré les avertissements Mesa/EGL. Le démarrage a lu 5 654 octets, l’actualisation sans changement zéro et l’ouverture du diff Codex 299.

**Revue de la tâche 12.** Les deux relectures de la conformité au projet et à la fiche n’ont relevé aucun écart sur `fad54cb`. L’agent principal a prolongé les essais. L’absence confirmée d’un export est vérifiée à chaque découverte, ce qui évite de relire les autres exports tant qu’il manque. Dès son retour, le groupe est recalculé. Un sixième parcours GPUI distingue deux éditions du même fichier sans identifiant d’appel grâce à une empreinte, sans conserver le diff. Après correction, les 111 tests et les deux essais WSLg passent. Aucun fichier ne reste délégué.

### 15 décembre 2026 — Vérification sans captures

**Objectif.** Sur les journaux fictifs, vérifier par clics et au clavier les parcours de la revue GPUI Kit aux deux tailles de fenêtre. Les tests doivent échouer si l’action attendue ne se produit pas et donner un résultat texte court, sans produire ni charger d’image.

**Plan et responsabilités.** Les deux revues en lecture seule portent sur les interactions et sur les consignes de vérification. L’intégration prend en charge les tests, les consignes et les contrôles Windows. D’abord rétablir la compilation du lecteur instrumenté, puis remplacer le scénario de captures par des assertions sur l’interface et exécuter les contrôles avec `-Ui`. Conserver les mesures WSLg séparées.

**Résultat.** Les parcours passent avec `-E2e` et font partie de la suite courante. Ils vérifient la navigation, le focus, les sous-agents, la comparaison, les éditions avec et sans diff, les choix de thèmes et les démos. Le scénario qui écrivait 18 images a été retiré. Les assertions portent sur l’état des commandes et les zones visibles. Elles ne mesurent pas la fidélité visuelle des polices ou des couleurs. Les deux essais WSLg sont passés malgré les avertissements Mesa/EGL.

### 15 décembre 2026 — Revue GPUI Kit

**Périmètre.** Ouvrir un fil depuis l’accueil ou une bibliothèque, lire ses éditions, comparer les statistiques et parcourir les démos au clavier comme à la souris. Conserver les états de lecture, les thèmes indépendants et les limites de l’aperçu. Journaux fictifs uniquement pour les essais, sans modification de l’index ni des règles d’import.

**Plan et responsabilités.** La revue des bibliothèques et celle des données ont relevé les identités positionnelles, les listes construites en entier et le travail répété au rendu. Le responsable de l’intégration vérifie GPUI Kit avec Rust et WSLg, adapte la fenêtre, les commandes, les listes et les thèmes, puis contrôle les parcours. La revue des données a pris en charge le lecteur de diff. La migration des dépendances graphiques est autorisée si elle est compatible.

**Critères.** La fenêtre conserve l’état de navigation et chaque bibliothèque sa sélection. Les boutons et onglets exposent leur état, Tab et les flèches permettent le parcours, Échap rend le focus. Le chargement dépend de la sélection. Vérifier les thèmes, le redimensionnement et les erreurs avec les tests et `scripts/check.ps1 -Ui`.

**Décisions.** Les dépendances directes passent aux versions stables GPUI Kit 1.0.0, Serde 1.0.230 et serde_json 1.0.157. La fonctionnalité `gpui-pre` de GPUI Kit utilise GPUI 0.3.0 sous Wayland avec la chaîne Rust du projet. Les listes de sessions, de sous-agents et de fils à comparer ne construisent que les lignes visibles. Les identifiants des fils servent à restaurer la sélection après actualisation. Le lecteur analyse le diff en arrière-plan, conserve les numéros et les limites de l’aperçu et réutilise les retours à la ligne tant que la largeur en colonnes reste la même.

**Vérification.** Le pilote GPUI Kit a confirmé sous WSLg le changement indépendant des deux thèmes, le maintien de la comparaison après Ctrl+R et le retour du focus au clavier. Sur les exemples fictifs, la dernière édition Copilot indique l’absence de diff et la précédente affiche bien son contenu. Les tests couvrent aussi le chargement d’une bibliothèque vide et la position du curseur après réordonnancement des listes secondaires.

### 14 décembre 2026 — Historique des travaux

- **Cadrage terminé.** Les deux snapshots successifs par démo, la session Windows et les deux dépendances avec Wayland uniquement sont validés. Aucune question de conception ne reste ouverte.
- **Prérequis revérifiés le 14 décembre 2026.** Le sous-agent WSL et le principal ont confirmé la distribution `Ubuntu-24.04`, le dossier du projet, Cargo et rustc 1.95.0. Le principal a vérifié l’empreinte identique de `PLAN.md` des deux côtés, rustfmt, Clippy et le socket `wayland-0`. Le bac à sable a nécessité une autorisation pour appeler `wsl.exe`.
- **Implémentation autorisée le 14 décembre 2026.** Le principal a initialisé le projet Rust dans le dossier courant. Le cache de compilation des essais est dans `~/.cache/agent-replay/target` sous Ubuntu.
- **Premier essai.** Cargo a résolu les dépendances. La compilation de `gpui-macros` a échoué avec Rust 1.95.0 (E0658). Rust 1.100.1 a été installé dans WSL via rustup pour ce projet, avec rustfmt et Clippy.
- **Fenêtre de test validée.** `cargo tree` confirme Wayland sans X11 pour les trois paquets GPUI. Malgré les messages de Mesa à l’initialisation, WSLg a présenté les images et une capture de la fenêtre a confirmé la lisibilité du texte accentué.
- **Assemblage effectué.** Modèle a livré `src/model/` et cinq tests. Interface a assemblé les contributions dans `src/main.rs` et `src/ui/`. Le principal a repris les fichiers pour la finition et les vérifications.
- **Interface simplifiée.** À la demande de l’utilisateur, le principal a intégré Inter, retiré les cartes et les pastilles et rapproché la justification du verdict. Les sélecteurs réutilisent les interactions GPUI. L’ajout de GPUI Kit ne s’est pas avéré nécessaire.
- **Contrôles automatisés réussis.** Formatage, `cargo check`, cinq tests et Clippy avec refus des avertissements ont réussi sous Ubuntu. Les quatre fichiers de diff sont reconnus par `git apply --numstat`. Une vérification en mémoire a confirmé que les suppressions et le contexte de chaque deuxième diff correspondent au premier snapshot.
- **Parcours vérifiés sous WSLg.** Les quatre vues ont été contrôlées par capture à 1 080 × 620. PY-2 affiche un seul succès antérieur après deux sélections et aucun résultat courant. Le retour à PY-1 efface l’historique. Chaque changement de démo ouvre son premier snapshot. La touche Tab déplace le focus et Entrée active la sélection. La fermeture de la fenêtre termine le processus normalement.
- **V0 terminée.** La [commande PowerShell qui réutilise le cache Linux](scripts/check.ps1) a été testée. Mesa émet des messages EGL et Zink au démarrage sur cette machine. Ils n’ont empêché aucun des parcours vérifiés.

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
- **Audit des consignes du 14 décembre 2026.** Le principal a tenu le journal et préparé les contrôles avec une relecture de l’inventaire par un agent distinct. Protocole `0cf3b11f8d7a` établi avant les essais sur le rattachement des sous-agents Codex. Trois essais par contexte, huit points de tests et deux de revue anonyme. Le texte plus long devait gagner deux points de médiane. Les trois médianes sont nulles avec sept échecs de compilation. On conserve les trois consignes minimales. Cet essai ne mesure pas l’utilité des fiches pour leurs propres tâches.
- **Vérifications.** Les tests de rattachement rejettent les deux solutions compilables en cas de parent ambigu ou de chaîne orpheline. Sur le code du projet, 99 tests Rust, les deux essais WSLg isolés, le formatage, la compilation, Clippy et les liens locaux passent. Les avertissements Mesa persistent sans bloquer les essais. Aucun blocage pour la tâche 12.

## Tâches à faire

Les [fiches](docs/specs/README.md) portent les critères d’acceptation. La collecte active des traces et le stockage en base restent hors périmètre.

### Cache local des sessions

- [x] [12. Actualiser les sessions quand les sources changent](docs/specs/12-changements-sources.spec.md) ([#3](https://github.com/anthonyroll/agent-replay/issues/3))

Les [tests comparatifs](src/imports/restart.rs) couvrent l’[index initial](docs/specs/10-index-local.spec.md), la [reconstruction](docs/specs/11-reconstruction-cache.spec.md) et l’actualisation sur les mêmes journaux fictifs.

### Autres tâches déjà prévues

- [x] [13. Relier une règle à un contrôle et à son résultat sur le bon snapshot](docs/specs/13-regles-et-controles.spec.md) ([#4](https://github.com/anthonyroll/agent-replay/issues/4))
  - [x] [13.1 Détecter les consignes à l’ouverture du détail d’une session](https://github.com/anthonyroll/agent-replay/issues/13)
- [x] [14. Comparer trois exécutions d’une tâche à conditions identiques](docs/specs/14-trois-executions.spec.md) ([#5](https://github.com/anthonyroll/agent-replay/issues/5))

### Animations fluides dans toute l’application

- [ ] [15. Respecter la préférence de réduction des animations](docs/specs/15-reduction-animations.spec.md) ([#6](https://github.com/anthonyroll/agent-replay/issues/6))
- [ ] [16. Rendre les interactions visibles à la souris et au clavier](docs/specs/16-retours-interaction.spec.md) ([#7](https://github.com/anthonyroll/agent-replay/issues/7))
- [ ] [17. Harmoniser les transitions sans interrompre la navigation](docs/specs/17-transitions.spec.md) ([#8](https://github.com/anthonyroll/agent-replay/issues/8))

### Exécutables Windows et Linux

- [ ] [18. Lancer AgentReplay sans compiler sous Windows et Linux](docs/specs/18-binaires-natifs.spec.md)

### Statistiques et comparaison de sessions

- [ ] [19. Lire les statistiques et retrouver une session par son titre](docs/specs/19-statistiques-et-sessions.spec.md)

À 820 × 480, vérifier que les chiffres de la fiche restent identiques en comparaison et que le retour préserve la session sélectionnée.

### Harness et configuration

- [x] [20. Lire les sessions de Claude Code et de Google Antigravity](docs/specs/20-claude-code-antigravity.spec.md) ([#9](https://github.com/anthonyroll/agent-replay/issues/9))
- [ ] [21. Configurer AgentReplay au premier lancement et détecter les harness installés](docs/specs/21-premier-lancement.spec.md) ([#10](https://github.com/anthonyroll/agent-replay/issues/10))
- [ ] [22. Regrouper les réglages de l’application dans un onglet Paramètres](docs/specs/22-parametres.spec.md) ([#11](https://github.com/anthonyroll/agent-replay/issues/11))

Sur un profil fictif, détecter les installations, choisir les favoris puis les modifier dans Paramètres. Vérifier la persistance après redémarrage et l’isolation d’un import explicite.

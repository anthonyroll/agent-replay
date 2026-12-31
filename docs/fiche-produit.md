# AgentReplay — Fiche produit

Document de référence à consulter à la demande. Mise à jour du 31 décembre 2026.

Branche `main` · `66f029a` du 17 décembre 2026 · Version déclarée dans Cargo **0.1.0**

## En bref

AgentReplay est une application de bureau qui permet aux développeurs de comprendre pourquoi une session de programmation assistée par IA a consommé autant de contexte, de temps ou d’appels d’outils. Elle relit localement les traces de **Codex Desktop et CLI, Copilot CLI, Claude Code et Google Antigravity**. Elle relie une demande à ce que les agents ont fait, aux fichiers modifiés et aux preuves disponibles au même instant.

Le but est d’améliorer le *harness*, c’est-à-dire l’environnement qui fournit au modèle ses consignes, ses outils et son contexte. Le développeur repère un problème, vérifie les événements, décide d’un changement puis compare les résultats dans des conditions comparables. L’application fonctionne hors ligne, sans compte ni collecte obligatoire. Elle ne modifie pas la configuration des harness et n’exécute jamais le contenu d’un journal.

**Où reprendre le développement ?** La recherche, la timeline, les sous-agents, l’audit des règles, l’optimisation et la comparaison avant/après sont intégrés à `main`. La prochaine fiche à traiter est **[32 · Hooks facultatifs][s32]**. Le suivi en direct, l’IA locale et les binaires Windows/Linux prêts à lancer restent à faire.

---

## 1. Le problème et la promesse

Un développeur demande une petite modification. La session dure deux heures, l’agent relit les mêmes fichiers et le contexte est compacté deux fois. Le compteur final de tokens laisse trois questions ouvertes.

- **Où le contexte a-t-il été consommé ?** Retrouver la sortie d’outil, le chargement ou le sous-agent qui précède le pic, puis voir quelle part du volume est documentée.
- **Qu’est-ce qui a été vérifié ?** Revenir au diff, lire la consigne concernée et vérifier à quelle version du travail se rapporte le dernier test réussi.
- **Quel changement vaut la peine d’être conservé ?** Examiner les résultats après avoir raccourci une consigne, ajouté un contrôle ou limité le chargement d’une extension.

**Objectif d’usage issu de [PRODUCT.md][product]** — Sur une longue session fictive déjà chargée, retrouver un compactage, nommer la plus forte contribution connue et dire si l’on peut prouver la perte d’une consigne, le tout en **moins de 30 secondes**. Ce temps de compréhension humaine reste à valider.

**Public principal.** Développeurs qui utilisent plusieurs agents, des consignes de dépôt, des skills, des serveurs MCP et des hooks. Un utilisateur occasionnel doit aussi pouvoir enquêter après une session sans préparer son projet.

**Fil conducteur.** La revue aide à déterminer quelles consignes longues ou répétitives pourraient devenir des tests, des règles de lint ou des contrôles de CI. Par exemple, une règle d’architecture peut interdire au domaine d’importer un module d’infrastructure. Un contrôle statique peut vérifier cette dépendance sur chaque révision. Le produit aide à formuler un critère observable et à évaluer le changement. La décision et sa mise en œuvre appartiennent au développeur.

## 2. Une enquête de bout en bout

Exemple fictif inspiré des jeux de démonstration du dépôt. Les chiffres illustrent des cas distincts et ne représentent aucun gain mesuré sur un projet réel.

| Étape | Action dans l’application | Conclusion possible |
| --- | --- | --- |
| Retrouver | Filtrer **Projets** par date et harness. Avec **Ctrl+K**, chercher le fichier modifié ou inclure les journaux pour retrouver une erreur. | Identifier le bon fil, même si deux sessions ont le même titre. |
| Situer | Ouvrir **Synthèse**, rejoindre le prochain compactage avec **M**, puis ouvrir **Répartition** avec **I**. | Sur 100 000 tokens de capacité, 85 000 sont occupés. Les catégories expliquent 60 000 tokens. Il reste 25 000 non attribués et 15 000 disponibles. |
| Examiner | Remonter à l’événement source, puis ouvrir **Modifications → Règles** sur l’édition suivante. | Un ajout de dépendance mérite vérification. La réussite du contrôle sur la version précédente ne valide pas cette édition. |
| Décider | Dans **Optimisation**, déplier une extension puis ses sessions. | Deux chargements distincts de 300 tokens sans appel, avec une couverture suffisante, donnent une borne de 600 tokens potentiellement évitables. |
| Mesurer | Après un changement volontaire, créer un repère dans **Statistiques → Comparer… → Avant/après**. | Les médianes de contexte initial passent de 10 000 à 6 000 tokens dans le scénario de test. L’écart de −40 % ne suffit pas à en attribuer la cause. |

## 3. Ce que la branche principale permet déjà

Dans cette fiche, **intégré** signifie que le comportement est présent dans le code de `main`. La distribution d’un binaire, la réussite de la CI et la validation par des utilisateurs sont des questions distinctes.

### Retrouver une session

| Bibliothèque | Sources et particularités | Limite à connaître |
| --- | --- | --- |
| Codex | Desktop et CLI regroupés. Journaux actifs et archivés, exports `codex exec --json`, titres du profil et liens parent-enfant. | Un fichier isolé ne donne pas accès à l’index de titres du profil. |
| Copilot CLI | `events.jsonl` et exports OpenTelemetry facultatifs. Les identifiants rapprochent les opérations communes. | Sans identifiant fiable, le lecteur signale une couverture partielle et évite de compter deux fois une opération. |
| Claude Code | Journaux JSONL de projet, sous-agents et correctifs structurés quand ils existent. | Les compteurs de cache peuvent être exclus du total. Les écarts de tokens avec les autres harness sont alors trompeurs. |
| Google Antigravity | Application, CLI et IDE via `transcript.jsonl`. Les titres peuvent provenir des bases locales de l’installation détectée. | Certaines versions produisent peu de traces lisibles. Tokens partiels et diff soumis à une preuve d’édition. |

L’accueil donne accès à la dernière session de chaque bibliothèque. Sous WSL, la détection distingue installation, journaux et provenance Windows ou Linux. Le regroupement par projet utilise les racines documentées, rapproche les worktrees Codex et Claude Code quand le lien est suffisamment clair et permet une correction manuelle locale.

**Ctrl+K** recherche d’abord dans les métadonnées et les règles déjà ouvertes du fil courant. **Inclure les journaux** étend explicitement la recherche aux conversations, commandes et erreurs. **Ctrl+R** actualise les sources. Ce rafraîchissement est manuel.

### Relire le travail des agents

- **Synthèse** affiche cinq repères pour le fil ouvert — durée active, tokens consommés, pic de contexte, compactages et erreurs. Le mode détaillé ajoute les pistes, mesures et sources. Les thèmes du code et de l’interface se règlent séparément.
- **Timeline et historique** synchronisent demandes, actions, réponses attestées, erreurs, outils, skills, MCP et éditions. On peut zoomer, comparer deux périodes du même fil, ouvrir un diff et revenir à la sélection. **T** alterne temps réel et temps actif.
- La vue **Sous-agents** associe un arbre de délégation à des pistes parallèles. Trois agents actifs pendant les mêmes dix minutes représentent dix minutes pour la session et trente minutes cumulées. Leurs éditions restent attribuées à leur auteur.
- **Contexte** distingue l’occupation de la fenêtre à un instant donné, la consommation cumulée et les contributions documentées. Un compactage ou changement de modèle interrompt la courbe jusqu’au prochain relevé. Une baisse ne révèle pas le texte perdu.
- Le lecteur distingue les volumes de texte, les tokens mesurés et les estimations. Une estimation RTK requiert une valeur dans la trace et un exécutable repéré localement. AgentReplay ne lance pas RTK. Les coûts déjà compris dans un total ne s’ajoutent pas à celui-ci.

### Vérifier une règle sur la bonne modification

Depuis un diff, la revue sépare cinq questions. Une réponse positive à l’une ne permet pas de déduire les autres.

| Question | Ce qui fait foi |
| --- | --- |
| La règle existe-t-elle ? | Une ligne du document ouvert, par exemple `AGENTS.md` ou `CLAUDE.md`. Le fichier actuel peut différer de sa version historique. |
| L’agent l’a-t-il reçue ? | Une preuve de transmission liée au contexte qui a produit l’édition. |
| S’applique-t-elle ici ? | La portée de la règle et les faits visibles dans le diff. Les conditions non vérifiables restent à apprécier. |
| Le diff est-il conforme ? | Une annotation justifiée. Un indice automatique appelle une revue. Seules les violations justifiées alimentent les récidives. |
| Un contrôle a-t-il été exécuté ? | Un résultat explicite pour la règle, le fil et le *snapshot*, l’état précis du travail examiné. Un résultat antérieur reste historique. |

Un clic sur une session Codex ou Copilot CLI peut ouvrir un document local autorisé. La sélection est manuelle pour Claude Code et Antigravity. La revue repère notamment certains ajouts de dépendances, interdictions de modifier un fichier, contradictions et procédures répétées. **Proposer…** décrit un test, lint, contrôle statique ou de CI. Un rapport JSONL peut fournir les preuves. AgentReplay n’exécute aucun contrôle.

### Repérer une optimisation et la mettre à l’épreuve

**Optimisation** relit à la demande les sessions filtrées par projet, harness et période. Pour un outil, serveur MCP, skill, hook ou agent, elle distingue annonce, chargement, appel et résultat. Une annonce seule ne suffit pas à établir l’absence d’appel. Les fréquences excluent les sessions où l’usage est indéterminé. Un outil de secours rarement sollicité peut rester indispensable.

Les détecteurs locaux issus du travail sur l’issue #24 repèrent les délais dépassés sur code structuré, les refus bloquants et les réussites reliées à une tentative de la même opération dans le même échange et le même fil. Un motif devient récurrent dès **deux sessions distinctes**. Chaque constat renvoie à ses preuves. L’étude de NVIDIA AutoFA a inspiré ces critères. Aucun service AutoFA ni modèle distant n’est requis.

| Comparaison | Quand l’utiliser | Condition d’interprétation |
| --- | --- | --- |
| Libre | Situer plusieurs fils par rapport au premier. | Les écarts exigent une définition compatible et des mesures complètes. |
| Avant/après | Évaluer une modification de configuration sur plusieurs sessions. | Même projet, harness, modèle et type de fil. Examiner médianes, effectifs, exclusions, valeurs individuelles et autres changements connus. |
| A/B/C en mode détaillé | Tester si une consigne peut être raccourcie après ajout d’un test. | A = consigne de référence seule. B = même consigne avec test. C = consigne courte avec le même test. Le rapport documente la tâche, la révision initiale, le modèle et les variantes. |

En avant/après, un repère peut être saisi à la main. Le suivi d’un fichier désigné compare ses empreintes au démarrage ou à l’actualisation. Si la date exacte manque, les sessions de l’intervalle incertain restent à part. Les mesures actuelles couvrent **contexte initial, compactages et répétitions d’outils**. Le champ des corrections documentées reste inconnu en attendant la fiche 32. Une base nulle interdit un pourcentage.

## 4. Point de reprise et feuille de route

**Écart documentaire au 31 décembre.** [PLAN.md][plan] et le [sommaire des specs][specs] placent encore la fiche 31 en tête. Pourtant, #25 est fermée, la PR #57 a été fusionnée et le [calcul des périodes][periods] est présent. La PR #56 sur l’optimisation a été fusionnée juste après. Reclasser la fiche 31 dans la documentation du dépôt éviterait de reprendre ce travail à tort.

Le dépôt contient **27 fichiers de spécification** numérotés de 10 à 36. La sous-tâche 13.1 partage la fiche 13. Les **10 issues ouvertes** ci-dessous suivent l’ordre du sommaire corrigé de la fiche 31. Les numéros de fiche et d’issue sont différents.

| Fiche | Issue | Résultat attendu | Prérequis indiqués |
| --- | --- | --- | --- |
| [32 · Hooks][s32] | #26 | Repérer des corrections potentielles, rejoindre les faits et permettre à l’utilisateur de confirmer ou écarter chaque signal. | 27, 30 |
| [33 · Suivi direct][s33] | #27 | Suivre une session active en mode détaillé, préserver le zoom et arrêter toute lecture périodique à la suspension. | 12, 19, 25, 26 |
| [34 · Navigation][s34] | #28 | Barre rétractable mémorisée, nouveautés non lues, épingles et trois points d’attention au maximum. | 19, 27, 28, 30 |
| [15 · Mouvement][s15] | #6 | Respecter la réduction des animations sans perdre les repères visuels. | Aucun |
| [16 · Interactions][s16] | #7 | Différencier survol, focus clavier et sélection active. | 15 |
| [21 · Premier lancement][s21] | #10 | Choisir les harness favoris, accepter la détection, restaurer une configuration ou passer cette étape. | 20 |
| [22 · Paramètres][s22] | #11 | Regrouper sources, apparence, accessibilité et données locales. Rendre les préférences autorisées transférables. | 11, 21 |
| [17 · Transitions][s17] | #8 | Préserver la sélection et répondre immédiatement à la dernière action pendant une transition. | 16 |
| [18 · Distribution][s18] | #29 | Livrer des exécutables Windows et Linux sans compilation par l’utilisateur. Vérifier les accès spécifiques à Unix. | Aucun |
| [36 · IA locale][s36] | #54 | Extraire les obligations, exceptions et citations en français et en anglais, avec un modèle facultatif sur CPU. | 22, 29, 35 |

### Reprise conseillée · Fiche 32

**Pourquoi commencer ici ?** La comparaison sait déjà afficher les corrections documentées, mais la quatrième valeur est toujours absente dans [`periods.rs`][periods]. C’est la dépendance qui manque pour examiner si une baisse de contexte s’accompagne de davantage de reprises humaines. Les fiches 32 et 33 peuvent avancer indépendamment.

**Première étape proposée.** Sur deux projets fictifs, activer un seul hook pour un couple projet/harness. Simuler une modification annulée, un doublon et une période sans collecte. Vérifier qu’un seul repère rejoint la bonne édition, que la qualification humaine reste séparée et que l’autre projet demeure intact. Conserver « inconnu » pour la période non couverte.

**Limites à préserver.** Installation manuelle et révocable. Le hook ne dépose que les métadonnées nécessaires, sans prompt, commande, code ni sortie brute. Il n’attend jamais AgentReplay. Mesurer son surcoût avec l’application ouverte puis fermée. Activer le direct ou le mode détaillé ne doit pas activer les hooks.

**IA locale.** La PR #55 ajoute uniquement la spécification. Celle-ci propose d’évaluer Qwen3.5-2B en GGUF Q4_K_M face aux variantes 0.8B et 4B. Le choix du modèle et du moteur reste ouvert. Comparer les erreurs de citation, la qualité par langue, la mémoire et la latence CPU avant toute décision. Téléchargement volontaire des poids, analyse hors ligne et revue classique toujours disponible.

## 5. Repères techniques pour contribuer

**Architecture.** Un exécutable Rust, édition 2024, avec [chaîne d’outils 1.100.1][rust] et [GPUI Kit 1.0.0][cargo]. Le lecteur adapte les traces des quatre harness au modèle commun. L’interface demande les détails quand l’utilisateur les ouvre. Les index de sessions sont sérialisés en JSON. SQLite intervient notamment pour lire les titres locaux d’Antigravity.

| Besoin | Point d’entrée dans le code examiné |
| --- | --- |
| Démarrage, options et sources autorisées | [`main.rs`][main] · [`imports/sources.rs`][sources] |
| Cache, invalidation et relecture | [`imports/index.rs`][index] · [décision de confidentialité][adr] |
| Session, activité, contexte et événements | [modèle][model] · [activité][activity] · [contexte][context] · [timeline][timeline] |
| Revue des consignes et preuves | [rapports et règles][local] · [indices du diff][audit] |
| Détection d’échecs et de chargements évitables | [agrégation][optimization] · [signaux][signals] · [cas de test][optTests] |
| Comparaison et repères | [historique][changes] · [périodes][periods] · [interface][changesUi] · [A/B/C][protocol] |
| Parcours au clavier et à la souris | [scénarios GPUI][interactions] · [charte graphique][design] |

### Confidentialité et intégrité des données

- **Journaux** — entrées locales non fiables, en lecture seule. Ne jamais exécuter leur contenu ni ouvrir un chemin sur la seule foi d’un message. Un import explicite limite les quatre bibliothèques, la recherche et les actualisations.
- **Index reconstructible** — par défaut dans `~/.cache/agent-replay/`. Il conserve notamment chemins, titres explicites, identifiants, compteurs et repères d’édition. Ces métadonnées peuvent être sensibles. Prompts, raisonnements, commandes, sorties brutes, contenus de fichiers et diffs en sont exclus.
- **État de travail** — `projects.json` garde les corrections de rattachement. `changes.json` garde les chemins suivis, empreintes et repères. `appearance.json` conserve les choix d’apparence. Vider le cache conserve les journaux et ces choix locaux.
- **Import incrémental** — un journal modifié est relu en entier. Les journaux inchangés sont réutilisés. Les exports OpenTelemetry sont rapprochés en groupe. Si une source change avant l’ouverture du diff, afficher son indisponibilité évite une attribution erronée.
- **Mesures** — distinguer zéro observé, valeur inconnue, couverture partielle et estimation. Éviter les doubles comptes entre sources et entre parent et enfant. Aucun score de productivité, aucune désactivation automatique d’outil.

### Démonstration reproductible

Le [README][readme] documente Ubuntu 24.04 sous WSL 2 avec WSLg. Après installation des prérequis, depuis la racine du dépôt, ces commandes utilisent les sources fictives fournies.

```bash
cargo install --path . --locked
agent-replay --copilot tests/fixtures/context/events.jsonl
```

Pour une autre démonstration, lancer séparément `agent-replay --copilot tests/fixtures/audit` ou `agent-replay --codex tests/fixtures/triplet`. Le [guide d’utilisation][usage] précise les rapports à ouvrir. Un lancement sans argument recherche les journaux locaux disponibles.

### Qualité et performance

| Critère produit | Dernière référence utile dans le plan |
| --- | --- |
| Accueil utilisable en moins d’une seconde à chaud, en médiane | Le 16 décembre sous WSLg, deux séries après intégration de l’historique donnent 1 012 ms puis 493 ms. La cible reste à stabiliser. |
| Aucune relecture des journaux inchangés | Sur ces données fictives, zéro octet relu à chaud et lors de l’actualisation. L’ouverture du diff Codex lit ensuite 299 octets. |
| Grandes sessions interactives | Sur 60 000 événements fictifs, première trame à 37,4 ms et chargement à 1 223 ms après revue. Surveiller aussi le zoom, le déplacement et la mémoire. |
| Repos sans activité périodique | Dans la synthèse instrumentée, zéro rendu, import ou octet relu pendant cinq secondes après stabilisation. |

Ces [mesures historiques][plan] concernent leurs jeux d’essai et leurs révisions. Elles ne valident ni la performance du dernier commit ni l’objectif humain de 30 secondes.

## 6. Maintenir cette fiche

**Usage conseillé.** Pour une discussion de conception, transmettre le bloc « En bref » et la section concernée. Pour une évolution, joindre cette fiche et la spec ciblée. Le code et les PR fusionnées établissent ce qui est intégré. Les specs décrivent ce qui est attendu. [PRODUCT.md][product], [DESIGN.md][design] et [GLOSSARY.md][glossary] donnent les arbitrages, la charte et le vocabulaire.

### Mise à jour

À chaque révision de la fiche, comparer le commit indiqué en tête avec `main` et vérifier les changements dans les PR fusionnées, les issues, les specs et le code. Actualiser le résumé, les limites, la feuille de route et la prochaine tâche. Ajouter au journal la date, la révision examinée et les décisions qui changent le produit.

### Journal de la fiche

| Date | Référence | Évolution | À reprendre |
| --- | --- | --- | --- |
| 31/12/2026 | `66f029a` | Première consolidation. Recherche #52, revue #53, comparaison #57 et optimisation #56 intégrées. IA locale au stade de la spec. | Reclasser la fiche 31 dans le plan et traiter #26. |

**Périmètre de la vérification.** Cette synthèse s’appuie sur les arbitrages consignés dans la vision produit, les 27 spécifications, le guide, l’historique GitHub et une lecture ciblée du code et des scénarios de test. L’état décrit correspond à la révision indiquée en tête. Les liens relatifs suivent la branche consultée.

[s32]: specs/32-hooks.spec.md
[product]: ../PRODUCT.md
[plan]: ../PLAN.md
[specs]: specs/README.md
[periods]: ../src/ui/sessions/statistics/periods.rs
[s33]: specs/33-suivi-direct.spec.md
[s34]: specs/34-navigation.spec.md
[s15]: specs/15-reduction-animations.spec.md
[s16]: specs/16-retours-interaction.spec.md
[s21]: specs/21-premier-lancement.spec.md
[s22]: specs/22-parametres.spec.md
[s17]: specs/17-transitions.spec.md
[s18]: specs/18-binaires-natifs.spec.md
[s36]: specs/36-ia-locale-regles.spec.md
[rust]: ../rust-toolchain.toml
[cargo]: ../Cargo.toml
[main]: ../src/main.rs
[sources]: ../src/imports/sources.rs
[index]: ../src/imports/index.rs
[adr]: adr/0001-index-sans-contenu.md
[model]: ../src/model/mod.rs
[activity]: ../src/imports/activity.rs
[context]: ../src/imports/activity/context.rs
[timeline]: ../src/ui/sessions/timeline.rs
[local]: ../src/model/local.rs
[audit]: ../src/model/local/audit.rs
[optimization]: ../src/imports/activity/optimization.rs
[signals]: ../src/imports/activity/optimization/signals.rs
[optTests]: ../src/imports/activity/optimization/tests.rs
[changes]: ../src/model/local/changes.rs
[changesUi]: ../src/ui/sessions/statistics/changes.rs
[protocol]: ../src/model/local/protocol.rs
[interactions]: ../src/ui/sessions/interaction.rs
[design]: ../DESIGN.md
[readme]: ../README.md
[usage]: usage.md
[glossary]: ../GLOSSARY.md

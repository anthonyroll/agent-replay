# AgentReplay

[Vision produit](PRODUCT.md) · [Charte graphique](DESIGN.md) · [Ordre des travaux](#ordre-validé) · [Fiches et dépendances](docs/specs/README.md) · [Journal](#journal-de-travail)

## Reprise de session

**16 décembre 2026. Prochaine tâche · [28. Rechercher dans les sessions avec Ctrl+K](docs/specs/28-recherche.spec.md) ([#22](https://github.com/anthonyroll/agent-replay/issues/22)).** Ensuite, [29. Examiner les consignes et les écarts observés](docs/specs/29-audit-regles.spec.md).

**Historique des échanges.** La [tâche 35](docs/specs/35-historique-session.spec.md) ([#40](https://github.com/anthonyroll/agent-replay/issues/40)) partage le curseur de la timeline. Pour rejoindre un résultat de recherche, ouvrir le bon fil, attendre la trace correspondante, puis cibler l’événement avec son identité dans cette trace. Conserver les extraits en mémoire et respecter le fuseau local. Voir le [guide](docs/usage.md).

**Point de départ.** La [tâche 27](docs/specs/27-projets.spec.md) ([#21](https://github.com/anthonyroll/agent-replay/issues/21)) réunit les quatre bibliothèques dans [Projets](docs/usage.md#projets). L’index local au format 8 conserve les racines déclarées avant fusion et impose une relecture des titres à la mise à niveau. Les corrections restent dans `projects.json`, hors index et hors export. Préserver les filtres et la position lors des retours de recherche. L’optimisation aura sa propre vue avec la tâche 30.

**Titres des sessions.** La fiche conserve le titre de la session ouverte quand un filtre masque sa ligne. Garder ce comportement avec la recherche et distinguer les homonymes par leur identité de fil.

**Contraintes continues.** Conserver les fichiers texte en LF sous Windows et WSL conformément à [`.gitattributes`](.gitattributes). Respecter la [performance et la confidentialité](PRODUCT.md#performance-et-vérification) dès le premier lot. Tester sur journaux fictifs hors ligne. Réserver les essais locaux aux diagnostics ciblés et aux comportements propres à WSLg. Par défaut, transmettre le lien de la PR et terminer sans attendre la CI, conformément aux [consignes de vérification](AGENTS.md). Compte rendu textuel, sans capture.

## Tâches à faire

### Ordre validé

Les dix chantiers regroupent 20 fiches, dont **13 restent à réaliser**. Les tâches 24, 25, 26, 19, 23, 27 et 35 sont livrées. Reprendre au rang 5, à la tâche **28**, puis lire les fiches de gauche à droite. Les numéros restent stables. Les [prérequis](docs/specs/README.md) indiquent ce qui doit déjà fonctionner. Une option peut rejoindre Paramètres après la livraison de son accès contextuel.

| Rang | Chantier | Fiches | Résultat attendu |
| ---: | --- | --- | --- |
| 1 | Timeline interactive | [24](docs/specs/24-timeline.spec.md) | Parcourir une longue session en temps actif, examiner un événement et comparer deux périodes. |
| 2 | Contexte | [25](docs/specs/25-contexte.spec.md) | Partir d’un compactage, remonter aux contributions connues et vérifier ce qui est mesurable. |
| 3 | Sous-agents | [26](docs/specs/26-sous-agents.spec.md) | Relier arbre et pistes parallèles en séparant compteurs propres et cumulés. |
| 4 | Synthèse et statistiques | [19](docs/specs/19-statistiques-et-sessions.spec.md) | Ouvrir la session sur cinq indicateurs et rendre les mesures détaillées accessibles à la demande. |
| 5 | Projets, historique et recherche | [23](docs/specs/23-sources-wsl-windows.spec.md) → [27](docs/specs/27-projets.spec.md) → [35](docs/specs/35-historique-session.spec.md) → **[28](docs/specs/28-recherche.spec.md)** | Distinguer Windows et WSL, filtrer les projets, suivre les échanges sous la timeline, puis rejoindre un résultat avec Ctrl+K. |
| 6 | Consignes | [29](docs/specs/29-audit-regles.spec.md) | Revenir d’un écart potentiel aux preuves du bon fil, sans confondre transmission et conformité. |
| 7 | Optimisation | [30](docs/specs/30-optimisation.spec.md) → [31](docs/specs/31-avant-apres.spec.md) | Examiner l’utilité des extensions et mesurer les changements sur des groupes comparables. |
| 8 | Suivi optionnel | [32](docs/specs/32-hooks.spec.md) → [33](docs/specs/33-suivi-direct.spec.md) | Activer individuellement les hooks ou suivre une session ouverte. Les deux restent éteints par défaut. |
| 9 | Expérience utilisateur | [34](docs/specs/34-navigation.spec.md) → [15](docs/specs/15-reduction-animations.spec.md) → [16](docs/specs/16-retours-interaction.spec.md) → [21](docs/specs/21-premier-lancement.spec.md) → [22](docs/specs/22-parametres.spec.md) → [17](docs/specs/17-transitions.spec.md) | Finaliser accueil et barre latérale, réduction des animations, interactions, premier lancement et préférences. Vérifier les transitions sur toutes les vues. |
| 10 | Distribution | [18](docs/specs/18-binaires-natifs.spec.md) | Valider les exécutables natifs Windows et Linux sur profils vierges et avec index. |

### Décisions de séquencement

- Les tâches 24 à 26 utilisent l’index existant et relisent les sources à la demande. Mesurer le démarrage avant et après chaque évolution des imports. Réserver la collecte supplémentaire au choix de l’utilisateur.
- La tâche 19 introduit le choix simple ou détaillé avant la centralisation des réglages. La barre latérale reste minimale dans les deux modes. L’affichage simplifié de la fenêtre est une préférence indépendante.
- La tâche 23 partage la détection avec le premier lancement sans attendre son écran. Les corrections de projet et l’état de lecture restent locaux, hors export.
- La tâche 35 précède la recherche pour que les résultats puissent rejoindre un événement dans le nouvel historique. Cet ordre de priorité laisse les prérequis techniques de la tâche 28 inchangés.
- La tâche 31 ajoute la comparaison avant/après. La comparaison libre reste disponible et A/B/C reste en mode détaillé. Réévaluer son usage avant toute suppression.
- Les tâches 32 et 33 sont indépendantes. Les retours visuels peuvent être préparés avec les vues. Vérifier l’ensemble après livraison des derniers parcours, avant les exécutables.

## État au 15 décembre 2026

### Cache local des sessions

Les tâches 10 à 12 couvrent l’[index initial](docs/specs/10-index-local.spec.md), sa [reconstruction](docs/specs/11-reconstruction-cache.spec.md) et l’[actualisation](docs/specs/12-changements-sources.spec.md). Les [tests comparatifs](src/imports/restart.rs) confrontent les trois parcours à l’import complet. La tâche 12 est publiée avec `fad54cb` et `a040191` ([#3](https://github.com/anthonyroll/agent-replay/issues/3)).

### Statistiques et comparaison de sessions

Les tâches 1 à 9 incluent le protocole de démarrage, les mesures par fil, la fiche individuelle de la tâche 5 bis, la comparaison libre, le contexte par édition, les compactages et les coûts observés. Conserver les calculs communs et la neutralité des indicateurs par défaut.

- [x] [13. Revue des règles](docs/specs/13-regles-et-controles.spec.md) et [13.1. Détection au clic](docs/specs/13-regles-et-controles.spec.md#131-détecter-les-consignes-à-louverture-du-détail-dune-session). La détection intégrée se limite à un fichier du dossier de lancement de Codex ou Copilot CLI. Les autres chemins attendent un choix explicite. La transmission exige une preuve distincte.
- [x] [14. Protocole A/B/C](docs/specs/14-trois-executions.spec.md). Trois fils, conditions vérifiées par rapport local et résultats rattachés au snapshot courant.
- [x] [20. Claude Code et Antigravity](docs/specs/20-claude-code-antigravity.spec.md). Les quatre bibliothèques participent à l’accueil, à l’actualisation, à la comparaison et au vidage. Le logo et le nom indiquent une installation détectée. Un logo seul grisé reste accessible.

### Fondations techniques

La V0 Rust et GPUI sous WSLg comprend deux démos et quatre snapshots fictifs, les imports Copilot CLI et OpenTelemetry, Codex Desktop et CLI, la navigation dans les sous-agents et le lecteur de diffs. La migration GPUI Kit 1.0.0, les thèmes indépendants, Inter et JetBrains Mono sont conservés.

Le fuseau système est détecté au lancement avec `jiff`. Le choix manuel et le retour à **Système** restent prévus dans la tâche 22. Les [parcours GPUI](src/ui/sessions/interaction.rs) et les essais WSLg restent distincts.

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

### 16 décembre 2026 — Historique dans Synthèse (#40)

Le [lecteur](src/imports/activity/narrative.rs) extrait les messages et les appels à l’ouverture du fil. Le [regroupement](src/imports/activity/exchanges.rs) utilise les identifiants, les tours et l’ordre du journal. Un résultat tardif reste rattaché à son appel. Sans preuve de résolution, l’erreur reste seule. Ces données restent en mémoire, hors index, préférences et export.

La [liste virtualisée](src/ui/sessions/timeline/history.rs) partage les événements et la sélection de la timeline. Le survol et le focus donnent l’heure locale précise. Les choix de dépliage restent distincts de l’ouverture automatique. La période conserve ses bornes pendant la consultation du diff. Le [guide](docs/usage.md) décrit les commandes M et J.

**Mesures.** Deux binaires de test non optimisés, avant (`a26c753`) et après, sous WSLg Ubuntu 24.04 sur la même machine. Cinq paires sur les quatre harness fictifs, avec un cache neuf par paire. Durées jusqu’à l’accueil utilisable en millisecondes.

| Série | 1 | 2 | 3 | 4 | 5 | Médiane |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Avant, froid | 965 | 904 | 954 | 971 | 897 | 954 |
| Avant, chaud | 423 | 960 | 958 | 990 | 967 | 960 |
| Après, froid | 1 055 | 922 | 1 005 | 1 020 | 1 015 | 1 015 |
| Après, chaud | 449 | 1 012 | 1 006 | 1 042 | 1 044 | 1 012 |

La première médiane à chaud dépasse de 12 ms la cible d’une seconde. Un second essai alterne l’ordre des deux binaires à chaque paire. Les durées varient dès la phase qui précède l’import, jusqu’à 2 374 ms pour le démarrage à 2 653 ms. La cible est atteinte dans cette seconde série, sans garantie de stabilité.

| Contrôle alterné | 1 | 2 | 3 | 4 | 5 | Médiane |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Avant, froid | 723 | 533 | 524 | 538 | 461 | 533 |
| Avant, chaud | 458 | 576 | 453 | 487 | 459 | 459 |
| Après, froid | 969 | 999 | 415 | 535 | 450 | 535 |
| Après, chaud | 1 035 | 2 653 | 423 | 493 | 485 | 493 |

Chaque import à froid lit 8 782 octets. L’accueil à chaud et **Actualiser** relisent zéro octet. Ouvrir le diff Codex demande 299 octets. Sur une copie instrumentée, après deux secondes de stabilisation dans la synthèse Codex, cinq secondes au repos donnent zéro rendu, zéro import et zéro octet relu.

**Revue.** Les branches imbriquées indiquent le nom du parent attesté. Une erreur qui interrompt le tour empêche de présenter le dernier message intermédiaire comme réponse finale. Un changement de modèle reste visible même s’il accompagne un message replié. Les mesures de démarrage et de repos précèdent ces corrections.

**Grandes sessions après revue.** Sur 60 000 événements avec pauses et chevauchements à 820 × 480, la première trame passe de 38,0 à 37,4 ms, la session chargée de 913 à 1 223 ms, le zoom de 33,5 à 45,9 ms et le déplacement de 34,9 à 46,0 ms. Le pic mémoire passe de 99 504 à 119 524 Kio. Les actions restent disponibles pendant le chargement. Sur 50 004 événements déjà chargés, le [test GPUI](src/ui/sessions/interaction.rs) atteint le compactage en 32,1 ms puis identifie la lecture précédente en 32,5 ms. Ces mesures automatisées excluent le temps de lecture humaine.

**Vérification.** Les 70 parcours GPUI passent, dont les essais à 820 × 480 en clair et sombre, au clavier et à la souris. Le contrôle `-Ui` valide les liens, le formatage, la compilation, les 224 tests, Clippy et les deux essais WSLg séparés. Les avertissements Mesa n’ont pas interrompu les essais.

### 16 décembre 2026 — Charte graphique et historique des échanges (#40)

La [charte](DESIGN.md) et la [fiche 35](docs/specs/35-historique-session.spec.md) formalisent les décisions sur les deux modes, le seuil de cinq groupes, les sous-agents et le lien entre curseur et historique. La [#40](https://github.com/anthonyroll/agent-replay/issues/40) passe avant la [#22](https://github.com/anthonyroll/agent-replay/issues/22). Le sommaire distingue les six fiches déjà livrées depuis le 15 décembre. L’interface reste à implémenter.

**Vérification documentaire.** Les 14 fiches à réaliser correspondent aux issues ouvertes. Les dix critères de la fiche 35 figurent dans la #40. Les 64 combinaisons de texte et de repères sur les quatre fonds du thème clair ou sombre dépassent 4,5 pour 1 sur les valeurs de la charte. Le contraste du rendu GPUI reste à contrôler pendant l’implémentation.

### 16 décembre 2026 — Import et affichage des titres

Le lecteur Codex utilise `title` si `thread_name` est invalide. Un renommage inexploitable dans Codex ou Copilot CLI conserve le titre précédent. Les [tests de reprise](src/imports/restart.rs) couvrent le premier import et la réouverture de l’index. Antigravity garde le repli sur la date faute de titre vérifiable.

L’accueil et la liste laissent deux lignes au titre. La fiche et les colonnes de comparaison donnent le nom complet au survol et au focus clavier. Le modèle partage la ligne du titre pour conserver la hauteur de la timeline et la largeur des onglets. Les [parcours GPUI](src/ui/sessions/interaction.rs) couvrent le changement de fil, le filtre, les comparaisons entre harness et un titre de 1 024 caractères sans espace à 820 × 480.

**Vérification après intégration de Projets.** 203 tests réussis, dont 64 parcours GPUI. Les deux essais WSLg passent séparément malgré les avertissements Mesa/EGL. Formatage, compilation, Clippy et 245 liens et ancres vérifiés.

### 16 décembre 2026 — Tâche 27, projets et sessions (#21)

**Objectif et plan.** Retrouver un fil sur plusieurs jours et harness sans confondre deux racines homonymes. Vérifier d’abord les métadonnées et le tri dans les parcours GPUI, puis les filtres et le retour depuis un agent, enfin la correction locale et l’actualisation après retrait d’une copie. Reprendre les mesures sur données fictives et vérifier Rust et WSLg sans capture.

**Responsabilités.** Deux lectures séparées ont couvert les imports et la navigation. L’agent principal a pris en charge les décisions, le code, les essais et l’intégration. La revue des conventions et celle de la fiche ont porté sur `509bf31` et `4841e6c`. Le test délégué des chemins Windows a été repris et vérifié avec un journal par session.

**Décisions.** Comparer les racines complètes sans accéder au dépôt. Deux copies contradictoires laissent le fil dans **Sans projet**. Un rattachement manuel modifie uniquement l’état de travail local. Conserver la liste et ses positions pendant la lecture. Filtrer par journées civiles inclusives dans le fuseau affiché et signaler les fils sans date écartés. Le parcours des copies WSL et Windows vérifie le retrait puis le retour de la copie sous filtre après correction.

**Accueil.** Cinq paires sur les quatre bibliothèques fictives du [protocole](docs/usage.md#vérification) sous Ubuntu 24.04 dans WSLg, en profil de développement sans symboles, hors compilation. Binaire de test isolé et cache neuf par paire. Chaque import à froid lit 8 831 octets, le démarrage à chaud et l’actualisation zéro. Le diff Codex lit 300 octets.

| Démarrage en ms | 1 | 2 | 3 | 4 | 5 | Médiane |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| À froid avant revue | 952,7 | 438,5 | 416,1 | 411,5 | 412,2 | 416,1 |
| À chaud avant revue | 420,9 | 417,7 | 430,9 | 417,8 | 401,4 | 417,8 |
| À froid après revue | 680,4 | 779,2 | 946,0 | 935,6 | 881,3 | 881,3 |
| À chaud après revue | 424,2 | 883,3 | 917,1 | 937,5 | 938,8 | 917,1 |

Le contrôle isolé `-Ui` a aussi relevé un démarrage à froid de 1 796,5 ms, dont 1 611,4 ms avant l’import. Dans la dernière série, l’import à chaud dure de 81,5 à 84,3 ms. Un contrôle alterné à chaud a donné 504,7 ms avant revue, 431,0 et 702,8 ms après revue puis 911,1 ms avant revue. Les deux binaires présentent des variations avant l’import. Leur cause reste indéterminée.

**Grande session.** Sur deux copies temporaires, même parcours GPUI à 820 × 480 avec 50 000 événements fictifs Copilot, soit 25 000 débuts et 25 000 fins de tour avec chevauchements et pauses. Sur `41d00b5` puis avec Projets avant revue, l’ouverture de la synthèse depuis l’accueil a pris 1 490,8 puis 998,2 ms, le zoom 41,9 puis 40,3 ms et le déplacement 41,0 puis 36,8 ms. Pics mémoire du processus de test de 81 568 puis 84 032 Kio. Une mesure par version ne permet pas de conclure à un gain.

**Repos.** Une copie instrumentée sous WSLg a ouvert Projets sur les quatre bibliothèques fictives. Après deux secondes de stabilisation, les compteurs ont relevé zéro rendu, import ou octet de journal lu pendant quatre secondes.

**Revue et corrections.** Le filtre tient compte de la première activité attestée, même si l’en-tête est sans date. Après un reclassement pendant la lecture, le retour suit la session ouverte. Les listes partagent la navigation par page et les états de sélection. Les chemins longs disposent d’un aperçu complet et le préfixe de lecteur Windows est reconnu. Le test de largeur protège l’onglet Démos à 820 px avec les quatre harness installés.

**Vérifications.** Les 202 tests réussis incluent les 63 parcours GPUI. Les deux essais WSLg passent séparément malgré les diagnostics Mesa/EGL. Le formatage, la compilation, Clippy et les 243 liens locaux et ancres ont été vérifiés. Tous les essais utilisent des données fictives, sans capture.

### 16 décembre 2026 — Tâche 23, profils Windows et WSL

L’accueil distingue les installations des journaux et donne la provenance de la dernière session. Chaque bibliothèque réévalue ses sources à l’actualisation. Les [essais en processus isolé](src/imports/restart.rs) utilisent des comptes fictifs différents et un cache temporaire. Ils couvrent les profils ambigus, les chemins passant par un autre compte, les copies, les exports répartis et la restriction à une source explicite. Le [parcours GPUI](src/ui/sessions/interaction.rs) vérifie la sélection et le diff à 820 × 480 dans les deux thèmes.

**Revue.** Une copie de provenance inconnue conserve cette mention après fusion avec une copie identifiée. Sous WSL, la détection des exécutables écarte les dossiers privés étrangers du PATH. Si un export est illisible, l’accueil conserve la provenance des autres exports lisibles.

**Vérification.** Les 191 tests réussis incluent 54 parcours GPUI. Les deux essais WSLg passent séparément malgré les avertissements Mesa/EGL. Le formatage, la compilation, Clippy et les 239 liens et ancres ont été vérifiés.

**Accueil.** Cinq paires sur les quatre bibliothèques fictives du [protocole](docs/usage.md#vérification), sous Ubuntu 24.04 dans WSLg, en profil de développement sans symboles, hors compilation. Le binaire de test a été isolé et chaque paire a utilisé un cache neuf.

| Démarrage en ms | 1 | 2 | 3 | 4 | 5 | Médiane |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| À froid | 870,2 | 433,1 | 434,7 | 445,6 | 442,0 | 442,0 |
| À chaud | 428,0 | 438,2 | 439,5 | 433,4 | 425,3 | 433,4 |

Chaque import à froid lit 8 831 octets. Les cinq démarrages à chaud et les dix actualisations ne relisent aucun octet de journal. Le diff Codex demande 300 octets. Sur une copie de test instrumentée avant revue, après deux secondes de stabilisation sur la synthèse Codex, cinq secondes au repos donnent zéro rendu, zéro import et zéro octet relu.

**Grande session.** Sur 60 001 événements fictifs à 820 × 480, entre `8845c6f` et la tâche 23 après revue, la première trame après import passe de 63,3 à 38,2 ms, le chargement de 1 006,4 à 932,0 ms, le zoom de 34,6 à 30,5 ms, le déplacement de 34,6 à 32,8 ms et le pic mémoire de 100 104 à 99 580 Kio. Un essai par version ne suffit pas à établir une tendance.

### 16 décembre 2026 — Tâche 19, synthèse et recherche par titre

Les travaux délégués ont couvert les taux, les intervalles par fil et le filtrage de la liste. L’agent principal a intégré les lecteurs, les indicateurs, le réglage des couleurs et les [parcours GPUI](src/ui/sessions/interaction.rs). La [recherche](docs/usage.md) garde les indices d’origine des homonymes. Antigravity utilise la date faute de titre vérifiable. La lecture des diffs reste explicite.

Les essais sur données fictives couvrent la navigation au clavier et à la souris, le retour au fil et à la période, les valeurs partielles, les deux thèmes et la reprise avec un index chaud. La réutilisation du cache exige des compteurs compatibles. La présence de RTK est réévaluée dans le PATH à chaque chargement, sans exécution.

**Revue.** Le test de reprise vérifie qu’un renommage Copilot ou Claude Code étranger au fil ne change pas son titre. Les taux et les écarts partagent leur formatage. Les cumuls de l’arbre et de la synthèse utilisent le même calcul. Le parcours des trois sous-agents contrôle leurs mesures distinctes et le cumul partiel de 150 tokens. Le changement de mode modifie la densité des pistes en conservant la période et le curseur.

**Vérification.** Les 53 parcours GPUI font partie des 186 tests réussis. Les deux essais WSLg passent séparément. La vérification inclut le formatage, Clippy et 236 liens et ancres.

**Repos.** Une copie de test instrumentée de `2f923cc` a compté les octets lus, les imports et les rendus de la fenêtre WSLg deux secondes après l’ouverture de la synthèse Codex fictive. Aucun nouvel import ni octet lu. En mode détaillé, un premier essai a compté 42 rendus en quatre secondes. Les répétitions sur dix secondes puis quatre secondes en ont compté zéro, comme le mode simple et la référence sur quatre secondes. L’origine du premier écart reste inconnue.

**Accueil.** Cinq paires sur les quatre bibliothèques fictives du [protocole](docs/usage.md#vérification), sous Ubuntu 24.04 dans WSLg, avec des binaires de test isolés en profil de développement sans symboles, hors compilation.

| Version | Cinq démarrages à froid (ms) | Médiane | Cinq démarrages à chaud (ms) | Médiane |
| --- | --- | ---: | --- | ---: |
| `34b5738` | 894,1 · 910,6 · 825,0 · 885,8 · 902,2 | 894,1 | 406,5 · 978,6 · 904,2 · 885,3 · 892,6 | 892,6 |
| Tâche 19 avant revue | 742,6 · 440,0 · 438,5 · 429,7 · 450,7 | 440,0 | 432,6 · 411,6 · 450,9 · 429,9 · 418,8 | 429,9 |
| Tâche 19 après revue | 882,5 · 434,8 · 428,2 · 434,8 · 421,7 | 434,8 | 452,3 · 422,1 · 426,7 · 422,2 · 433,6 | 426,7 |

Sur les trois séries, chaque import lit 8 831 octets à froid et zéro à chaud ou à l’actualisation. L’ouverture du diff Codex lit 300 octets.

**Grande session.** Sur 60 001 événements fictifs à 820 × 480, entre `34b5738` et la version après revue, la première trame après import passe de 24,5 à 36,3 ms et le chargement de 866,8 à 923,0 ms. Le zoom passe de 26,4 à 33,4 ms, le déplacement de 25,7 à 33,3 ms et le pic mémoire de 102 864 à 103 332 Kio. Les variations de ces mesures isolées et des démarrages ne permettent pas de conclure à un gain ou à une régression durable.

### 16 décembre 2026 — Tâche 26, sous-agents en parallèle

Après les lectures déléguées des imports et de la navigation, l’agent principal a intégré l’arbre à la liste virtualisée. Les relations ordonnent les lignes sans modifier les indices utilisés par les éditions. Les pistes suivent le zoom et l’axe de la session. Le retour depuis un fil restaure la timeline du parent.

Les [parcours GPUI](src/ui/sessions/interaction.rs) couvrent les trois pistes simultanées de la [session fictive](tests/fixtures/parallel/events.jsonl), les durées par union et par somme, les cumuls imbriqués, les doublons, les sources exclues et les orphelins. Un bilan Copilot ou une invocation OpenTelemetry ne s’ajoute pas aux compteurs qu’il peut déjà inclure. Les valeurs manquantes rendent le cumul partiel. Si le périmètre est ambigu, le cumul reste indéterminé.

La revue de la fiche a mis en évidence la perte des enfants attestés quand un ancêtre manque. Les tests Codex et OpenTelemetry vérifient désormais que la branche orpheline conserve ces enfants sans rejoindre la session principale. La revue des conventions a conduit à nommer les champs du rattachement OpenTelemetry.

**Intégration de [#34](https://github.com/anthonyroll/agent-replay/pull/34).** Après revue du diff, l’agent principal a réuni les informations du fil et sa piste dans la même ligne. Le modèle suit le fil ouvert. Le cumul modifie la synthèse de la branche sélectionnée et laisse les compteurs individuels visibles sur chaque ligne.

**Accueil.** Cinq paires sur les quatre bibliothèques fictives du [protocole](docs/usage.md#vérification), sous Ubuntu 24.04 dans WSLg, profil de développement sans symboles, hors compilation. Les deux binaires de test ont été copiés séparément pour éviter la réutilisation d’un autre worktree.

| Version | Cinq démarrages à froid (ms) | Médiane | Cinq démarrages à chaud (ms) | Médiane |
| --- | --- | ---: | --- | ---: |
| `b1d95f6` | 953,3 · 1 456,4 · 450,6 · 493,5 · 445,0 | 493,5 | 464,2 · 914,7 · 480,8 · 415,8 · 439,6 | 464,2 |
| Tâche 26 après revue | 843,8 · 428,8 · 441,7 · 449,1 · 448,3 | 448,3 | 411,5 · 420,2 · 400,8 · 402,6 · 408,2 | 408,2 |

Chaque import lit 8 831 octets à froid et zéro à chaud ou à l’actualisation. L’ouverture du diff Codex lit 300 octets.

**Grande session.** Sur 60 001 événements fictifs à 820 × 480, la première trame après import prend 29,5 ms avant et 24,2 ms après revue. La timeline est prête en 963,9 et 834,0 ms. Le zoom prend 28,2 et 25,1 ms, le déplacement 27,9 et 26,9 ms. Le pic mémoire du processus de test passe de 102 208 à 103 948 Kio. Ces essais isolés ne permettent pas d’attribuer les variations à une cause précise.

### 16 décembre 2026 — Modèles et activité des sous-agents

L’en-tête présente les modèles du fil sélectionné. Dans **Sous-agents**, le modèle apparaît sous le nom, à côté des fichiers modifiés, des tokens consommés et des éditions. Le [calcul](src/imports/stats.rs) additionne les entrées et sorties du seul fil concerné. Si un seul compteur est connu, il reste visible avec un astérisque. L’affichage réutilise les données de l’index sans relire de diff.

**Vérifications.** Les [parcours GPUI](src/ui/sessions/interaction.rs) couvrent le changement de fil, le retour au parent et la disposition à 820 × 480. Les tests unitaires distinguent les zéros, les valeurs inconnues, les totaux partiels et les dépassements de capacité.

### 16 décembre 2026 — Tâche 25, contexte au curseur

Après deux lectures déléguées des formats et de la navigation, l’agent principal a intégré les relevés, les catégories et les parcours clavier et souris. La [trace fictive](tests/fixtures/context/events.jsonl) isole un sous-agent, un zéro observé, un changement de modèle et des mesures incompatibles. Les contributions issues d’événements restent distinctes de la répartition déclarée. Seule une référence explicite permet de signaler la perte d’une consigne.

**Limites.** La disponibilité des mesures varie selon la source. Une session sans relevé initial explicite l’indique. Les estimations portent sur le texte disponible et ne servent jamais à reconstituer une occupation. Les relectures reconnues se limitent aux appels Copilot `view` réussis avec chemin identique dans un même fil.

**Accueil.** Cinq paires à froid et à chaud sous Ubuntu 24.04 dans WSLg, avec les quatre bibliothèques fictives du [protocole](docs/usage.md#vérification), profil de développement sans symboles, hors compilation. À froid, 1 057,2 · 494,8 · 449,6 · 446,8 · 472,5 ms (médiane 472,5 ms). À chaud, 424,7 · 467,0 · 453,5 · 422,2 · 493,4 ms (médiane 453,5 ms). Chaque import lit 8 831 octets à froid et zéro à chaud ou à l’actualisation. L’ouverture du diff Codex lit 300 octets.

**Grande session.** Sur 60 001 événements fictifs à 820 × 480, la première trame après import prend 25,3 ms sur `f3d6434` et 24,9 ms après revue. La timeline est prête en 826,4 et 885,7 ms, le zoom prend 32,7 et 25,8 ms et le déplacement 33,6 et 24,9 ms. Le pic mémoire du processus de test passe de 94 656 à 95 752 Kio. Ces essais isolés ne permettent pas d’attribuer les variations à une cause précise.

**Revue de `16c8373`.** Un même événement Codex peut documenter à la fois les consignes du projet et celles de l’utilisateur. Le lecteur garde les deux contributions. Un test confirme que deux notifications d’un même résultat avec identifiant commun comptent une seule fois. Les 38 parcours GPUI passent. Les trois parcours de contexte utilisent une préparation commune et vérifient chacun les deux thèmes, au clavier et à la souris.

### 15 décembre 2026 — Contraste des menus (#31)

Les onglets principaux et secondaires partagent une couleur de libellé plus claire en thème sombre. Dans Apparence, le survol des choix laisse la coche visible et le bouton ouvert conserve son contour au clavier. Le [parcours GPUI](src/ui/sessions/interaction.rs) vérifie la navigation à la souris et au clavier à 820 × 480 dans les deux thèmes. Les [tests du thème](src/ui/theme.rs) contrôlent le contraste des couleurs appliquées.

**Vérifications.** Sur `b9a37f2`, les 156 tests, dont 35 parcours GPUI, le formatage, la compilation, Clippy et les deux essais WSLg séparés ont réussi. Les diagnostics Mesa n’ont pas interrompu les essais. Aucun journal personnel ni capture.

**Accueil.** Cinq paires du [protocole](docs/usage.md#vérification) sous Ubuntu 24.04 dans WSLg, profil de développement sans symboles, compilation exclue, quatre bibliothèques fictives. À froid, 657,1 · 424,4 · 412,1 · 408,9 · 394,6 ms (médiane 412,1 ms). À chaud, 403,9 · 385,0 · 400,9 · 396,1 · 394,3 ms (médiane 396,1 ms). Chaque import lit 8 831 octets à froid et zéro à chaud ou à l’actualisation. L’ouverture du diff Codex lit 300 octets.

**Grande session.** Sur 60 001 événements fictifs, les binaires recompilés de `b809aa2` et `b9a37f2` affichent respectivement la première trame en 26,9 et 29,3 ms, le zoom en 23,2 et 25,4 ms et le déplacement en 24,7 et 26,6 ms. Le pic mémoire du processus de test passe de 94 668 à 94 768 Kio. Un seul essai par version ne permet pas d’attribuer ces écarts au correctif.

### 15 décembre 2026 — Tâche 24, timeline en temps actif

**Décisions.** Après les lectures déléguées et la normalisation initiale de trois formats, l’agent principal a intégré les bornes de travail, la lecture différée hors index, les pistes et le détail virtualisé. L’union des intervalles préserve l’activité des outils pendant une attente. Le [journal fictif](tests/fixtures/timeline/events.jsonl) donne 3 min 45 s actives sur 1 h 00 min 45 s. Les périodes restent en UTC et la comparaison A/B/C conserve son état.

**Mesures.** Sous Ubuntu 24.04 dans WSLg, profil de développement sans symboles, mêmes quatre bibliothèques fictives, compilation exclue. Cinq paires du [protocole](docs/usage.md#vérification), en ms jusqu’à l’accueil utilisable. Chaque démarrage à froid lit 8 831 octets, chaque démarrage à chaud et chaque actualisation en lit zéro. Un diff Codex lit 300 octets.

| Version | À froid | À chaud | Médiane à chaud |
| --- | --- | --- | ---: |
| Avant | 868,4 · 434,5 · 415,8 · 423,1 · 440,3 | 422,2 · 445,3 · 529,8 · 391,8 · 421,0 | 422,2 |
| Avec timeline | 627,4 · 386,4 · 392,9 · 414,7 · 414,9 | 395,1 · 371,1 · 413,4 · 405,7 · 397,8 | 397,8 |

**Grande session.** Sur 60 001 événements Copilot fictifs, le test GPUI isolé à 820 × 480 mesure une première trame après import en 20,6 ms avant et 33,9 ms avec la timeline. Le pic mémoire du processus de test passe de 67 556 à 94 948 Kio (VmHWM, génération et import inclus). Avec la lecture différée, la chronologie est prête en 873,4 ms. Le clic de zoom prend 33,9 ms et le déplacement 32,5 ms, trames du pilote incluses. Ces actions n’existaient pas avant. Ces mesures ponctuelles ne permettent pas de conclure à un gain de vitesse.

**Revue de `ca342bc`.** La revue des conventions a proposé de préciser les unités et les dimensions des pistes, de nommer les paramètres du zoom et de séparer le rendu de la navigation. La revue de la fiche a relevé un double comptage possible des compactages Copilot, la troncature des mesures de périodes et l’absence de parcours de timeline pour trois harness. Le correctif reprend les positions rapprochées par l’import, laisse les mesures passer à la ligne et teste les quatre bibliothèques. Il reprend aussi le statut des commandes Codex pour conserver à la fois l’erreur et la durée du test.

**Vérifications.** Après revue, le contrôle Windows avec `-Ui` valide le formatage, la compilation, 154 tests dont 34 parcours GPUI, Clippy et les deux essais WSLg séparés. Les tests vérifient notamment les deux thèmes, le retour du diff, les périodes adjacentes, la conservation de la comparaison A/B/C et le remplacement du journal pendant la lecture. Les diagnostics Mesa n’ont pas interrompu les essais. Aucun journal personnel ni capture.

### 15 décembre 2026 — Refonte du parcours de lecture

**Objectif.** Transformer les décisions de l’entretien en exigences vérifiables. Donner la priorité au temps actif et à l’exploration du contexte. Préserver les travaux livrés, dont la comparaison A/B/C. Aucun changement de code dans ce lot.

**Répartition.** Quatre agents ont préparé les fiches de la timeline (24 à 26), des parcours (27, 28, 34), des analyses (29 à 31) et des préférences (21, 22). Le responsable de l’intégration a consolidé les [décisions de l’entretien](PRODUCT.md#décisions-du-15-décembre-2026), les statistiques, les hooks et le direct, puis rapproché les dépendances et les issues.

**Suivi.** Le [sommaire](docs/specs/README.md) réunit les 19 tâches ouvertes. Les issues [#17](https://github.com/anthonyroll/agent-replay/issues/17) à [#29](https://github.com/anthonyroll/agent-replay/issues/29) couvrent les onze nouvelles fiches et les tâches 18 et 19, auparavant suivies localement. Six issues existantes ont été actualisées. Les 151 critères correspondent aux fiches après relecture sur GitHub. Les essais décrits restent à implémenter avec chaque tâche. Les entrées antérieures du journal décrivent l’état à leur date.

### 15 décembre 2026 — Tâche 22, fenêtre et harness

L’agent principal a complété la fiche et vérifié les douze critères de l’[issue #11](https://github.com/anthonyroll/agent-replay/issues/11). Mémoriser séparément le mode de fenêtre et l’affichage simplifié. Dans **Paramètres**, garder le nom de chaque harness visible quel que soit son état de détection. L’implémentation et les essais de redémarrage restent à faire.

### 15 décembre 2026 — Tâche 20, barre de navigation

L’agent principal a précisé la fiche 20 et vérifié les neuf critères de l’[issue #9](https://github.com/anthonyroll/agent-replay/issues/9). L’affichage des quatre onglets dépend de la détection de l’installation, même sans session. L’implémentation et les tests GPUI restent à faire.

### 15 décembre 2026 — Fuseau horaire

**Objectif et décisions.** Après l’inventaire en lecture seule, l’agent principal a centralisé la conversion à l’affichage dans [le module horaire](src/ui/time.rs). Le fuseau détecté au lancement s’applique à chaque instant, y compris lors des changements d’heure. Le tri, les durées et l’index conservent les instants UTC. La fiche 22 et l’issue #11 ont les mêmes huit critères, dont le choix persistant du fuseau.

**Vérifications.** Sur une copie de `a040191` avec les seuls changements de fuseau, le formatage, la compilation, les 115 tests, Clippy et les deux essais WSLg passent sans capture. Les tests couvrent le changement d’année à Toronto, les deux changements d’heure à Paris, un fuseau introuvable et le passage au lendemain dans le parcours GPUI de l’accueil à la liste.

Dans le dossier partagé, les quatre tests du fuseau, Clippy et les essais WSLg passent également. Le formatage et les nouveaux tests de revue évoluent en parallèle avec la tâche 13. Relancer le contrôle global à la fin de son intégration.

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

### 15 décembre 2026 — Tâche 23, découverte sous WSL

**Objectif et responsabilités.** Spécifier la découverte de Codex et de Copilot CLI sous WSL et l’affichage du système de chaque source. Deux agents ont examiné séparément les imports et les parcours GPUI en lecture seule. L’agent principal rédige la fiche, tient le plan et vérifie la publication GitHub. Aucun changement de code dans ce lot.

**Décision et suite.** Réunir les deux historiques par harness. Un repli sur Windows seulement en l’absence de sessions WSL masquerait une partie de l’historique. Le titre et le contenu de l’[issue #12](https://github.com/anthonyroll/agent-replay/issues/12) correspondent à la fiche 23. Le label `ready-for-agent` est vérifié. Le correctif et les tests validés pour l’import et le parcours GPUI sur profils fictifs restent à réaliser.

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

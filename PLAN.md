# AgentReplay

## Reprise de session

Prochaine tâche · [33. Suivre une session active pendant son exécution](docs/specs/33-suivi-direct.spec.md) ([#27](https://github.com/anthonyroll/agent-replay/issues/27)).

[Optimisation](docs/usage.md#optimisation) partage les filtres de Projets. Les chargements sans appel ne donnent qu’une hypothèse. Réserver les écarts mesurés à la comparaison avant/après.

La [revue des écarts](docs/usage.md#examiner-les-écarts) distingue les indices du diff et les violations annotées. Seules les secondes alimentent les récidives par règle et projet. La comparaison se limite aux consignes ouvertes dans le fil.

La [recherche locale](docs/usage.md#rechercher-dans-les-sessions) se limite aux consignes déjà ouvertes pour le fil courant. Pour rejoindre un échange, elle attend la trace du bon fil et y retrouve la ligne et l’action correspondantes, même si plusieurs actions partagent la même date.

Pour les [titres](docs/specs/19-statistiques-et-sessions.spec.md), réutiliser le nom du fil après enrichissement à l’import. Les métadonnées externes sont relues après le cache. Sans détection d’Antigravity sur le système source, ignorer toute recherche de titre pour ce harness.

## Ordre validé

Le [sommaire](docs/specs/README.md) distingue les priorités des dépendances techniques. Le mode détaillé et l’affichage simplifié restent indépendants. Le suivi direct doit rester indépendant des [hooks facultatifs](docs/usage.md#repères-de-correction). Conserver la comparaison libre et réévaluer l’usage du protocole A/B/C avant toute suppression.

### Cache local des sessions

[Décision de confidentialité](docs/adr/0001-index-sans-contenu.md) · [Tests de redémarrage et d’actualisation](src/imports/restart.rs)

### Statistiques et comparaison de sessions

La fiche individuelle (5 bis) et la comparaison libre partagent les [définitions des mesures](docs/usage.md#statistiques-et-comparaison). Les indicateurs restent neutres par défaut.

## Mesures de référence

**Hooks Claude Code.** [Mesure reproductible](scripts/measure-hooks.py) sur Linux x86-64, Python 3.12.14, 30 événements fictifs par condition et par projet. Durée médiane du processus complet, lancement de Python inclus. Le harness lance la commande en asynchrone. Sans installation, aucun processus ni dépôt. Le projet non autorisé ne reçoit aucun octet.

| État | Sans lecteur | Relecture simulée entre les appels | Dépôts par série | Octets par série |
| --- | ---: | ---: | ---: | ---: |
| Suspendu, commande encore installée | 38,111 ms | 26,425 ms | 0 | 0 |
| Actif | 31,554 ms | 21,332 ms | 30 | 2 220 |

Chemin de dépôt indisponible, un appel par condition terminé en 28,061 et 19,862 ms. Les variations entre séries ne permettent pas de conclure à un gain. La simulation lit le JSONL entre deux appels. Le [scénario GPUI](src/ui/sessions/interaction.rs) chronomètre aussi l’adaptateur actif puis suspendu avec la fenêtre de test ouverte. Ces durées et la latence perçue dans Claude Code restent à relever.

### Tâche 10

**Résultats du 14 décembre 2026.** Chaque série comporte cinq paires de processus sous WSLg, espacés de deux secondes, avec les mêmes [sources fictives](docs/usage.md#vérification). Chaque paire commence avec un index vide. Le tableau donne les médianes et compte uniquement les octets lus dans les journaux.

| Démarrage | Avant import | Import | Jusqu’à l’accueil | Octets lus |
| --- | ---: | ---: | ---: | ---: |
| Avant revue, à froid | 242,5 ms | 114,0 ms | 425,3 ms | 5 654 |
| Avant revue, à chaud | 214,7 ms | 70,5 ms | 375,2 ms | 0 |
| Après correction, à froid | 234,8 ms | 112,7 ms | 423,8 ms | 5 654 |
| Après correction, à chaud | 234,2 ms | 75,0 ms | 398,7 ms | 0 |

Les vingt actualisations ont relu zéro octet. Dans la dernière série, l’accueil est apparu plus vite à chaud dans quatre paires sur cinq. L’ouverture depuis l’accueil a lu 299 octets pour la dernière édition Codex à chaque essai. L’initialisation de GPUI varie aussi entre les lancements. Ces résultats portent sur ce jeu de données uniquement.

### Projets, 16 décembre 2026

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

### Historique dans Synthèse, 16 décembre 2026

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

**Grandes sessions après revue.** Sur 60 000 événements avec pauses et chevauchements à 820 × 480, la première trame passe de 38,0 à 37,4 ms, la session chargée de 913 à 1 223 ms, le zoom de 33,5 à 45,9 ms et le déplacement de 34,9 à 46,0 ms. Le pic mémoire passe de 99 504 à 119 524 Kio. Les actions restent disponibles pendant le chargement. Sur 50 004 événements déjà chargés, le [test GPUI](src/ui/sessions/interaction.rs) atteint le compactage en 32,1 ms puis identifie la lecture précédente en 32,5 ms. Ces mesures automatisées excluent le temps de lecture humaine.

# AgentReplay

**En moins de trente secondes, retrouver le moment où le contexte s’est rempli et voir ce que l’agent faisait alors.** L’utilisateur peut ensuite vérifier une consigne sur la modification concernée et comparer ses prochaines sessions après un changement de configuration.

Cette vision guide les prochaines versions. Le [plan](PLAN.md#ordre-validé) distingue les fonctions livrées des travaux à venir. Les [fiches](docs/specs/README.md) portent les critères d’acceptation.

## Pour qui et quand

Le premier public est le développeur qui utilise plusieurs agents, des consignes de projet, des skills, des outils MCP et des hooks. Son point de départ est souvent une session anormalement longue, plusieurs compactages pour une petite tâche ou une modification qui semble enfreindre une règle. Il ouvre AgentReplay après le travail, en particulier quand il a dû intervenir. Un utilisateur occasionnel doit pouvoir mener la même enquête sans configurer son projet.

Codex Desktop et CLI partagent une bibliothèque. Copilot CLI, Claude Code et Antigravity ont chacun la leur. Les quatre partagent les mêmes repères. Une information absente d’un format reste inconnue.

## Parcours de référence

Sur un projet fictif, deux heures séparent la première et la dernière intervention. Un outil renvoie un résultat volumineux avant un compactage. Une modification ultérieure touche un fichier visé par une consigne. Le lecteur veut savoir ce qui est établi.

1. **Retrouver.** L’accueil montre la dernière nouveauté par harness et les épingles. Depuis **Projets**, filtrer les sessions par date et par harness. **Ctrl+K** retrouve aussi un fichier ou une erreur.
2. **Situer.** Ouvrir la **Synthèse** de la session. La [timeline](docs/specs/24-timeline.spec.md) montre le temps actif, avec des repères aux interruptions. L’[historique des échanges](docs/specs/35-historique-session.spec.md) relie chaque demande aux actions et à la réponse connues. Les [sous-agents](docs/specs/26-sous-agents.spec.md) ont des pistes et des branches distinctes.
3. **Comprendre.** Déplacer le curseur avant puis après le compactage. L’[exploration du contexte](docs/specs/25-contexte.spec.md) distingue l’occupation de la fenêtre, la consommation cumulée et les contributions documentées. Passer d’une catégorie à l’événement qui la justifie.
4. **Vérifier.** Depuis le diff, examiner la [règle](docs/specs/29-audit-regles.spec.md), sa transmission éventuelle et le contrôle du bon snapshot. Revenir au même instant sans perdre le zoom. Une baisse du nombre de tokens ne révèle pas le texte perdu.
5. **Décider.** Ouvrir [Optimisation](docs/specs/30-optimisation.spec.md), voir les sessions concernées et la couverture de chaque mesure. Après une modification volontaire de configuration, [comparer les périodes](docs/specs/31-avant-apres.spec.md). Une variation ne démontre pas sa cause.

**Test de compréhension.** Sur une session fictive longue déjà chargée, demander au lecteur de situer le compactage, de désigner la plus forte contribution connue et d’indiquer si une consigne a été perdue. Chronométrer jusqu’à la réponse, y compris « impossible à établir » quand la preuve manque. Viser moins de 30 s. Consigner ce test d’usage séparément des mesures de démarrage.

## Ce qui reste visible

La barre latérale reste compacte dans les deux modes. Son état ouvert ou replié est mémorisé. La vue d’ensemble précède les chiffres. Une information disponible au survol est aussi accessible au clavier. Chaque action par geste dispose d’une commande visible.

| Vue | Mode simple par défaut | Mode détaillé sur demande |
| --- | --- | --- |
| Accueil | Nouveautés, épingles, recherche, trois points d’attention au plus | Période, activité globale, statistiques, évolution et direct si activé |
| Session | Timeline, historique par demande, durée active, tokens consommés, pic de contexte, compactages et erreurs | Même historique enrichi, pistes dépliées, chiffres exacts, coûts, outils, métadonnées et journal technique sur demande |
| Agent | Arbre et position dans la session | Détail individuel et cumuls explicitement séparés |
| Comparaison | Libre ou avant/après | Également le protocole A/B/C existant |

Le mode détaillé change la densité. Le mode simple conserve le curseur, les preuves et les détails à la demande. L’**affichage simplifié** masque les panneaux d’une session pour la lecture. Il est indépendant du mode détaillé et de la fenêtre (fenêtrée, maximisée ou plein écran).

Appliquer la [charte graphique](DESIGN.md) d’abord à la timeline et à l’historique, puis aux autres vues au fil de leurs évolutions. Conserver GPUI Kit, les thèmes indépendants de l’interface et du code et les indicateurs neutres par défaut. Les accents du fil complètent les formes et libellés sans écraser les couleurs choisies par l’utilisateur. Les animations discrètes respectent la réduction des mouvements et ne retardent jamais une action.

## Ce que les données autorisent à conclure

- Indiquer la source, le fil, la période et la couverture d’un chiffre. Distinguer une valeur mesurée, estimée, partielle, inconnue et un zéro observé. Présenter le constat d’abord, les justifications sur demande.
- Garder les [définitions communes](GLOSSARY.md). Ne jamais additionner une même opération vue dans deux sources, ni attribuer au parent une édition de son enfant.
- Une règle trouvée, sa transmission, son applicabilité, la conformité du diff et le résultat d’un contrôle sont des questions indépendantes. Ne pas attribuer une intention à l’agent.
- Un outil rarement sollicité mérite un examen si son coût est observable. Aucune note de productivité, modification automatique ou désactivation d’outil. L’utilisateur garde la décision.

## Données locales

Le parcours principal fonctionne sans connexion, compte, hook ni configuration obligatoire. Traiter les journaux comme des entrées non fiables et en lecture seule. Ne jamais exécuter leur contenu. Un import explicite restreint aussi la recherche, la comparaison et les actualisations.

| Support | Ce qui y reste | Portabilité |
| --- | --- | --- |
| Journaux d’origine | Conversations, résultats d’outils et diffs relus à la demande | Fournis séparément par l’utilisateur |
| [Index reconstructible](docs/adr/0001-index-sans-contenu.md) | Métadonnées, compteurs, repères des sources | Local, vidé indépendamment |
| État de travail | Lectures, épingles, associations manuelles, repères de configuration et annotations | Local, hors cache et hors export |
| Préférences | Thèmes, couleurs, mouvement, affichage, mode, fuseau, favoris | Export volontaire des seuls réglages autorisés |

Restaurer les préférences sur un autre ordinateur ne restaure aucune session. Les chemins et les autorisations restent propres à la machine. La détection des corrections par [hooks](docs/specs/32-hooks.spec.md) et le [suivi direct](docs/specs/33-suivi-direct.spec.md) nécessitent deux choix indépendants, désactivés par défaut. Activer le mode détaillé ne les active pas.

## Décisions du 15 décembre 2026

Les références Q1 à Q51 permettent de retrouver les arbitrages de l’entretien. Les décisions les plus récentes précisent les premières propositions.

| Questions | Choix retenu et conséquence | Fiches |
| --- | --- | --- |
| 1–8, 14–15, 26, 35 | Commencer par le diagnostic après une session, sans service distant ni installation préalable. Priorité au contexte puis au respect des consignes. | 24, 25, 29 |
| 9–10, 18–19, 38–39, 45 | Pour rendre des heures de travail lisibles, aligner pistes horizontales et détail vertical. Exclure les attentes identifiables du temps actif et conserver les heures d’origine. | 24, 25 |
| 25, 46 | L’arbre montre qui a travaillé, les pistes montrent quand. Trois fils simultanés de dix minutes représentent dix minutes actives et trente minutes cumulées. | 26 |
| 16–17, 20, 22, 30, 36–37, 40, 43, 47–48 | L’accueil donne accès aux nouveautés. Les cinq indicateurs appartiennent à la session. La barre latérale rétractable remplace la proposition initiale de navigation horizontale. | 19, 34, 15–17 |
| 21, 29, 33 | Réunir les sessions par projet et conserver les filtres par date et harness. Rechercher un événement avec ou sans titre de session. | 23, 27, 28 |
| 11–13, 23–24, 27, 32, 41, 44, 49 | Remonter d’un constat aux preuves, expliquer le coût potentiel et mesurer les changements. Ouvrir la configuration sur demande, laisser la modification à l’utilisateur. Conserver A/B/C parmi les comparaisons avancées. | 19, 29–31 |
| 28, 34, 42 | La collecte des corrections et la mise à jour en direct sont deux options indépendantes. Le direct n’est proposé qu’en mode détaillé. | 32, 33 |
| 31, 50–51 | Transférer les réglages seuls. Protéger les gains déjà mesurés et vérifier le parcours complet avant distribution. | 21, 22, 18 et critères communs |

## Performance et vérification

Ces exigences s’appliquent à chaque livraison. Conserver les bénéfices de l’index local, de l’import incrémental et de la lecture différée des diffs. Les [mesures antérieures](PLAN.md#tâche-10) servent de référence sur leur jeu d’essai, sans extrapolation aux grandes sessions.

| Situation | Vérification à reproduire |
| --- | --- |
| Démarrage avec index | Sur la même machine et les mêmes journaux fictifs, reprendre les cinq paires à froid et à chaud du [protocole](docs/usage.md#vérification). Viser une médiane à chaud inférieure à une seconde jusqu’à l’accueil utilisable. Publier les cinq valeurs et le contexte de mesure. |
| Import sans changement | Zéro octet de journal relu à chaud et lors d’**Actualiser** à périmètre inchangé. Changer une source indépendante ne relit pas les autres bibliothèques. Vérifier la parité avec un import complet. |
| Grande session | Générer au moins 50 000 événements fictifs avec pauses et chevauchements. Mesurer premier affichage, délai de réponse au zoom et au déplacement, et mémoire maximale avant/après sur la même machine. Le lecteur accepte de nouvelles actions pendant le chargement, sans attendre tout le journal ni construire une ligne graphique par événement. |
| Repos | Direct coupé, après stabilisation, contrôler les compteurs d’accès et de réveils applicatifs. Aucune interrogation périodique ni lecture de journal en arrière-plan. Hooks désactivés, aucun travail ajouté au harness. |
| Détail et confidentialité | Ouvrir un seul diff, revenir à la sélection, invalider une source puis vider le cache. Vérifier les lectures, la disparition des résultats périmés et l’absence de contenu sensible dans l’index et l’export. |

Pour chaque parcours, ajouter des [tests E2E GPUI](src/ui/sessions/interaction.rs) au clavier et à la souris sur données fictives, à 820 × 480 et dans les deux thèmes. Depuis Windows, itérer avec `.\scripts\check.ps1 -E2e`, puis vérifier Rust avec `.\scripts\check.ps1` et les changements d’interface avec `.\scripts\check.ps1 -Ui`. Résumer les résultats en texte. Aucun journal personnel ni capture d’écran.

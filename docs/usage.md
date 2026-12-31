# Utiliser AgentReplay

Après l’[installation sous WSL](../README.md#installing-on-wsl), lance `agent-replay`. L’accueil affiche la dernière session de chaque bibliothèque. Codex regroupe Desktop et CLI. Antigravity regroupe l’application, la CLI et l’IDE. Clique sur une session pour ouvrir **Synthèse**, même si elle ne contient aucune édition. **Modifications** ouvre la dernière édition depuis l’accueil. Le diff reste sur disque jusqu’à sa consultation.

L’accueil et la liste réservent jusqu’à deux lignes au nom de la session. Le titre reste dans l’en-tête de la fiche quand tu changes d’onglet ou filtres la liste. Pour lire un nom long en entier, survole le titre dans la fiche ou dans l’en-tête d’une colonne de comparaison, ou place le focus dessus avec Tab.

Dans chaque bibliothèque, **Rechercher un titre** filtre les noms sans tenir compte de la casse ni des accents français. Entrée ouvre le premier résultat. **Effacer** rétablit la liste sans changer le fil ouvert. Deux sessions de même nom conservent chacune leur ligne. Si aucun titre n’est disponible, la date d’activité sert de repère. Sans date, la ligne indique « Session sans titre ».

Pour Codex, AgentReplay reprend le dernier nom valide associé à l’identifiant du fil dans [`session_index.jsonl`](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/session_index.rs) du même profil. **Actualiser** récupère les renommages sans vider le cache. Si tu limites l’import à un fichier ou au sous-dossier `sessions`, le lecteur ne remonte pas au profil. Pour inclure les noms, indique le dossier `.codex` avec `--codex`.

En l’absence de nom dans cet index, le lecteur conserve le titre du journal Codex (`thread_name` ou `title`) et ses renommages valides.

- **Copilot CLI** reprend les [titres du journal](https://github.com/microsoft/copilot-sdk/blob/main/docs/features/streaming-events.md) et les [renommages](https://github.com/rajbos/ai-engineering-fluency/blob/main/docs/COPILOT-CLI-FORMAT-CHANGES.md) confirmés. À défaut, le champ `summary` de [`workspace.yaml`](https://github.com/microsoft/What-I-Did-Copilot/blob/main/docs/architecture.md) fournit le nom si l’identifiant correspond.
- **Claude Code** privilégie le [titre personnalisé](https://github.com/anthropics/claude-code/issues/89857) du fichier `custom-title.json` ou du journal. À défaut, le lecteur reprend le dernier [titre automatique](https://github.com/anthropics/claude-code/issues/85404) du fil.
- **Antigravity** doit être détecté sur le système du journal. AgentReplay lit les titres en une requête par [base locale](https://github.com/google-antigravity/antigravity-cli/issues/1629) concernée. Si un nom manque, il vérifie l’[annotation](https://github.com/Jabir-A-H/antigravity-move-chat-to-projects) de la conversation. Sans détection, y compris avec des chemins explicites, les journaux restent consultables sans lecture des bases ni des annotations.

Pour inclure les fichiers de titres de Copilot CLI et Claude Code, indique le dossier qui contient le journal. **Actualiser** récupère les renommages même si le journal n’a pas changé. Aucun message ou nom de fichier ne sert à deviner un titre. L’identifiant reste accessible dans **Contexte** et apparaît sous le titre dans la liste si le fil a des éditions.

L’application suit le fuseau du système au lancement, avec le décalage en vigueur à la date de chaque événement. Sous WSL, c’est le fuseau de la distribution Linux. L’accueil, la liste des sessions et la timeline indiquent le fuseau utilisé. Si la détection échoue, l’application affiche « UTC (fuseau inconnu) ».

L’activité d’un sous-agent compte pour la date de sa conversation parente. **Actualiser** (Ctrl+R) vérifie les quatre bibliothèques depuis l’accueil ou la bibliothèque ouverte depuis son onglet. La sélection suit le fil et l’édition après un reclassement. Si l’édition disparaît, le lecteur revient à **Synthèse**. Les fils retirés quittent la comparaison.

Tab et Maj+Tab déplacent le focus entre les commandes, les listes et les zones de lecture. Dans une liste, utilise les flèches haut et bas, Début, Fin ou les touches de défilement par page. Entrée ou Espace ouvre le sous-agent ou coche le fil à comparer. Dans un diff, les flèches permettent aussi de faire défiler le code horizontalement.

## Rechercher dans les sessions

**Ctrl+K** ouvre la recherche dans toutes les bibliothèques du [périmètre d’import](#choisir-les-journaux-à-ouvrir). Saisis un titre, un projet, un nom de fichier modifié, un skill ou un serveur MCP. La recherche inclut les règles du document de consignes déjà ouvert pour le fil courant. Elle n’ouvre aucun autre document.

Choisis **Inclure les journaux** pour chercher aussi dans les commandes, les erreurs, les fichiers mentionnés par les outils et les conversations. Les résultats s’ajoutent au fil de la lecture. **Annuler** l’interrompt. Si une source est incomplète ou si une étape atteint 200 résultats, précise ta recherche. Chaque modification de la requête et chaque actualisation avec **Ctrl+R** ramènent la recherche aux métadonnées.

Utilise ↑ et ↓ puis **Entrée**, ou clique sur un résultat. Le type, la bibliothèque et l’identifiant du fil distinguent les homonymes. **Échap** ferme la recherche ou revient à la vue de départ après consultation. La requête et les extraits restent en mémoire le temps de la recherche et ne rejoignent pas l’index.

## Projets

Ouvre **Projets** pour retrouver le travail d’un même dossier dans les quatre bibliothèques. Les sessions sont rangées par dernière activité, de la plus récente à la plus ancienne. Chaque ligne indique le fil, les dates connues, le harness, le système d’origine et la source du rattachement. Les éditions et les tokens concernent le fil principal. Un tiret indique une valeur inconnue et un astérisque une mesure partielle.

Sélectionne un projet à gauche, puis un harness et, si nécessaire, une ou deux dates au format `AAAA-MM-JJ`. Les journées sont incluses dans le fuseau affiché. Une session commencée la veille reste visible si son activité atteint la période. Les sessions sans date figurent en fin de liste ou sont signalées à part quand une borne est active. **Réinitialiser** retire tous les filtres.

Clique sur une session ou sélectionne-la avec les flèches et appuie sur Entrée. Depuis **Synthèse**, ouvre les [sous-agents](#sous-agents-en-parallèle) ou consulte **Modifications** et les [règles](#règles-et-contrôles) d’une édition. **← Sous-agents** revient à l’arbre. **← Projets** retrouve les filtres et la position de lecture. Échap remonte aussi d’un niveau après avoir fermé le détail actif.

La liste affiche le nom du dossier et son chemin en plus petit. Sélectionne une ligne pour lire un chemin long en entier. Le compteur indique le nombre de worktrees distincts. Chaque session issue d’un worktree porte son identifiant.

Les worktrees Codex situés dans `.codex/worktrees/<id>/<projet>` rejoignent le projet du même nom si une seule racine correspond dans le dossier utilisateur. Si aucune racine ne correspond, ils apparaissent ensemble sous le premier chemin de worktree par ordre alphabétique. Si plusieurs racines correspondent, elles et leurs worktrees restent séparés. Les worktrees Claude Code sous `<projet>/.claude/worktrees/<id>` rejoignent directement le projet parent.

Le rattachement utilise les chemins absolus des métadonnées. Codex et Claude Code utilisent `cwd`, Copilot CLI privilégie `context.gitRoot` puis le dossier de lancement, et Antigravity utilise `workspaceRoot` quand il est présent. AgentReplay ne cherche pas la racine sur le disque. Les chemins cités dans les conversations ne servent pas au rattachement.

Dans **Sans projet**, ouvre une session dont la racine manque ou dont les sources se contredisent. **Modifier le projet…** permet de choisir une racine connue ou de laisser le fil sans projet. **Automatique** retire la correction. Le fichier local `projects.json` se trouve à côté de `appearance.json`. Il reste indépendant du cache et des préférences exportables. La correction conserve l’identité et les provenances du fil.

## Optimisation

Dans **Optimisation**, choisis un projet, un harness et une période, puis clique sur **Analyser**. Les filtres sont partagés avec **Projets**. L’analyse relit uniquement les sources sélectionnées. Déplie une extension, puis une session. Entrée ou un clic sur une preuve ouvre le fil à l’événement indiqué. **Retour** ou Échap rétablit les résultats et les filtres. Relance l’analyse après une actualisation ou un changement de filtre.

Les annonces, les chargements et les appels sont comptés séparément. Une annonce seule ne permet pas de conclure à zéro appel. Si deux sessions sans appel comportent chacune un seul chargement mesuré à 300 tokens, éviter ces deux chargements représenterait au plus 600 tokens de contexte. Une extension rarement invoquée peut rester indispensable.

Les détecteurs v2 repèrent les délais dépassés sur code structuré comme `ETIMEDOUT`, les refus bloquants et les réussites liées à une tentative antérieure du même échange et du même fil. Un motif devient récurrent dès deux sessions distinctes. Les résultats indéterminés restent hors du dénominateur. Les durées et coûts en tokens affichent leur couverture. Ils ne mesurent aucun gain.

Un export OpenTelemetry peut compléter les mesures d’un appel identifié dans le même fil. Si une opération risque de faire doublon faute d’identifiant, l’analyse conserve le journal natif et signale la couverture partielle.

Pour consulter les réglages, saisis le chemin local absolu d’un fichier texte de 256 Kio au plus, puis clique sur **Lire le fichier**. La lecture ignore les références dans le contenu et refuse les liens. Aucun réglage n’est modifié.

## Repères de correction

Dans la synthèse d’un fil, clique sur **Repères**. Tu peux **Marquer manuellement** l’événement au curseur, y compris sans hook. Pour revenir à un événement, clique sur son numéro. Pour une détection, examine les étapes puis choisis **Confirmer** ou **Écarter**. Tu peux annuler ce choix. Une répétition peut être volontaire et la chronologie seule ne permet pas d’attribuer un échec au compactage.

### Autoriser un hook pour Claude Code, Codex ou Copilot CLI

Aucun hook n’est installé ou autorisé par défaut. Le mode détaillé et la restauration des préférences ne transmettent aucune autorisation. La collecte requiert une session principale native sous Linux ou WSL et Python 3 dans le même environnement que le lecteur. Les exports seuls, les chemins Windows natifs et les répertoires ambigus restent incompatibles.

1. Ouvre **Repères** et vérifie l’outil et le répertoire exact affichés. Chaque autorisation vaut pour ce couple uniquement, indépendamment des rattachements manuels et des regroupements de worktrees. Pour Copilot CLI, lance la session à la racine Git si le journal fournit cette racine.
2. Clique sur **Activer** pour chaque événement souhaité. AgentReplay ne modifie aucun fichier de configuration de l’outil.
3. Place [claude-hook.py](../scripts/claude-hook.py) dans un emplacement de confiance. Le même script sert aux trois outils. Ajoute la commande choisie aux réglages locaux du projet en conservant les entrées existantes. Adapte le chemin absolu et garde ces réglages personnels hors du dépôt partagé.
4. Vérifie que ta version de l’outil reconnaît le hook et approuve la commande si nécessaire. Après la session, actualise la bibliothèque et ouvre **Repères**. **Relire** recharge les relevés pour le journal affiché.

| Ce que le lecteur vérifie | Claude Code | Codex | Copilot CLI |
| --- | --- | --- | --- |
| Échecs identiques successifs, réussite liée si attestée, échec après compactage | `PostToolUseFailure` | `PreToolUse` | `postToolUseFailure` |
| Nouvelle édition du même fichier, annulation ou remplacement du travail d’un sous-agent | `PostToolUse` | `PostToolUse` | `postToolUse` |
| Deux demandes consécutives identiques dans le fil principal | `UserPromptSubmit` | `UserPromptSubmit` | `userPromptSubmitted` |

#### Claude Code

Exemple de [hook asynchrone](https://code.claude.com/docs/en/hooks) dans `.claude/settings.local.json` pour les échecs. Pour un autre événement, change la clé en gardant la commande sans argument. Les installations Claude Code existantes restent valides.

```json
{
  "hooks": {
    "PostToolUseFailure": [{
      "hooks": [{
        "type": "command",
        "command": "python3 -IS /chemin/absolu/claude-hook.py",
        "async": true,
        "timeout": 2
      }]
    }]
  }
}
```

#### Codex

Exemple de [hook Codex](https://developers.openai.com/codex/hooks/) dans `.codex/hooks.json`. Garde l’argument `codex` pour les trois événements. Pour les échecs, `PreToolUse` relève le début de l’appel. Seul un résultat d’échec attesté dans le journal peut déclencher le repère. Un appel interrompu sans résultat reste inconnu.

```json
{
  "hooks": {
    "PreToolUse": [{
      "hooks": [{
        "type": "command",
        "command": "python3 -IS /chemin/absolu/claude-hook.py codex",
        "async": true,
        "timeout": 2
      }]
    }]
  }
}
```

#### Copilot CLI

Exemple de [hook natif Copilot CLI](https://docs.github.com/en/copilot/reference/hooks-reference) dans `.github/hooks/agent-replay.json`. Reprends le nom exact de l’événement **à deux endroits**, dans la clé et en dernier argument de la commande. Copilot CLI attend la fin de la commande locale, avec un délai maximal de deux secondes dans cet exemple. Le script fonctionne même si AgentReplay est fermé.

```json
{
  "version": 1,
  "hooks": {
    "postToolUseFailure": [{
      "type": "command",
      "bash": "python3 -IS /chemin/absolu/claude-hook.py copilot postToolUseFailure",
      "timeoutSec": 2
    }]
  }
}
```

### Vérifier la couverture et arrêter la collecte

Le lecteur affiche les bornes des relevés rapprochés, sans supposer de continuité entre elles. Un dépôt manquant, hors période ou ambigu ne fournit aucune preuve.

- Avec un identifiant d’appel unique, le lecteur accepte un écart maximal de 30 secondes avec le résultat, ou avec le début de l’appel pour `PreToolUse`. Si Copilot CLI omet cet identifiant, il faut un seul résultat du bon type à une seconde près dans la session, sous-agents compris.
- Une demande doit être unique à cinq secondes près. Le lecteur privilégie les événements `user_message` quand Codex journalise aussi une copie du message.
- Une annulation exige deux éditions confirmées du même fichier et des diffs exactement inverses. Pour un remplacement par le parent, le passage issu du sous-agent doit correspondre au passage remplacé, positions et contexte compris. Une proposition Codex confirmée sans numéros de lignes ne permet de repérer que la reprise du fichier.

**Suspendre** arrête les nouveaux dépôts. **Reprendre** ouvre une nouvelle période. **Retirer** révoque l’autorisation. Supprime ensuite la commande dans les réglages de l’outil pour arrêter aussi les lancements de Python. Les relevés précédents restent lisibles.

Les fichiers restent dans `$XDG_CONFIG_HOME/agent-replay/hooks/` ou `~/.config/agent-replay/hooks/`. Les autorisations par répertoire et par période sont séparées dans `claude.json`, `codex/codex.json` et `copilot/copilot.json`. Le script lit l’entrée standard en mémoire (1 Mio au maximum). Il dépose seulement la date, le type et, si disponible, l’identifiant d’appel. Le nom du fichier contient le début de la période et l’identifiant de session. Chaque fichier JSONL est limité à 4 Mio. Le lecteur traite au plus 16 Mio par session en privilégiant les dernières périodes. Le script ne contacte aucun service et ne lit aucun journal. Les annotations `annotations-*.json` associent des références locales aux choix humains, hors index et hors export.

**Optimisation** présente les détections et les marquages manuels par session. **Avant/après** compte une seule fois chaque événement cible confirmé du fil principal. Les marques libres restent séparées. La mesure est inconnue sans relevé rapproché, en cas de couverture partielle ou tant qu’un repère du fil reste à qualifier. L’écart exige les mêmes hooks observés des deux côtés.

## Timeline en temps actif

Depuis l’accueil, **Timeline** ouvre la dernière session en entier. Dans une bibliothèque, ouvre **Synthèse**. **Contexte** conserve la liste des modèles, skills, serveurs MCP et outils. Pour essayer le parcours, lance `agent-replay --copilot tests/fixtures/timeline/events.jsonl`.

Les pistes et la liste suivent le même intervalle. **Pistes** (D) déplie les outils, skills, appels MCP et sous-agents et affiche le relevé de contexte au curseur. La courbe utilise les relevés d’occupation disponibles. Survole un repère ou parcours les événements avec les flèches. Un clic ou Entrée ouvre le détail ou le diff. **← Timeline** ou Échap revient au même zoom. Les événements sans date restent accessibles par leur position dans la vue **Tout**.

En **Mode simple**, la date indique le début de la session et le temps écoulé depuis, par exemple « 16 déc. 2026 · il y a 2 h ». Si le début manque, la timeline utilise le premier événement daté. Dans l’historique, retrouve ta demande sous **Vous**, puis les actions par catégorie et la réponse finale si le journal la confirme. Les lectures, recherches ou commandes d’un échange sont comptées ensemble par type, même si elles alternent. Les chevrons révèlent les actions, messages intermédiaires et erreurs sans déplacer le curseur. **Lire la suite** développe un message sur place.

Pour comprendre un compactage, clique sur **◇ Compactage** puis remonte le fil avec ←. Survole une ligne ou utilise Tab pour lire son heure sans changer la sélection. Une date sépare les journées locales. Si la demande précède l’intervalle, **Avant la période** la rappelle sans l’inclure dans les comptes. Clique sur une édition pour ouvrir son diff puis appuie sur Échap pour retrouver ta position.

Chaque sous-agent garde sa branche. Les refus bloquants, compactages et changements de modèle restent visibles. **Historique partiel** indique qu’une information manque. Le **Mode détaillé** affiche les heures précises avec décalage, les outils, identifiants, mesures et sources disponibles. Il regroupe les actions consécutives de même type et replie le bloc à partir de cinq groupes. **Voir le journal technique** affiche aussi les événements inconnus et les mises à jour de compteurs. Le texte des échanges reste en mémoire pendant la consultation, hors index, préférences et export.

| Action | Souris | Clavier |
| --- | --- | --- |
| Zoomer sur une cible | Double clic ou Ctrl+molette | + et − |
| Déplacer la vue | Glisser sur les pistes ou cliquer sur ‹ et › | Page précédente et Page suivante |
| Retrouver toute la session | Tout | 0 |
| Rejoindre le compactage suivant | ◇ Compactage | M |
| Alterner entre échanges et journal technique | Voir le journal technique ou Voir les échanges | J |
| Passer du temps actif au temps réel et inversement | Temps réel ou Temps actif | T |
| Délimiter une période | Début puis flèches ou repère de fin | Espace puis flèches |
| Retenir A et choisir B | Comparer puis Début sur la seconde période | C puis Espace et flèches |
| Annuler la sélection | Annuler | Échap |

Une période **[début, fin[** inclut le début et exclut la fin. Les compteurs portent sur les événements datés. Les durées suivent les instants d’origine, même lors d’un changement d’heure. Aucun coût global n’est réparti entre les périodes. La comparaison de périodes reste indépendante du protocole A/B/C de **Statistiques**.

Les temps de travail des fils se recouvrent parfois. Chaque seconde compte une fois, même si deux outils tournent ensemble. Les repères de pause conservent les bornes des attentes de validation attestées et des interruptions entre tours. Un outil actif reste compté. Une durée partielle ne couvre que les intervalles établis. Quand aucune paire de bornes n’est exploitable, le temps actif reste inconnu. Un silence du journal ne prouve aucune pause.

La timeline relit à la demande les journaux du fil et de ses sous-agents. Pour un fil Copilot présent à la fois dans un journal natif et dans un export, elle privilégie le journal natif. Pour les fils disponibles uniquement via OpenTelemetry, elle rapproche les spans des exports du périmètre et affiche une couverture partielle.

### Sous-agents en parallèle

Ouvre **Sous-agents** dans la session. Chaque ligne associe un agent à sa piste sur l’axe de la timeline, avec le même zoom et le même curseur. Les barres indiquent les intervalles actifs attestés. Une ligne sans barre peut contenir des événements datés sans durée mesurable.

Clique sur une piste ou sélectionne une ligne avec ↑ et ↓ puis appuie sur Entrée. Tu retrouves le contexte, les outils, les erreurs et les modifications du fil. **← Sous-agents** revient à l’arbre. Ouvre **Fil principal** pour retrouver la position initiale de la timeline. Utilise **Replier** et **Déplier** ou les flèches ← et → pour masquer ou afficher une branche.

**Fil seul** présente les compteurs propres. **Cumul** (C dans l’arbre) inclut les descendants de la branche sélectionnée, même repliée. Les tokens additionnent entrées et sorties. Un tiret indique une valeur inconnue, un astérisque ou la mention « partiel » une couverture incomplète. Quand le journal fournit seulement un total susceptible d’inclure les enfants, le cumul de tokens reste indéterminé. Un fil sans parent identifiable figure séparément dans la liste des sessions et conserve ses descendants attestés.

Essaie `agent-replay --copilot tests/fixtures/parallel/events.jsonl`. Les trois sous-agents travaillent de 10 h à 10 h 10. **Union** compte dix minutes pour la session. **Cumul des fils** additionne les trois durées et donne trente minutes. Les 150 tokens connus forment un cumul partiel car le troisième agent n’a aucun relevé de consommation.

### Répartition du contexte

Lance `agent-replay --copilot tests/fixtures/context/events.jsonl` pour essayer la [trace fictive](../tests/fixtures/context/events.jsonl). Sous le curseur, la date est celle du dernier relevé applicable au fil sélectionné. La courbe s’interrompt à chaque compactage ou changement de modèle. Avant le premier relevé daté et après une rupture sans nouveau relevé, l’occupation reste inconnue.

Ouvre **Répartition** (I). Les flèches gauche et droite changent d’événement. **Initial** (Début) rejoint le relevé que la source identifie comme initial. Le pic porte sur les relevés observés du fil entier. Les compteurs de consommation des tours et de la session restent séparés.

Dans l’exemple, le [relevé Copilot](https://github.com/microsoft/copilot-sdk/blob/main/docs/features/streaming-events.md) indique 85 000 tokens sur 100 000. Le système, la conversation et les définitions d’outils en expliquent 60 000. Il reste donc 25 000 tokens non attribués et 15 000 disponibles. Sans capacité compatible dans le même relevé, le lecteur masque le pourcentage et la place disponible.

Déplie une catégorie et ouvre son événement source. Entrée déplie la première catégorie, puis ouvre sa contribution la plus volumineuse. **← Répartition** ou Échap retrouve le même fil et le même instant. Les lignes **Événements** couvrent les éléments documentés depuis la dernière rupture. Leurs volumes peuvent déjà faire partie du relevé. Un outil disponible ou une consigne trouvée ne prouvent pas leur présence dans le contexte.

Un total partiel ne cumule que les valeurs observées de la catégorie. Quand seul le texte est disponible, le lecteur estime sa taille en divisant le nombre d’octets UTF-8 par quatre, arrondi au supérieur. Cette approximation dépend du texte et du modèle. Elle n’entre ni dans l’occupation ni dans le calcul du reste.

**Compactage** rejoint la prochaine rupture de ce type dans le fil. La comparaison distingue les volumes déclarés lors du compactage des relevés voisins datés. Elle affiche les [tours comparables](#compactages), les erreurs et les relectures attestées entre compactages. Une relecture correspond ici à deux appels Copilot `view` réussis sur le même chemin dans ce fil. **Règles** ouvre l’édition sélectionnée ou, sur le compactage, la première édition datée qui le suit avant le prochain compactage. Une baisse du volume ne prouve aucune perte de consigne.

## Index local

Au premier lancement, AgentReplay lit les journaux et crée un index par bibliothèque dans `$XDG_CACHE_HOME/agent-replay/` ou, par défaut, dans `~/.cache/agent-replay/`. Ces fichiers contiennent les chemins locaux des sources, les identifiants des fils et des appels à rapprocher, les titres explicites, les dates, les indicateurs, les noms de fichiers affichés et les repères des éditions. Sans identifiant d’appel, une empreinte permet de retrouver l’édition. L’index exclut les prompts, raisonnements, commandes, sorties brutes, contenus de fichiers et diffs.

Au lancement et avec **Actualiser**, AgentReplay recherche les sources du périmètre courant et vérifie leurs métadonnées. Il relit en entier chaque journal ajouté ou modifié et réutilise les données des journaux inchangés. Si une écriture s’arrête au milieu d’une ligne, la prochaine actualisation prend en compte la ligne terminée. Les sources disparues, illisibles ou exclues ne contribuent plus aux sessions.

Les exports OpenTelemetry sont traités ensemble. Si l’un d’eux change, AgentReplay relit ce groupe pour rapprocher les opérations réparties entre fichiers et éliminer les doublons. Une opération sans rattachement certain reste sans attribution.

Si l’index est absent, endommagé ou incompatible, AgentReplay le reconstruit à partir des seules sources autorisées. Si le cache est inaccessible, la lecture directe et l’ouverture des diffs restent possibles. L’accueil signale les problèmes de cache séparément des avertissements d’import.

Dans **Accueil**, **Vider le cache** retire les index des quatre bibliothèques et leurs fichiers temporaires. Le vidage attend la fin des actualisations en cours dans cette fenêtre. Les sessions restent consultables. Les journaux, les préférences et les fichiers de compilation sont conservés. Si le vidage échoue, des données peuvent subsister. Vérifie les droits du dossier ou attends la fin d’un import dans une autre instance avant de réessayer. **Actualiser** ou un nouveau lancement peut recréer les index.

Ouvrir une édition depuis l’accueil ou **Modifications** lance la lecture de son diff. Si le journal a changé ou disparu depuis l’import, le lecteur signale que le diff est indisponible. Utilise **Actualiser** pour retrouver les éditions encore accessibles.

## Choisir les journaux à ouvrir

Par défaut, AgentReplay cherche les [sessions Codex](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/recorder.rs) dans `~/.codex/sessions` et `~/.codex/archived_sessions`, et les [sessions Copilot CLI](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference) dans `~/.copilot/session-state`. Les variables `CODEX_HOME` et `COPILOT_HOME` remplacent les dossiers de base. Si `COPILOT_OTEL_FILE_EXPORTER_PATH` est définie, l’application lit aussi cet [export OpenTelemetry](https://docs.github.com/en/copilot/reference/enterprise-administrators/opentelemetry-reference).

Sous WSL, AgentReplay examine aussi les dossiers `.codex`, `.copilot`, `.claude` et `.gemini` de ton profil Windows, quel que soit le dossier de lancement. Les deux comptes peuvent avoir des noms différents. L’application utilise les chemins de profil transmis par Windows (`USERPROFILE`, `LOCALAPPDATA`, `APPDATA` ou l’entrée personnelle `Microsoft/WindowsApps` du `PATH`). Elle ne parcourt pas les autres comptes et ne lance aucun outil.

Sur **Accueil**, **Installé** indique où un exécutable a été repéré et **Journaux** où des traces sont lisibles. Sous WSL, la détection des exécutables se limite aux profils identifiés et aux emplacements système usuels. Un outil installé peut afficher **Aucune session**. Les journaux restent consultables après sa désinstallation. La mention à côté de la session, par exemple **Codex CLI · Windows**, indique d’où viennent les traces de ce fil. Elle ne permet pas de savoir sur quel système l’agent a travaillé. Chaque sous-agent garde sa propre provenance.

Une conversation copiée dans les deux profils apparaît une fois avec **WSL + Windows**. **Actualiser** reprend la détection et conserve la sélection si une copie reste disponible. Si le profil Windows est inaccessible ou si les indices manquent ou se contredisent, l’accueil le signale et les sessions WSL restent disponibles. Reconnecte le lecteur puis actualise, ou indique les chemins au lancement.

**Système inconnu** signifie qu’un chemin explicite ne permet pas d’établir sa provenance. Cette mention reste visible si une autre copie du même fil vient d’un système identifié.

Pour limiter la lecture à certains fichiers, indique leurs chemins au lancement. Chaque option peut se répéter. Dès que tu en utilises une, la recherche des journaux et la détection des installations sont désactivées pour les quatre onglets, y compris après **Actualiser**.

| Option | Sources acceptées |
| --- | --- |
| `--codex` | Fichier JSONL, dossier daté, dossier de sessions ou dossier `.codex`. Dans un dossier, le lecteur recherche les fichiers `rollout-*.jsonl`. Pour une [sortie de `codex exec --json`](https://developers.openai.com/codex/noninteractive/), indique le fichier directement. |
| `--copilot` | Fichier `events.jsonl`, dossier de la session ou dossier `session-state`. |
| `--otel` | Export JSONL contenant des spans Copilot ou des lots OTLP JSON avec `resourceSpans`. Pour une trace répartie sur plusieurs fichiers, répète l’option. |
| `--claude` | Journal JSONL de [Claude Code](https://code.claude.com/docs/en/how-claude-code-works), dossier de projet ou répertoire `~/.claude/projects/`. |
| `--antigravity` | Fichier `transcript.jsonl`, dossier de conversation, dossier `brain` ou racine [Antigravity](https://antigravity.google/docs/hooks/). |

Au démarrage normal, un exécutable repéré dans le `PATH` ou un emplacement d’installation connu suffit pour afficher le logo et le nom de l’outil. Un logo grisé reste accessible au clavier et à la souris. Tu peux donc consulter les journaux d’un outil désinstallé. AgentReplay ne lance aucun de ces outils.

Exemples à exécuter depuis la racine du dépôt avec les journaux fictifs inclus.

```bash
agent-replay --codex tests/fixtures/codex --codex tests/fixtures/codex/exec.jsonl
```

```bash
agent-replay --copilot tests/fixtures/copilot --otel tests/fixtures/copilot/otel.jsonl
agent-replay --claude tests/fixtures/claude --antigravity tests/fixtures/antigravity-cli
```

Les chemins WSL et les chemins Windows absolus avec lettre de lecteur sont acceptés. Avec `--codex`, l’application s’ouvre sur Codex. Inclus les journaux des sous-agents pour les retrouver dans la conversation parente. Un sous-agent sans parent connu reste consultable séparément.

Pour Copilot, le lecteur rapproche le journal et les exports par identifiant de session. À défaut, il utilise le `traceId` uniquement si la trace correspond à une seule session. Il ignore les exports de métriques et les lignes vides, et signale les lignes JSON invalides ou supérieures à 8 Mio.

### Claude Code et Antigravity

Claude Code range les journaux dans `~/.claude/projects/<projet>/`. Pour retrouver les sous-agents, inclus le dossier `<session>/subagents/`. Le lecteur utilise les identifiants de session et d’agent et le marqueur `isSidechain`. Un résultat positif associé à un appel d’édition confirme le changement. Le diff provient des blocs valides de `toolUseResult.structuredPatch`. Les tokens en entrée correspondent à `input_tokens`, hors compteurs de cache. Un astérisque indique que des tokens lus ou écrits en cache sont exclus du total.

Pour Antigravity, AgentReplay recherche `brain/<conversationId>/.system_generated/logs/transcript.jsonl` sous `~/.gemini/antigravity`, `~/.gemini/antigravity-cli` et `~/.gemini/antigravity-ide`. L’origine dépend du chemin. Un fichier isolé sans identifiant reçoit une empreinte qui change si son contenu change. Seul un lien explicite avec la conversation racine rattache un sous-agent.

Le format des [étapes Antigravity](https://harnessnotes.com/session-transcripts/format?harness=antigravity-cli) varie selon la version. Le lecteur compte les appels de `PLANNER_RESPONSE`. Il confirme une édition si un seul appel d’écriture est suivi à l’étape suivante d’un `CODE_ACTION` du modèle terminé sans erreur. Il affiche un diff si le résultat contient un champ `diff` unifié valide. Sans cette preuve, le contenu demandé à l’outil ne sert jamais à reconstruire le fichier. Les tokens fournis restent partiels. Certaines installations ne produisent aucun journal lisible.

## Retrouver une modification

L’en-tête indique le modèle du fil ouvert. Si le journal en mentionne plusieurs, il les affiche tous. Dans **Synthèse**, ouvre **Contexte** pour retrouver les modèles, les outils, les skills et les serveurs MCP.

Dans **Sous-agents**, le modèle figure sous le nom de chaque agent. La liste donne un aperçu des fichiers modifiés, les tokens consommés (entrées et sorties du fil) et le nombre d’éditions. Un tiret indique une consommation inconnue et un astérisque un total partiel. Ouvre un sous-agent pour consulter ses modifications et ses statistiques.

Dans **Modifications**, passe d’une édition à l’autre pour lire les diffs. **Appel** situe le début de l’édition. **Confirmation** indique que le lecteur n’a pu rattacher que le résultat. Selon le journal, tu verras aussi le tour, l’heure, le modèle, l’outil, le dernier volume de contexte connu et les skills invoqués dans ce tour depuis le dernier compactage.

Le lecteur affiche uniquement les changements attestés. Si le journal contient un chemin sans diff, il affiche le nom du fichier. Il ne consulte pas le dépôt pour compléter le code manquant. L’aperçu se limite à 2 000 lignes et 4 096 octets par ligne. Les lignes longues se poursuivent après le signe ↳.

Avant de partager une capture, vérifie les diffs. Ils peuvent contenir du code sensible et des chemins locaux.

## Statistiques et comparaison

**Synthèse** présente la durée active, les tokens consommés, le pic de contexte et sa capacité connue, les compactages et les erreurs du fil ouvert. La timeline de la session inclut aussi l’activité des sous-agents. Clique sur la valeur des compactages pour retrouver leur état. Survole une mesure ou utilise Tab pour lire sa valeur exacte avec son unité. Les écarts sont calculés avant arrondi.

**Mode détaillé** déplie les pistes et les mesures sous la timeline. Chaque sous-agent a sa propre durée active et son compteur de tokens. Le cumul inclut le fil principal et tous ses descendants. Reviens au **Mode simple** pour les replier sans déplacer le curseur. Ce choix s’applique aux quatre bibliothèques et reste local. Dans **Couleurs**, choisis l’indicateur avec les flèches puis une teinte. **Neutre** retire ce choix pour le seul indicateur affiché. Les valeurs inconnues restent neutres.

Le taux d’échec porte sur les appels terminés identifiés du fil. Le cache rapporte les entrées réutilisées aux entrées totales compatibles de Codex. L’application additionne les entrées et les sorties une seule fois. La fréquence indique le nombre de compactages pour cent tours. Si la base manque, est nulle ou incertaine, le taux reste indisponible. Les temps d’outils et d’attente regroupent séparément les intervalles attestés qui se chevauchent.

La fiche **Statistiques** affiche la durée observée, les tokens entrants et sortants et les erreurs du fil sélectionné. Les compteurs du parent excluent les sous-agents. Un tiret indique une valeur inconnue et un astérisque un total partiel. Les décomptes de lignes couvrent les diffs disponibles avant la limite d’aperçu.

Pour comparer plusieurs sessions, clique sur **Comparer…**, ajoute les fils qui t’intéressent puis clique sur **Terminer**. La première colonne reste la référence. **Modifier…** rouvre la sélection et **Quitter** ramène à la fiche. Échap ferme d’abord le sélecteur en conservant les choix, puis quitte la comparaison.

Les écarts se calculent par rapport à la référence. Ils restent vides si une mesure manque, si elle est partielle ou si tu compares un fil principal à un sous-agent. Les tours ne sont comparables qu’entre fils du même outil et du même type de source. Les conventions de comptage des tokens de Claude Code et d’Antigravity empêchent aussi de calculer leurs écarts avec les autres outils. Le lecteur rapproche les appels par identifiant et évite de cumuler deux relevés de la même consommation.

### Comparer avant et après un changement

Dans **Statistiques → Comparer…**, choisis **Libre** pour sélectionner des fils ou **Avant/après** pour comparer deux périodes. Le mode détaillé donne aussi accès à **Protocole A/B/C** après la sélection de deux autres fils. Tab et Entrée permettent de changer de protocole en gardant le repère et la sélection. Seul A/B/C utilise un rapport.

1. Nomme le changement et indique sa date, par exemple `2026-12-10T12:00:00Z`. Une date seule correspond à minuit UTC. **Enregistrer** lance la comparaison. Utilise **Modifier** pour corriger le repère ou **Nouveau** pour en ajouter un.
2. Vérifie le projet, le harness, le modèle et le type de fil. **Précédent** et **Suivant** parcourent les combinaisons présentes. Un modèle multiple ou inconnu, un projet ambigu ou plusieurs sous-agents correspondants dans une session ne permettent pas de lui attribuer une valeur unique.
3. Si nécessaire, borne le début de la période avant et la fin de la période après, en jours locaux inclus, puis clique sur **Comparer**. Seules les sessions entièrement dans la période comptent. Une session qui traverse le repère reste à part. Consulte **Valeurs individuelles** et **Autres changements connus** avant d’interpréter l’écart.

Chaque médiane indique le nombre de mesures complètes sur les sessions retenues. Le contexte initial exige un relevé explicitement initial. Une répétition compte chaque appel supplémentaire au même outil dans le fil. Une mesure absente reste inconnue. Les corrections demandent une collecte par hooks des deux côtés. L’écart est suspendu si les sources sont incompatibles ou si un côté manque. Une base nulle interdit le pourcentage. Une variation ne prouve pas l’effet du réglage.

Pour suivre une configuration, saisis son chemin absolu dans **Configurations suivies**, puis clique sur **Suivre**. Le fichier doit être local, sans lien, et ne pas dépasser 1 Mio. Au prochain démarrage ou à l’actualisation, si son empreinte a changé, les deux derniers relevés bornent l’intervalle incertain. Les sessions qui le touchent restent à part tant que tu ne précises pas la date avec **Modifier**. **Ne plus suivre** arrête les lectures et conserve les repères existants.

Les chemins autorisés, les empreintes, les dates et les annotations restent dans `changes.json`, à côté des préférences, hors cache et hors export. Le lecteur ne copie pas le contenu des fichiers suivis. Utilise des libellés sans secret.

### Compactages

Chaque compactage indique sa position dans le fil, son état, la date et l’heure locales et le modèle si le journal les précise. Le pourcentage de réduction exige deux relevés de contexte et une valeur initiale non nulle.

Dans les [exemples fictifs](../tests/fixtures/analysis), le premier compactage Copilot fait passer le contexte de 10 000 à 6 000 tokens. Cette baisse de 40 % ne dit pas quelles consignes ont disparu. Seules les références explicites à des lignes perdues d’`AGENTS.md` sont affichées.

**Comparer les périodes** retient jusqu’à trois tours terminés de chaque côté, en nombre égal. Le lecteur exclut les tours qui chevauchent le compactage et s’arrête au compactage suivant ou à une interruption dans la suite des tours. Tu peux comparer la durée cumulée, les tokens consommés, les appels répétés au même outil et les essais jusqu’à la première édition confirmée. Ces écarts ne prouvent aucun lien de causalité. Sans mesure comparable, la fiche indique **Impact indéterminé**.

### Coûts observés

Les coûts des skills, des compactages et des sorties d’outils peuvent déjà faire partie de la consommation du fil. Les volumes en octets UTF-8 mesurent la taille du texte. Le lecteur distingue les tokens facturés de l’estimation RTK. Celle-ci apparaît seulement si le fil donne une valeur, zéro compris, et si le lecteur repère un exécutable `rtk` dans son `PATH`. Il vérifie cette présence à chaque chargement sans lancer RTK ni consulter sa base.

### Essai de comparaison

Depuis la racine du dépôt, ouvre les [sessions fictives](../tests/fixtures/statistics) puis compare la session Codex de 40 secondes avec celle de Copilot de 30 secondes. Le sous-agent Codex a sa propre durée de 11 secondes.

```bash
agent-replay --copilot tests/fixtures/statistics --codex tests/fixtures/statistics --codex tests/fixtures/codex/exec.jsonl
```

### Protocole A/B/C

Active **Mode détaillé**. Dans **Statistiques → Comparer…**, ajoute deux autres fils et termine la sélection. Choisis **Protocole A/B/C**. Au clavier, après avoir coché les deux fils avec Espace, appuie sur Échap, Tab puis Entrée. Les touches de défilement par page parcourent les mesures et les contrôles. **Quitter** ou Échap ramène à la fiche de départ. Le retrait d’un fil lors d’une actualisation annule le triplet.

Ouvre un [rapport de conditions JSONL](../tests/fixtures/triplet/conditions.jsonl) pour attribuer les rôles dans l’ordre de ton choix. Utilise une ligne par fil et des identifiants locaux, sans recopier la consigne ni le test. Le fichier reste en mémoire, hors de l’index. Il doit être en UTF-8 et ne pas dépasser 1 Mio.

| Variante | `prompt` | Test fourni |
| --- | --- | --- |
| A | Identifiant de la consigne de référence | `"no_test":true` |
| B | Même identifiant que A | `"test":"calcul"` |
| C | Identifiant distinct pour la version courte | Même identifiant de test que B |

Reprends `source`, `thread` et, le cas échéant, `parent` affichés en bas du protocole. Indique `variant`, la tâche `task`, la révision de départ `revision` et le `snapshot` examiné. Si le journal ne précise aucun modèle, tu peux déclarer `model`. Plusieurs modèles dans le même fil empêchent d’attribuer ses totaux à un seul modèle.

Pour retrouver le résultat du test fourni, utilise dans `test` l’identifiant du contrôle de la [règle ouverte](#règles-et-contrôles). Précise l’édition dans `edit` ou laisse la revue la retrouver par une association unique au snapshot du même fil. Sans ce lien, les mesures du fil restent disponibles, mais aucun contrôle ne lui est attribué. Une association contradictoire suspend les écarts.

Les identifiants du rapport sont déclaratifs. En choisissant C, tu attestes que la consigne est plus courte. Une condition inconnue ou incompatible suspend les écarts. Une mesure partielle ou de définition différente reste affichée sans écart pour la paire concernée. Les pourcentages utilisent A pour **B − A**, puis B pour **C − B**. Une base nulle laisse uniquement la différence absolue.

Pour essayer, lance `agent-replay --codex tests/fixtures/triplet`. Depuis **Modifications → Règles**, ouvre [AGENTS.md](../tests/fixtures/review/AGENTS.md) et [checks.jsonl](../tests/fixtures/triplet/checks.jsonl). Compare les trois fils avec [conditions.jsonl](../tests/fixtures/triplet/conditions.jsonl). Les durées de 30, 36 et 27 secondes donnent **+6 s** et **−9 s**. B a reçu le test, mais seul l’ancien snapshot `b1` atteste une réussite. Aucun résultat n’est connu pour `b2`.

## Règles et contrôles

Clique sur une session Codex ou Copilot CLI à l’accueil ou dans la liste. AgentReplay lit au plus **un fichier de consignes** dans le dossier où la session a démarré. Il privilégie `AGENTS.md`. Pour Copilot CLI, il essaie `CLAUDE.md` si `AGENTS.md` est absent. Le démarrage, l’actualisation, le survol et la navigation au clavier ne déclenchent aucune lecture automatique des consignes. Pour Claude Code et Antigravity, choisis le fichier manuellement.

Dans **Modifications → Règles**, **Détectée localement** indique que la règle figure dans le fichier actuel. Seule une preuve associée au contexte de l’édition peut établir sa transmission. Les autres chemins sont proposés sans lecture de leur contenu. Choisis une source à la souris ou avec Tab puis Entrée, ou clique sur **Ignorer**. Changer de fil écarte la revue précédente.

- **Projet** — Depuis le dossier de lancement jusqu’à la racine Git la plus proche, Codex propose `AGENTS.md`. Copilot propose aussi `CLAUDE.md` et `.claude/CLAUDE.md`. Sans racine Git identifiable, la recherche se limite au dossier de lancement.
- **Globale** — Codex propose le fichier `AGENTS.md` de son profil.

Le dossier de lancement doit appartenir au répertoire personnel du profil qui contient le journal. Avec des sources explicites, la recherche reste dans le dossier fourni, sauf si tu as indiqué un profil `.codex` ou un dossier `.copilot/session-state`, qui identifient le répertoire personnel. Un journal isolé ne suffit pas à autoriser la recherche. Les liens symboliques, les chemins avec remontée et les références dans les consignes sont ignorés.

Pour ouvrir un fichier manuellement, indique son chemin (`AGENTS.md` ou `CLAUDE.md`), puis clique sur **Ouvrir**. Tu peux ajouter un rapport JSONL à cette étape ou laisser le champ de consignes vide pour l’associer à la source active. Le rapport reste facultatif. Pendant la revue du fil, un rapport contenant des preuves reste lié au premier document choisi, même si deux documents contiennent la même règle à la même ligne. Les fichiers doivent être locaux, en UTF-8 et d’au plus 1 Mio chacun. La revue reste en mémoire, ne lance aucune commande et ne copie rien dans l’index.

**Règle précédente** et **Règle suivante** parcourent les lignes non vides hors titres Markdown. La revue affiche le chemin, le numéro de ligne et le texte sans la puce initiale (`- `, `* ` ou `+ `). **Précédente** et **Suivante** changent d’édition en gardant la règle. **Voir le diff** revient au code.

Pour essayer, lance `agent-replay --copilot tests/fixtures/copilot` depuis la racine du dépôt. Ouvre [AGENTS.md](../tests/fixtures/review/AGENTS.md) avec [report.jsonl](../tests/fixtures/review/report.jsonl). Sur la deuxième édition, le lint a été sauté et les tests unitaires ont échoué. Le succès de la première édition apparaît dans l’historique. Reviens à la première pour vérifier qu’aucun résultat futur n’y figure.

### Examiner les écarts

Depuis la timeline, ouvre une édition puis **Règles**. Dans **Contexte → Compactage**, **Règles** rejoint la première édition qui suit le compactage dans le même fil. **← Timeline** ou Échap retrouve la sélection et le zoom. Avec Tab puis Entrée, déplie **Motifs** pour retrouver l’appel ou sa confirmation, l’instant, le snapshot et les lignes du rapport. Dans **Historique**, sélectionne un contrôle pour revoir la règle sur l’édition correspondante.

La revue confronte la règle lue au diff disponible. Elle ne reconstitue pas le fichier de consignes historique.

- Pour « Demander un accord avant d’ajouter une dépendance », elle cherche une clé ajoutée dans une section de dépendances visible de `Cargo.toml` ou `package.json`. Un remplacement de version dans la même section ne suffit pas. Un ajout à vérifier ne prouve ni l’absence d’accord ni une violation. Une condition supplémentaire laisse l’applicabilité indéterminée.
- « Ne jamais modifier Cargo.toml » vise le nom exact présenté par le diff. Pour une référence `@fichier` ou un lien Markdown, une suppression visible de la cible appelle une vérification. La revue n’ouvre jamais la cible.
- Les formulations sans critère reconnu restent **À apprécier**. La transmission et le résultat d’un contrôle ne déterminent jamais la conformité. Seule une annotation justifiée du rapport l’évalue.

**Motifs** compare la règle aux autres lignes du document et des consignes déjà ouvertes dans ce fil. Chaque rapprochement indique les deux lignes et leur portée. « Toujours » et « Ne jamais » sur la même cible signalent une contradiction dans une même portée. Les portées différentes ou inconnues restent à vérifier. Les procédures répétées et certains contrôles identiques avant chaque commit ou push peuvent suggérer un skill ou un hook. Aucune conversion n’est effectuée. **Ignorer** ou changer de fil efface les comparaisons.

Les récidives comptent les violations justifiées après la première, pour cette règle et ce projet, dans le rapport ouvert. Les doublons et les annotations contradictoires ne créent pas de récidive. Un autre fil ne compte que si sa modification précède l’instant choisi. Sans projet identifiable, le total reste indéterminé.

Pour essayer, lance `agent-replay --copilot tests/fixtures/audit`. Depuis le compactage, ouvre les [consignes fictives](../tests/fixtures/audit/AGENTS.md) et leur [rapport](../tests/fixtures/audit/report.jsonl). La dépendance `exemple` apparaît sur la seconde édition. Le contrôle réussi, la transmission et l’annotation de la première édition restent liés à `v1`.

### Décrire un contrôle

Clique sur **Proposer…**. Choisis **Test** pour un comportement, **Lint** pour une convention, **Analyse statique** pour une dépendance interdite ou **CI** pour une étape du pipeline. Indique l’identifiant du contrôle, l’outil du projet, le critère observable, un exemple conforme et une violation. **Ajouter** conserve la proposition pour cette règle jusqu’à l’ouverture de nouveaux fichiers ou à la fermeture de la fenêtre. Si un résultat existe déjà dans le rapport ouvert, reprends son identifiant.

Le rapport contient un objet JSON par ligne. Reprends le numéro de ligne dans `line` et le texte exact affiché dans `rule`. Une [proposition](../tests/fixtures/review/proposal.jsonl) précise le critère observable, un exemple conforme, une violation et l’outil du projet. Choisis `test`, `lint`, `static_analysis` ou `ci` pour `method`. Utilise le même `id` pour le résultat. Tu peux proposer plusieurs contrôles.

```json
{"line":3,"rule":"Le cœur métier ne doit pas dépendre de l’infrastructure.","proposal":{"id":"architecture-ci","method":"ci","tool":"Vérification des imports","criterion":"Aucun module du domaine ne dépend de l’infrastructure.","example":"Importer OrderRepository.","violation":"Importer SQLite."}}
```

Sans proposition fournie, AgentReplay suggère une analyse statique pour l’interdiction de dépendre de l’infrastructure illustrée dans la démo. Les autres consignes restent à apprécier. Un contrôle proposé sans observation est **Absent**. Seul un résultat explicite peut indiquer **Sauté**.

### Rattacher les preuves

Pour chaque preuve, recopie la source (`copilot`, `codex_desktop`, `codex_cli`, `codex_agent`, `codex`, `claude` ou `antigravity`), le fil (`thread`), le parent indiqué le cas échéant (`parent`) et l’identifiant d’édition (`edit`). Donne dans `snapshot` l’identifiant de l’état vérifié, par exemple une révision du projet. Le rapport atteste cette correspondance. AgentReplay ne consulte pas le dépôt.

```jsonl
{"line":3,"rule":"Le cœur métier ne doit pas dépendre de l’infrastructure.","source":"copilot","thread":"exemple-facturation","edit":"c2","snapshot":"v1","proof":{"kind":"check","id":"architecture-ci","status":"passed"}}
{"line":3,"rule":"Le cœur métier ne doit pas dépendre de l’infrastructure.","source":"copilot","thread":"exemple-facturation","edit":"c2","snapshot":"v1","proof":{"kind":"transmission","context":10}}
{"line":3,"rule":"Le cœur métier ne doit pas dépendre de l’infrastructure.","source":"copilot","thread":"exemple-facturation","edit":"c2","snapshot":"v1","proof":{"kind":"annotation","compliance":"compliant","justification":"Le calcul reste dans le domaine."}}
```

- **Contrôle** — `passed`, `failed` ou `skipped`. Un succès de l’outil d’édition ne vaut pas résultat. Les doublons comptent une fois et les états contradictoires sont signalés.
- **Transmission** — `context` doit correspondre au numéro de l’événement d’appel qui a produit l’édition. Si seule la confirmation est connue, la transmission reste inconnue.
- **Conformité** — `compliant` ou `violation` avec une justification portant sur le diff. Sans annotation justifiée, la conformité reste non évaluée.

Un identifiant d’édition manquant ou une association ambiguë entre édition et snapshot empêche l’attribution. L’historique suit l’ordre des éditions du même fil pour la même règle. Les lignes invalides sont signalées, les autres restent utilisables. Si le nouveau rapport est illisible, la revue précédente reste affichée avec ses chemins. Si les règles du fichier actif ont changé à la réouverture, la nouvelle version apparaît et les preuves sans correspondance sont écartées.

## Démos et apparence

Dans **Démos**, passe de PY-1 à PY-2. Le premier contrôle a réussi, mais le second changement importe directement SQLite. Le succès précédent reste dans l’historique et aucun contrôle ne valide cette nouvelle version. Dans la démo TypeScript, le contrôle est sauté sur TS-1 et échoue sur TS-2. Les verdicts sont simulés. L’application n’exécute pas le code des exemples.

**Apparence** permet de choisir séparément le thème de l’interface et celui du code. Seuls les noms des deux thèmes sont enregistrés dans `$XDG_CONFIG_HOME/agent-replay/appearance.json` ou, par défaut, dans `~/.config/agent-replay/appearance.json`.

Le binaire embarque [Inter 4.1](https://github.com/rsms/inter/releases/tag/v4.1) ([licence](../assets/inter/OFL.txt)) et [JetBrains Mono 2.304](https://github.com/JetBrains/JetBrainsMono/tree/v2.304) ([licence](../assets/jetbrains-mono/OFL.txt)). Les icônes proviennent de [GitHub Octicons](https://github.com/primer/octicons/blob/main/icons/copilot-24.svg) ([licence](../assets/icons/LICENSE-octicons)) et de [Lobe Icons](https://github.com/lobehub/lobe-icons/tree/master/packages/static-svg/icons) ([licence](../assets/icons/LICENSE-lobe-icons)).

## Vérification

À l’ouverture, à la réouverture et à chaque nouveau push sur une PR, le job obligatoire **Vérifications** de [GitHub Actions](../.github/workflows/ci.yml) contrôle les liens locaux, le sommaire des fiches et l’absence de journaux versionnés hors des données fictives. Un nouveau push annule l’exécution précédente de la même PR.

Si la PR ne modifie que des fichiers `.md` à la racine ou sous `docs/`, ces contrôles suffisent. Toute autre modification, même celle d’un fichier comme `tests/fixtures/review/AGENTS.md`, déclenche aussi le formatage, la compilation, les tests Rust et GPUI et Clippy sous Ubuntu 24.04.

Par défaut, l’agent transmet le lien de la PR dès sa publication et termine la session. Les vérifications continuent sur GitHub. Tu peux consulter le résultat plus tard dans la PR ou avec `gh pr checks <numéro>`, sans relancer la suite en local.

Les [tests E2E GPUI](../src/ui/sessions/interaction.rs) font partie des tests Rust. Ils simulent des clics et des frappes dans une fenêtre virtuelle sur des données fictives. Ils vérifient les onglets des quatre bibliothèques, les éditions, les sous-agents, la comparaison, les choix de thèmes et les démos. Le résultat est textuel, sans capture d’écran.

Pour reproduire un échec sous WSL, lance `cargo test --locked --quiet <nom_du_test>`. Depuis PowerShell, [`.\scripts\check.ps1`](../scripts/check.ps1) reproduit la suite complète et `-E2e` la limite aux parcours GPUI. L’option `-Ui` ajoute à la suite les deux essais qui ouvrent une fenêtre WSLg, le vidage pendant une reconstruction et le chargement de l’accueil. Ces deux essais restent locaux.

Depuis la racine du dépôt sous WSL, tu peux lancer l’application avec `cargo run --locked`. Le projet utilise la version de Rust indiquée dans [rust-toolchain.toml](../rust-toolchain.toml) et GPUI Kit avec [Wayland](https://gpui.rs/docs/platforms/linux/). La commande PowerShell `.\scripts\check.ps1 -Demo` ouvre l’application avec les seules données fictives et des préférences temporaires.

L’essai graphique ouvre l’accueil sur des données fictives, lance **Actualiser**, puis ouvre la dernière édition Codex avant de fermer la fenêtre. Il mesure le délai avant import, la durée d’import, le délai jusqu’à l’affichage et les octets lus dans les journaux. Le délai au démarrage inclut l’initialisation de GPUI et exclut la compilation.

Chaque paire utilise un index neuf pour le premier processus, puis le même index pour le second. Compare les médianes de démarrage à froid et à chaud. La ligne **Édition Codex** indique séparément la lecture du diff.

```bash
essai=$(mktemp -d)
for paire in 1 2 3 4 5; do
  for etat in froid chaud; do
    echo "$paire $etat"
    XDG_CONFIG_HOME="$essai/config" XDG_CACHE_HOME="$essai/$paire" \
      MESA_SHADER_CACHE_DIR="$essai/mesa" \
      cargo test --locked ui::measurement::measure_home -- --ignored --nocapture
    sleep 2
  done
done
```

Le [plan de travail](../PLAN.md#ordre-validé) détaille les prochaines étapes.

# Vérifier un import sans exposer les journaux

Depuis la racine du dépôt, utiliser Python 3.10+ sous Linux ou WSL. Le script ne dépend que de la bibliothèque standard. L’option `-IS` isole Python de la configuration et des modules locaux. Aucun service, téléchargement, découverte automatique de profils ni écriture de rapport.

## Commencer par les compteurs

Choisir un ou plusieurs fichiers précis. Par défaut, `--harness auto` classe chaque événement. Un dossier explicite inclut récursivement les fichiers JSON, JSONL et NDJSON. Limiter le périmètre à un dossier de journaux dédié. Les chemins de comparaison explicites sont exclus. Les limites par défaut sont `--max-files 1000` et `--max-records 100000` objets valides. Une troncature est signalée dans `warnings`. Les exemples ci-dessous utilisent uniquement les [données fictives](../tests/fixtures).

```bash
python3 -IS scripts/inspect-logs.py --harness codex tests/fixtures/triplet/rollout-a.jsonl --summary
python3 -IS scripts/inspect-logs.py --harness copilot tests/fixtures/analysis/events.jsonl --summary
python3 -IS scripts/inspect-logs.py --harness claude tests/fixtures/claude/projet/shared.jsonl
python3 -IS scripts/inspect-logs.py --harness antigravity tests/fixtures/antigravity-cli/brain/shared/.system_generated/logs/transcript.jsonl
```

Pour un diagnostic personnel, limiter les chemins au problème étudié. Utiliser des variables locales comme `"$JOURNAL"` pour éviter de communiquer un nom de fichier privé au modèle. Ne jamais afficher les lignes brutes, activer la trace du shell ou joindre un index. Les chemins passés en arguments peuvent être visibles des autres processus de la machine. Ne pas utiliser de répertoire réseau.

- `files_inspected` compte les fichiers distincts par périphérique et inode dans le lot. Ce nombre peut différer du nombre de sessions.
- `events` compte les événements physiques, y compris les doublons et sous-agents. Un nom inconnu devient `other`. Sans `--summary`, `schemas` donne les types JSON, effectifs et taux par harness puis par événement dans `by_event`. Un chemin compte une fois par objet même si plusieurs blocs le contiennent. Un champ nul est présent. `*` indique au moins une clé masquée dans cet objet. Les cartes dynamiques restent opaques. Dans les blocs de message, seuls certains champs structurels sont examinés.
- `metrics` compte les fichiers où au moins un signal valide apparaît. Un zéro explicite compte comme relevé. Une clé absente signifie « aucun signal observé ». Les compteurs de consommation, la capacité, les bornes du compactage et le relevé direct d’occupation sont distincts. Ces observations ne démontrent ni la couverture de toute une session ni la transmission d’une consigne.
- `skipped` compte les lignes invalides, y compris les clés en double, et les lignes de plus de 8 Mio, fin de ligne comprise. Les lignes vides sont ignorées. La même limite de taille vaut pour un document JSON entier, objet ou tableau. L’absence de signal sur un fichier incomplet est à interpréter avec prudence.

Les fichiers ordinaires sont ouverts en lecture seule. Les remontées par `..`, liens symboliques dans le chemin et fichiers modifiés pendant leur lecture interrompent le diagnostic. Les erreurs ne reprennent ni chemin ni contenu. La sortie `--json` contient seulement des libellés prédéfinis et des agrégats. Même ces agrégats doivent rester limités à la tâche.

## Comparer deux versions d’un même format

Choisir des fichiers de scénarios comparables. La version numérique déclarée dans les métadonnées s’applique à tout le fichier pour ce harness. Les versions sont classées numériquement et remplacées par des alias locaux `v1`, `v2`, etc. Les fichiers sans version reconnue ou à versions multiples restent hors comparaison. Maximum de 64 versions par harness.

```bash
python3 -IS scripts/inspect-logs.py --harness codex "$ANCIEN" "$RECENT" --json --summary
```

`format_diffs` indique les couples champ/type apparus ou disparus entre versions consécutives. Un changement peut refléter un scénario différent. Un événement du SDK peut manquer sur disque. Ne jamais copier de vraies lignes dans un test.

## Comparer un rapport local

```bash
python3 -IS scripts/inspect-logs.py --json "$JOURNAL" --compare-results "$RAPPORT"
```

Fournir un rapport JSON ou JSONL distinct, avec un objet par session. Exemple fictif correspondant à `tests/fixtures/triplet/rollout-a.jsonl` :

```json
{"sessionId":"demo-a","input_tokens":120,"output_tokens":20}
```

Les identifiants sont rapprochés en mémoire. Utiliser un seul harness par comparaison et un fichier par session. Le script reconnaît notamment `session_meta.payload.id`, `thread_id`, `sessionId`, `conversationId` et `thread`. Les identifiants absents ne sont pas inventés. Les doublons et fichiers à identités multiples suspendent le calcul des écarts. Un rapport sans compteurs permet uniquement de comparer les identités.

Les champs numériques facultatifs sont `input_tokens`, `output_tokens`, `peak_context` (maximum explicitement observé) et `compactions` (marqueurs Claude ou fins Copilot). Chaque compteur fourni donne un résultat agrégé parmi `match`, `difference` et `unverifiable`. Une valeur manquante ou un format non pris en charge ne vaut pas zéro. Un fichier incomplet, une limite atteinte ou une version non reconnue nécessite une vérification avant toute conclusion.

## Comparer les tokens avec l’index AgentReplay

Après un import dans l’application, désigner explicitement l’index correspondant. Cette option lit les métadonnées de cet index en mémoire. Elle n’ouvre aucun fichier mentionné dans l’index et n’évalue que les journaux des fichiers sélectionnés. Sans `--index`, aucun cache n’est lu.

```bash
python3 -IS scripts/inspect-logs.py --harness claude "$JOURNAL" --summary \
  --index "${XDG_CACHE_HOME:-$HOME/.cache}/agent-replay/claude-v1.json"
```

L’index doit avoir le format 9, une somme de contrôle cohérente et une taille maximale de 32 Mio. Le rapprochement utilise chemin absolu, harness et métadonnées du fichier. `index_checks` agrège les résultats par fichier avant fusion des bibliothèques et des exports OpenTelemetry.

| Résultat | Interprétation |
| --- | --- |
| `match` ou `difference` | La paire entrée/sortie recalculée concorde ou diffère. Un écart demande une investigation. |
| `partial_match` ou `partial_difference` | Au moins un compteur de l’index est partiel. Une concordance ne garantit pas la complétude. |
| `missing`, `ambiguous`, `stale` | Aucune entrée, plusieurs contributions candidates ou métadonnées périmées. Vérifier le périmètre et actualiser l’application. |
| `incomplete`, `unverifiable` | Journal incomplet ou référence insuffisante. Aucune conclusion chiffrée. |

Le calcul indépendant porte sur les entrées et sorties du fil indexé, sans évaluer le prix, le pic de contexte ou le résultat final de toutes les vues.

- **Codex** utilise le dernier cumul non décroissant ou additionne les tours d’un export `exec`. Mélanger les deux empêche la comparaison.
- **Claude Code** additionne entrées hors cache, lectures et créations de cache. Les quatre compteurs, sorties comprises, sont requis. Une réponse de même identifiant et mêmes compteurs est comptée une fois. Des compteurs contradictoires suspendent la comparaison.
- **Copilot CLI** additionne les événements `assistant.usage` du fil principal et déduplique leurs identifiants disponibles. Un bilan final par modèle suspend la comparaison.
- **Antigravity** additionne les paires disponibles sur les réponses du planificateur. Leur convention de cache reste incertaine.

Les tests automatisés de [ce script](../tests/test_inspect_logs.py) emploient uniquement des données fictives. Pour ajouter une variante, recréer sa structure avec des valeurs inventées. Ne pas copier un extrait réel, même anonymisé.

# 13. Relier une règle à un contrôle et à son résultat sur le bon snapshot

La détection locale, la transmission à l’agent, la conformité d’une édition et le résultat d’un contrôle demandent des preuves distinctes. Une règle subjective reste à apprécier. Une proposition de test n’autorise ni son exécution ni une modification de la CI.

[Identité des preuves](../../src/model/local.rs) · [Changement de snapshot, conflits et accès aux consignes](../../src/ui/sessions/interaction.rs)

## 13.1 Détecter les consignes à l’ouverture du détail d’une session

**Périmètre livré** ([#13](https://github.com/anthonyroll/agent-replay/issues/13), [PR #15](https://github.com/anthonyroll/agent-replay/pull/15)). Au clic sur une session Codex ou Copilot CLI, la version intégrée à `main` lit au plus un fichier dans le dossier de lancement. Les autres chemins relèvent du choix manuel. La [tâche 29](29-audit-regles.spec.md) exploite les preuves disponibles.

**Cadrage initial conservé.** Les emplacements élargis et les tests ci-dessous décrivent la cible envisagée. Ils ne constituent pas une autorisation de lecture supplémentaire ni une attestation de couverture de tous les profils.

**Seul un clic de l’utilisateur pour ouvrir le détail d’une session déclenche la recherche et la lecture automatiques des consignes de cette session.** Le démarrage, l’indexation, l’actualisation, l’affichage de la liste, le survol et la présélection d’une session ne déclenchent aucun accès à ces fichiers.

Dans **Modifications → Règles**, proposer les sources trouvées avec leur chemin et leur portée (**Globale** ou **Projet**). L’utilisateur peut choisir une source, la remplacer manuellement ou l’ignorer. Le rapport de contrôles reste un choix explicite.

### Fichiers autorisés

Limiter la lecture automatique aux fichiers nommés `AGENTS.md` ou `CLAUDE.md` dans les emplacements autorisés du profil et du projet de la session.

- [Codex](https://developers.openai.com/codex/guides/agents-md/) — Chercher `AGENTS.md` dans le profil Codex et sur le chemin de la racine du projet au dossier de travail.
- [Copilot CLI](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions) — Chercher `AGENTS.md`, `CLAUDE.md` et `.claude/CLAUDE.md` dans le projet.
- [Claude Code](https://code.claude.com/docs/en/memory) — Prévoir `~/.claude/CLAUDE.md`, `CLAUDE.md` et `.claude/CLAUDE.md` avec la tâche 20 (#9).

Traiter chaque référence comme du texte. Ne jamais ouvrir un fichier à partir d’une mention, d’un import `@fichier` ou d’un lien Markdown, même si sa cible se trouve dans le projet. Ne parcourir aucun répertoire récursivement. Un chemin tiré d’un journal ne suffit pas à autoriser une lecture. Refuser les liens sortant du périmètre. Lire hors ligne, sans exécuter les consignes. Garder les données en mémoire, hors de l’index.

### Critères d’acceptation de la sous-tâche

- [ ] Sur deux sessions fictives, vérifier qu’aucun fichier de consignes n’est consulté avant le clic sur le détail. Après le clic, seules les sources autorisées de la session choisie apparaissent. Deux règles identiques issues de fichiers différents restent distinguables.
- [ ] Dans un `AGENTS.md` fictif, inclure une référence à lui-même, un import `@regles.md` qui renvoie à `AGENTS.md` et un lien Markdown vers un autre fichier. Vérifier les accès au disque. Aucune référence ne déclenche de lecture supplémentaire, même au premier niveau.
- [ ] Une règle trouvée sur disque est indiquée comme **Détectée localement**. Même si le fichier a changé depuis la session, seule une preuve liée au bon contexte de production établit la transmission. La détection seule ne change ni la conformité du diff ni les résultats des contrôles.
- [ ] Un changement de projet, de profil ou de fil écarte les sources précédentes sans déclencher de nouvelle lecture à lui seul. Une détection tardive ne remplace ni la sélection courante ni un choix manuel. Aucune preuve ne passe d’une source à l’autre par simple égalité de texte et de numéro de ligne.
- [ ] Si le projet est inconnu, si un fichier est absent ou illisible, ou si le périmètre interdit la recherche, la session reste consultable et la sélection manuelle reste disponible. Les autres sources autorisées restent utilisables.
- [ ] Sur des profils fictifs, vérifier au clavier et à la souris la sélection et le remplacement d’une source. Vérifier aussi qu’un chemin hors périmètre est ignoré et qu’aucune consigne ne se retrouve dans le cache.

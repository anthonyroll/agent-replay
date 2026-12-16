# 13. Relier une règle à un contrôle et à son résultat sur le bon snapshot

## Problème

Une commande peut réussir alors que le changement enfreint une consigne. À l’inverse, un test réussi sur une version précédente ne dit rien de la version que je relis.

## Solution

À partir d’une règle d’`AGENTS.md` fournie localement, aider à choisir un moyen de la vérifier et à formuler un critère observable. Sur l’édition sélectionnée, présenter séparément la transmission de la règle, la conformité du diff et les résultats de contrôles existants.

## Récits utilisateur

1. En tant que développeur, je veux sélectionner une règle et sa source pour savoir quelle exigence je vérifie.
2. En tant que développeur, je veux décrire le comportement attendu et un contre-exemple pour rendre une consigne testable.
3. En tant que mainteneur, je veux choisir un test, une règle de lint, une analyse statique ou une étape de CI selon la nature du contrôle et les outils déclarés du projet.
4. En tant que mainteneur, je veux savoir quand une règle exige encore une appréciation humaine pour éviter une validation artificielle.
5. En tant que lecteur, je veux rattacher un résultat déjà produit à une règle et à un snapshot pour éviter de relancer le contrôle.
6. En tant que lecteur, je veux distinguer un contrôle sauté d’un résultat manquant pour comprendre ce qui a réellement été vérifié.
7. En tant que lecteur, je veux retrouver les résultats précédents sans les confondre avec ceux du snapshot courant.
8. En tant que lecteur d’un sous-agent, je veux que ses preuves restent attachées à son fil pour éviter de les attribuer au parent.
9. En tant que propriétaire du projet, je veux garder les règles et les rapports sur ma machine pour ne publier aucun historique de travail.

## Décisions de mise en œuvre

- Pour la revue manuelle, partir du document d’instructions choisi par l’utilisateur. Les exemples de démo et leurs résultats simulés restent isolés des sessions importées.
- Pour chaque règle, décrire la condition à observer, un exemple acceptable, un cas de violation et le moyen de vérification proposé. Distinguer une proposition d’un contrôle déjà exécuté. Si la règle est trop vague, indiquer ce qui manque.
- Accepter les résultats déjà attestés et, si nécessaire, un rapport local choisi volontairement. Les adaptateurs ramènent ces données à une identité de contrôle, une règle, un snapshot, un fil et un état. Un simple horodatage, un nom de fichier ou un code de sortie isolé ne suffisent pas.
- N’utiliser une preuve de transmission que pour le contexte de production concerné. Sans annotation justifiée du diff, laisser sa conformité non évaluée. Un contrôle réussi ne répond à aucune de ces deux questions.
- Présenter les résultats par contrôle. En cas de doublon, conserver une seule observation. Une attribution ambiguë ou des résultats contradictoires restent signalés sans verdict positif.
- Limiter l’historique aux snapshots antérieurs du même fil pour la même règle. Ne transmettre ni publier de session, de règle ou de rapport. Garder les données importées en mémoire et hors de l’index des sessions.

## Stratégie de test

Vérifier la revue rendue pour une édition sélectionnée, depuis les données locales fictives jusqu’aux états affichés. Réutiliser les quatre snapshots de démo pour tester la séparation des preuves et de l’historique. Ajouter un cas importé où l’annotation manque, impossible à représenter avec les seules démos actuelles.

### Critères d’acceptation

- [ ] Pour la règle fictive interdisant au domaine de dépendre de l’infrastructure, la proposition identifie la dépendance interdite, un exemple conforme, une violation et un contrôle adapté. Elle ne porte aucun résultat tant qu’il manque une preuve d’exécution.
- [ ] Une règle subjective sans critère vérifiable reste à apprécier. Une action de CI proposée ne change aucune configuration.
- [ ] Avec un rapport local fictif, les états réussi, échoué, sauté et absent restent distincts. Deux contrôles différents sur le même snapshot restent distinguables.
- [ ] Un succès sur le premier snapshot apparaît seulement dans l’historique du second. Revenir au premier n’affiche aucun résultat futur.
- [ ] Une preuve issue d’une autre règle, d’un autre fil ou d’un autre contexte ne valide pas l’édition. Un rapport illisible ou ambigu ne masque pas les résultats exploitables.
- [ ] Un appel réussi sans annotation ni preuve de transmission laisse la conformité non évaluée et la transmission inconnue.
- [ ] L’ouverture du rapport ne lance aucune commande et ne provoque aucune écriture de son contenu dans le cache ou sur un service distant.

## Hors périmètre

L’exploration générale du dépôt reste exclue. Seule la sous-tâche 13.1 prévoit une recherche ciblée de fichiers d’instructions. L’analyse du code source, la génération ou l’exécution de tests, la modification de la CI et la collecte de rapports sur un service distant restent hors périmètre.

## Notes

Ce chantier peut démarrer indépendamment du cache. La tâche 14 réutilise la distinction entre résultat courant, historique et donnée inconnue. Les formats propres à chaque outil restent un choix d’adaptation locale.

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

# 13. Relier une règle à un contrôle et à son résultat sur le bon snapshot

## Problème

Une commande peut réussir alors que le changement enfreint une consigne. À l’inverse, un test réussi sur une version précédente ne dit rien de la version que je relis. Aujourd’hui, seules les démos illustrent ces distinctions.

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

- Partir des règles du document d’instructions du projet que l’utilisateur fournit explicitement. Les exemples de démo et leurs résultats simulés restent isolés des sessions importées.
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

Exploration automatique du dépôt, analyse du code source, génération ou exécution de tests, modification de la CI et collecte de rapports sur un service distant.

## Notes

Ce chantier peut démarrer indépendamment du cache. La tâche 14 réutilise la distinction entre résultat courant, historique et donnée inconnue. Les formats propres à chaque outil restent un choix d’adaptation locale.

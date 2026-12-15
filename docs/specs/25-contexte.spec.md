# 25. Explorer le contexte à un instant donné

## Problème

Un total de tokens ne révèle ni la composition du contexte à un instant ni les limites des données disponibles.

## Solution

Afficher la répartition initiale et celle au curseur de la timeline. Détailler les catégories, leurs contributions et leur provenance lorsque les traces les établissent.

## Récits utilisateur

1. Je veux comprendre la composition du contexte au début et à un instant choisi.
2. Je veux comparer les états avant et après un compactage sans supposer de pertes.
3. Je veux distinguer une mesure observée d’une estimation ou d’une donnée absente.

## Décisions de mise en œuvre

- Au déplacement du curseur de la [timeline](24-timeline.spec.md), présenter le dernier relevé connu du fil à cet instant et sa date. Ne pas emprunter de valeur future, ni prolonger un relevé de l’autre côté d’un compactage ou d’un changement de modèle sans preuve. Signaler les lacunes sur la courbe.
- Déplier les instructions système et projet, les skills, les définitions MCP, les messages, les appels et résultats d’outils, les résumés et les autres éléments documentés. Pour chaque catégorie, classer les contributions connues et ouvrir l’événement source. Une ressource disponible ne prouve pas son chargement.
- Présenter les catégories et contributions attestées avec leur provenance. Identifier les volumes observés, estimés, partiels et inconnus, sans assimiler absence et zéro.
- Distinguer les compteurs cumulés de l’occupation du contexte. Ne pas additionner des mesures de périmètres incompatibles.
- Calculer le pic sur les relevés observés. Afficher la place disponible et un pourcentage uniquement avec une capacité compatible et connue. Isoler la part non attribuée. Une estimation précise sa méthode et ses données sources. Une taille en octets ne vaut pas un nombre exact de tokens.
- Pour chaque compactage, rapprocher les deux états disponibles et la comparaison de tours existante. Montrer les relectures, erreurs et répétitions observées autour de la rupture. Ne signaler une consigne perdue que sur preuve explicite. Ouvrir les [règles](29-audit-regles.spec.md) avec le fil et l’édition correspondants.
- Garder visibles les limites des données et respecter le budget et la confidentialité du [produit](../../PRODUCT.md). Les journaux restent locaux, non fiables et en lecture seule.

## Stratégie de test

Construire des traces fictives hors ligne avec états complets et partiels, estimation, compactage et valeurs absentes. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), parcourir les deux côtés du compactage, déplier la catégorie principale et revenir au relevé initial au clavier puis à la souris.

### Critères d’acceptation

- [ ] Sur une capacité fictive de 100 000 tokens, un relevé de 85 000 dont 60 000 attribués indique 85 % occupés, 25 000 non attribués et 15 000 disponibles. Une capacité manquante masque le pourcentage.
- [ ] Entre deux relevés, le curseur indique la date du précédent. Avant le premier relevé et après un compactage sans nouveau relevé, l’occupation reste inconnue.
- [ ] Déplier une catégorie puis ouvrir sa contribution principale mène au bon événement. Revenir conserve l’instant et le fil sélectionnés.
- [ ] Un volume observé, une estimation, un total partiel, une valeur inconnue et un zéro observé restent distincts.
- [ ] Un compteur cumulé ne figure pas comme occupation du contexte et des périmètres incompatibles ne sont pas additionnés.
- [ ] Avant et après compactage, les changements disponibles sont affichés. Sans preuve, aucune perte ni causalité ne sont affirmées.
- [ ] Une trace sans état initial ou sans état après compactage indique la donnée manquante sans inventer de répartition.
- [ ] Le clavier et la souris sélectionnent le même instant et affichent les mêmes données et limites.

## Hors périmètre

Inférer le contenu manquant ou la raison d’un changement à partir des seuls compteurs.

## Notes

Prérequis 24. Les mesures dépendent des données effectivement fournies par chaque source.

# 27. Parcourir les projets et filtrer leurs sessions

Prérequis 23 et 26.

## Problème

Une même tâche peut commencer dans Codex le lundi et reprendre dans Claude Code le jeudi. Deux dépôts homonymes peuvent aussi produire des sessions le même jour. Le lecteur veut retrouver la suite du travail sans confondre ces projets.

## Solution

Présenter les projets dans une vue temporelle couvrant plusieurs journées, sessions et harness. Chaque session conserve son identité et sa provenance. Permettre de passer du projet à la session puis à ses agents, et de revenir au niveau précédent.

- Afficher les dates et l’activité disponibles pour situer les sessions dans le temps.
- Combiner projet, harness et plage de dates dans le fuseau d’affichage. Inclure une session qui chevauche la période, garder les dates inconnues identifiables. Au retour d’un zoom sur la session ou l’agent, rétablir les filtres et la position.
- N’utiliser pour le rattachement que des identifiants de projet ou de racine attestés dans les métadonnées autorisées. Afficher l’origine du lien. Un nom, un titre ou un chemin évoqué dans le texte d’un message ne suffit pas. Ne pas parcourir le dépôt. Conserver les corrections locales hors de l’index et de l’export.
- Laisser les sessions ambiguës sans rattachement automatique et permettre une correction manuelle.
- Ne pas fusionner des projets sur la seule égalité de leur nom. Préserver les sessions et leurs identités lors d’une correction.
- Afficher les compteurs disponibles sans mélanger ceux des sous-agents avec ceux du parent.
- Donner accès à l’historique, aux règles et à l’optimisation lorsqu’ils sont disponibles pour la sélection.
- Conserver les données indisponibles distinctes de zéro et signaler une liste vide après filtrage.

## Stratégie de test

Utiliser des sessions fictives réparties sur plusieurs jours et harness, avec deux projets homonymes, un rattachement ambigu et un sous-agent. Vérifier les dates, les filtres et les retours au clavier et à la souris.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), parcourir projet, session et agent, corriger un rattachement et ouvrir les vues disponibles.

### Critères d’acceptation

- [ ] Les journées et les sessions apparaissent dans l’ordre temporel avec leur harness et leurs dates disponibles.
- [ ] Sur trois jours et deux harness, isoler la journée centrale et un seul harness. Le zoom jusqu’à un sous-agent puis le retour préservent ces filtres. Les retirer rétablit la vue initiale.
- [ ] Deux projets homonymes restent distincts et une session ambiguë ne leur est pas attribuée automatiquement.
- [ ] Une correction manuelle rattache la session choisie sans fusionner les projets ni perdre son identité.
- [ ] Le parcours projet, session puis agent permet de revenir à chaque niveau.
- [ ] Les compteurs du parent et du sous-agent restent distincts et les valeurs absentes ne deviennent pas des zéros.
- [ ] L’historique, les règles et l’optimisation sont accessibles lorsqu’ils sont disponibles.
- [ ] Un filtre sans résultat présente un état vide et peut être retiré.

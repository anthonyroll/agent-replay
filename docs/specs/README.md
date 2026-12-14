# Spécifications d’AgentReplay

Les numéros 10 à 17 reprennent l’[ordre validé du plan](../../PLAN.md#ordre-validé). Les tâches [18](../../PLAN.md#exécutables-windows-et-linux) et [19](../../PLAN.md#statistiques-et-comparaison-de-sessions) sont suivies localement sans priorité fixée. La colonne « Prérequis » indique les numéros du plan.

| Tâche | Fiche | Prérequis | Issue GitHub |
| ---: | --- | --- | --- |
| 10 | [Retrouver les sessions au démarrage et charger les diffs à la demande](10-index-local.spec.md) | Aucun | [#1](https://github.com/anthonyroll/agent-replay/issues/1) |
| 11 | [Reconstruire ou vider le cache sans toucher aux journaux](11-reconstruction-cache.spec.md) | 10 | [#2](https://github.com/anthonyroll/agent-replay/issues/2) |
| 12 | [Actualiser les sessions quand les sources changent](12-changements-sources.spec.md) | 11 | [#3](https://github.com/anthonyroll/agent-replay/issues/3) |
| 13 | [Relier une règle à un contrôle et à son résultat sur le bon snapshot](13-regles-et-controles.spec.md) | Aucun | [#4](https://github.com/anthonyroll/agent-replay/issues/4) |
| 14 | [Comparer trois exécutions d’une tâche à conditions identiques](14-trois-executions.spec.md) | 13 | [#5](https://github.com/anthonyroll/agent-replay/issues/5) |
| 15 | [Respecter la préférence de réduction des animations](15-reduction-animations.spec.md) | Aucun | [#6](https://github.com/anthonyroll/agent-replay/issues/6) |
| 16 | [Rendre les interactions visibles à la souris et au clavier](16-retours-interaction.spec.md) | 15 | [#7](https://github.com/anthonyroll/agent-replay/issues/7) |
| 17 | [Harmoniser les transitions sans interrompre la navigation](17-transitions.spec.md) | 16 | [#8](https://github.com/anthonyroll/agent-replay/issues/8) |
| 18 | [Lancer AgentReplay sans compiler sous Windows et Linux](18-binaires-natifs.spec.md) | Aucun | Suivi local |
| 19 | [Lire les statistiques et retrouver une session par son titre](19-statistiques-et-sessions.spec.md) | 5 bis | Suivi local |

## Dépendances

- **Cache local** — Commencer par 10. Vérifier la reconstruction en 11 avant de traiter les changements de sources en 12. Comparer les trois résultats à un import complet sur les mêmes données fictives.
- **Règles et exécutions** — La tâche 13 peut commencer en parallèle du cache. La tâche 14 utilise ses résultats par règle et snapshot.
- **Animations** — La tâche 15 peut démarrer immédiatement. La tâche 16 applique le mode réduit aux interactions. La tâche 17 harmonise les transitions et clôt le parcours de validation sur les vues disponibles.

## Vérification et confidentialité

Les tests partent de ce que la personne observe dans l’application. Utiliser uniquement des données fictives dans les exemples, les issues, les tests et les captures. Les journaux, rapports et historiques personnels restent sur la machine de leur propriétaire.

Voir le [glossaire](../../GLOSSARY.md), la [décision sur le contenu de l’index](../adr/0001-index-sans-contenu.md) et le [protocole de mesure sous WSLg](../usage.md#vérification).

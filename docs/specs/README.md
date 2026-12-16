# Spécifications d’AgentReplay

[Vision produit](../../PRODUCT.md) · [Charte graphique](../../DESIGN.md) · [Plan par chantier](../../PLAN.md#ordre-validé) · [Glossaire](../../GLOSSARY.md)

Les numéros de tâche restent stables. La colonne **Prérequis** renvoie aux tâches du plan, la dernière colonne aux issues. Les liens fonctionnels vers une vue future ne bloquent pas les travaux qui peuvent commencer indépendamment.

## À réaliser dans cet ordre

| Tâche | Fiche | Prérequis | Issue GitHub |
| ---: | --- | --- | --- |
| 35 | [Lire les échanges et les actions sous la timeline](35-historique-session.spec.md) | 19, 24, 25, 26 | [#40](https://github.com/anthonyroll/agent-replay/issues/40) |
| 28 | [Rechercher dans les sessions avec Ctrl+K](28-recherche.spec.md) | 19, 27 | [#22](https://github.com/anthonyroll/agent-replay/issues/22) |
| 29 | [Examiner les consignes et les écarts observés](29-audit-regles.spec.md) | 13.1, 25 | [#23](https://github.com/anthonyroll/agent-replay/issues/23) |
| 30 | [Repérer les optimisations possibles](30-optimisation.spec.md) | 19, 27, 29 | [#24](https://github.com/anthonyroll/agent-replay/issues/24) |
| 31 | [Comparer les sessions avant et après un changement](31-avant-apres.spec.md) | 14, 30 | [#25](https://github.com/anthonyroll/agent-replay/issues/25) |
| 32 | [Repérer les corrections avec des hooks facultatifs](32-hooks.spec.md) | 27, 30 | [#26](https://github.com/anthonyroll/agent-replay/issues/26) |
| 33 | [Suivre une session active pendant son exécution](33-suivi-direct.spec.md) | 12, 19, 25, 26 | [#27](https://github.com/anthonyroll/agent-replay/issues/27) |
| 34 | [Retrouver les nouveautés depuis une barre latérale compacte](34-navigation.spec.md) | 19, 27, 28, 30 | [#28](https://github.com/anthonyroll/agent-replay/issues/28) |
| 15 | [Respecter la préférence de réduction des animations](15-reduction-animations.spec.md) | Aucun | [#6](https://github.com/anthonyroll/agent-replay/issues/6) |
| 16 | [Rendre les interactions visibles à la souris et au clavier](16-retours-interaction.spec.md) | 15 | [#7](https://github.com/anthonyroll/agent-replay/issues/7) |
| 21 | [Configurer AgentReplay au premier lancement et détecter les harness installés](21-premier-lancement.spec.md) | 20 | [#10](https://github.com/anthonyroll/agent-replay/issues/10) |
| 22 | [Regrouper les réglages de l’application dans un onglet Paramètres](22-parametres.spec.md) | 11, 21 | [#11](https://github.com/anthonyroll/agent-replay/issues/11) |
| 17 | [Harmoniser les transitions sans interrompre la navigation](17-transitions.spec.md) | 16 | [#8](https://github.com/anthonyroll/agent-replay/issues/8) |
| 18 | [Lancer AgentReplay sans compiler sous Windows et Linux](18-binaires-natifs.spec.md) | Aucun | [#29](https://github.com/anthonyroll/agent-replay/issues/29) |

## Livré sur la branche principale

| Tâche | Fiche | Prérequis | Issue GitHub |
| ---: | --- | --- | --- |
| 10 | [Retrouver les sessions au démarrage et charger les diffs à la demande](10-index-local.spec.md) | Aucun | [#1](https://github.com/anthonyroll/agent-replay/issues/1) |
| 11 | [Reconstruire ou vider le cache sans toucher aux journaux](11-reconstruction-cache.spec.md) | 10 | [#2](https://github.com/anthonyroll/agent-replay/issues/2) |
| 12 | [Actualiser les sessions quand les sources changent](12-changements-sources.spec.md) | 11 | [#3](https://github.com/anthonyroll/agent-replay/issues/3) |
| 13 | [Relier une règle à un contrôle et à son résultat sur le bon snapshot](13-regles-et-controles.spec.md) | Aucun | [#4](https://github.com/anthonyroll/agent-replay/issues/4) |
| 13.1 | [Détecter les consignes à l’ouverture du détail d’une session](13-regles-et-controles.spec.md#131-détecter-les-consignes-à-louverture-du-détail-dune-session) | 13 | [#13](https://github.com/anthonyroll/agent-replay/issues/13) |
| 14 | [Comparer trois exécutions d’une tâche à conditions identiques](14-trois-executions.spec.md) | 13 | [#5](https://github.com/anthonyroll/agent-replay/issues/5) |
| 20 | [Lire les sessions de Claude Code et de Google Antigravity](20-claude-code-antigravity.spec.md) | Aucun | [#9](https://github.com/anthonyroll/agent-replay/issues/9) |
| 24 | [Parcourir une session en temps actif](24-timeline.spec.md) | 12, 20 | [#17](https://github.com/anthonyroll/agent-replay/issues/17) |
| 25 | [Explorer le contexte à un instant donné](25-contexte.spec.md) | 24 | [#18](https://github.com/anthonyroll/agent-replay/issues/18) |
| 26 | [Suivre les sous-agents en parallèle](26-sous-agents.spec.md) | 24 | [#19](https://github.com/anthonyroll/agent-replay/issues/19) |
| 19 | [Lire les statistiques et retrouver une session par son titre](19-statistiques-et-sessions.spec.md) | 5 bis, 25, 26 | [#20](https://github.com/anthonyroll/agent-replay/issues/20) |
| 23 | [Détecter les harness Windows depuis WSL et indiquer la provenance des sessions](23-sources-wsl-windows.spec.md) | 12 | [#12](https://github.com/anthonyroll/agent-replay/issues/12) |
| 27 | [Parcourir les projets et filtrer leurs sessions](27-projets.spec.md) | 23, 26 | [#21](https://github.com/anthonyroll/agent-replay/issues/21) |

Les cases des fiches définissent les critères à rejouer. Le statut de livraison figure dans ce sommaire et dans GitHub. Les tâches 1 à 9, dont la fiche individuelle 5 bis, sont récapitulées dans le [plan](../../PLAN.md#statistiques-et-comparaison-de-sessions).

## Vérification commune

Les [critères de performance](../../PRODUCT.md#performance-et-vérification) et la [politique de l’index](../adr/0001-index-sans-contenu.md) s’appliquent aux dix chantiers. Reprendre le [protocole de mesure](../usage.md#vérification). Chaque fiche ouverte précise le parcours à couvrir dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), exclusivement sur données fictives.

| Acquis | Parcours de non-régression |
| --- | --- |
| 10, 11 et 12 | Ouvrir à froid puis à chaud, sélectionner un diff, modifier une copie fictive, actualiser et vider le cache. Comparer les résultats à un import complet. |
| 13 et 13.1 | Ouvrir explicitement une session, choisir une règle, changer d’édition puis revenir. Une détection locale ne prouve pas sa transmission. |
| 14 | Comparer trois fils, changer le rapport A/B/C et vérifier que les résultats restent liés au bon snapshot. |
| 20 | Parcourir les quatre bibliothèques et tester les états installé sans session, journaux seuls et import restreint. |
| 24, 25, 26 et 19 | Depuis Synthèse, sélectionner un compactage sur la piste d’un sous-agent, consulter les contributions connues et revenir au même instant sans perdre le zoom. |
| 23 et 27 | Vérifier la provenance Windows ou WSL, filtrer par projet, date et harness, ouvrir une session puis revenir aux mêmes résultats sans perdre la sélection. |

# 24. Parcourir une session en temps actif

## Problème

Les pauses longues masquent les séquences de travail et rendent les événements simultanés difficiles à relier.

## Solution

Présenter une timeline horizontale à pistes synchronisées et un détail vertical. Compresser les pauses entre tours et validations attestées, tout en conservant le temps des outils. La durée réelle et les horodatages restent consultables.

## Récits utilisateur

1. Je veux retrouver une activité et lire son détail à son heure réelle.
2. Je veux comparer deux périodes de la même session et comprendre leur périmètre.
3. Je veux parcourir la session au clavier comme à la souris.

## Décisions de mise en œuvre

- À l’ouverture, montrer toute la session. Aligner la courbe de contexte, les tours, les compactages, les erreurs et les éditions. Déplier les pistes des outils, skills, serveurs MCP et sous-agents dans la vue détaillée. Un événement ouvre le diff ou le détail disponible, avec retour au même zoom.
- Partir des intervalles de travail bornés par les événements du harness. Inclure les appels, les tests et les outils. Exclure les attentes de validation attestées et le temps entre tours sans activité. Calculer ensuite l’union des intervalles de tous les fils retenus. Un outil actif pendant l’attente d’un autre fil continue de compter.
- L’absence d’événement ne suffit pas à reconnaître une pause. Si une attente ou une borne reste indéterminée, indiquer la couverture et garder le temps actif partiel ou inconnu. Ne jamais substituer la durée écoulée au temps actif.
- Par défaut, les pauses exclues ne prennent pas de largeur temporelle. Un repère en indique les bornes réelles. En détail, le passage à l’échelle du temps écoulé maintient l’événement sélectionné. Conserver l’ordre du journal à horodatage égal dans un fil. Un événement non daté reste accessible par sa position.
- Le détail vertical suit l’intervalle visible. Une sélection utilise les horodatages d’origine, même de part et d’autre d’une pause. Identifier le début inclus et la fin exclue. Ne pas répartir au prorata un coût dont l’instant est inconnu.
- Au survol ou au focus, présenter le résumé. Un clic ouvre le détail. Ctrl+molette zoome, le glisser déplace la vue et une sélection affiche les statistiques de la période.
- Le double clic zoome sur la cible. Les flèches déplacent la sélection et Échap l’annule. Des commandes visibles offrent ces actions sans geste caché.
- Comparer deux périodes et afficher leurs bornes et mesures disponibles. Cette comparaison est distincte de celle des exécutions A/B/C.
- Garder l’accueil sur l’index. Lire la chronologie détaillée à l’ouverture de la session, hors du rendu. Regrouper les marqueurs denses à l’échelle globale, détailler au zoom et ne rendre que les lignes visibles. Annuler les résultats obsolètes si la source change. Respecter le [budget de performance](../../PRODUCT.md#performance-et-vérification) et la politique d’index.

## Stratégie de test

Utiliser des traces fictives des quatre harness avec pauses, outils chevauchants, événements simultanés et temps manquants. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), ouvrir une session, sélectionner une période autour d’un compactage, zoomer, rejoindre une édition, revenir au même intervalle puis comparer deux périodes. Répéter au clavier et à la souris sans capture.

### Critères d’acceptation

- [ ] Deux intervalles de 0 à 10 s et de 5 à 15 s donnent 15 s de temps actif. Deux sélections adjacentes ne comptent pas deux fois l’événement à leur frontière.
- [ ] Sur 1 h 00 min 45 s, une attente de validation de 12 min et une pause de 45 min laissent 3 min 45 s de travail. Les deux ruptures sont visibles. Basculer d’échelle conserve le même événement.
- [ ] Un outil traversant une pause conserve sa durée. Une borne absente est signalée et ne produit pas de durée inventée.
- [ ] Les pistes et le détail restent synchronisés. Les repères disponibles ouvrent le bon événement et conservent son horodatage réel.
- [ ] Survol et focus donnent le même résumé. Clic, Ctrl+molette, glisser, sélection, double clic, flèches et Échap fonctionnent avec leurs commandes visibles.
- [ ] Deux périodes sélectionnées affichent leurs bornes et statistiques sans modifier une comparaison A/B/C.
- [ ] Sur 50 000 événements, zoomer et revenir à la vue globale pendant le chargement. Seule la dernière sélection apparaît. L’index ne contient ni commande, ni sortie brute, ni diff.

## Hors périmètre

Collecte active, modification des journaux et reconstruction d’événements absents.

## Notes

Prérequis 12 et 20. Cette fiche est la première priorité du chantier.

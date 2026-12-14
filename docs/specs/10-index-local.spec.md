# 10. Retrouver les sessions au démarrage et charger les diffs à la demande

## Problème

Quand je rouvre AgentReplay, j’attends que tous mes journaux soient relus, même si je veux seulement retrouver la dernière session. Conserver une copie des diffs sur disque exposerait une deuxième fois le contenu de mes fichiers.

## Solution

Réutiliser un index local pour afficher l’accueil et les deux bibliothèques. Relire le code dans la source d’origine au moment où j’ouvre une édition.

## Récits utilisateur

1. En tant qu’utilisateur de Codex, je veux retrouver les sessions Desktop et CLI dans la même bibliothèque pour reprendre la plus récente.
2. En tant qu’utilisateur de Copilot CLI, je veux retrouver les journaux et exports rapprochés pour éviter les doublons.
3. En tant que lecteur, je veux que l’activité d’un sous-agent remonte sa session parente pour retrouver le travail récent.
4. En tant que lecteur, je veux consulter les compteurs propres à chaque fil avant d’ouvrir un diff pour choisir une édition.
5. En tant que lecteur, je veux voir le diff et le contexte de l’édition choisie pour vérifier le changement exact.
6. En tant que lecteur, je veux distinguer une édition sans diff d’un chargement en cours pour savoir s’il reste quelque chose à attendre.
7. En tant qu’utilisateur d’un import explicite, je veux limiter les deux bibliothèques aux sources choisies pour isoler mon analyse.
8. En tant que propriétaire du code, je veux que mes contenus restent dans les sources d’origine pour éviter toute copie durable dans le cache.

## Décisions de mise en œuvre

- À froid, conserver le résultat de l’import complet comme référence. En cas de doute sur la validité d’une source, revenir à sa lecture directe.
- Limiter l’index aux informations nécessaires pour identifier les sources et les fils, vérifier leur validité, ordonner les sessions, restituer leurs indicateurs et retrouver les éditions. Les références aux sources restent locales.
- Exclure les prompts, raisonnements, commandes, sorties brutes, contenus de fichiers et diffs, y compris des fichiers temporaires. Aucun stockage en base.
- Distinguer une édition à charger, un diff disponible ou partiel et un diff absent ou illisible. Si la source change entre la sélection et la lecture, revérifier l’identité de l’édition avant tout affichage.
- L’ouverture de la dernière édition depuis l’accueil compte comme une demande de diff. Afficher l’accueil seul ne déclenche aucune lecture de diff.

## Stratégie de test

Comparer les bibliothèques produites par deux lancements indépendants sur les mêmes sources fictives. Reprendre les essais d’import explicite, de fusion des traces et de classement, puis la mesure graphique de l’accueil. Vérifier le résultat visible et les lectures de sources, sans imposer une représentation de l’index.

### Critères d’acceptation

- [ ] Après un premier import, un nouveau processus affiche les mêmes sessions, dates, sous-agents, compteurs et avertissements avec zéro octet de contenu relu dans les journaux inchangés avant l’ouverture d’un diff.
- [ ] Sur plusieurs paires de lancements comparables, la médiane du délai jusqu’à l’accueil diminue à chaud. Consigner séparément le délai avant import, le temps d’import et les octets lus.
- [ ] Ouvrir deux éditions dans l’ordre inverse, dont une partielle, restitue les mêmes diffs et états que l’import complet. Une réponse tardive ne remplace jamais l’édition active.
- [ ] Supprimer la source avant d’ouvrir un diff ne fait apparaître ni code périmé ni contenu d’une autre édition.
- [ ] Après une découverte large, un lancement limité à une seule source ne restaure aucune autre session.
- [ ] Les marqueurs fictifs placés dans les contenus exclus sont absents de tous les artefacts du cache.

## Hors périmètre

Archivage des journaux, synchronisation distante, choix imposé d’un moteur de stockage et optimisation incrémentale des fichiers modifiés.

## Notes

La mesure du démarrage existe déjà. Cette tâche ouvre le chantier du cache. Les tâches 11 et 12 complètent respectivement sa reconstruction et le suivi des sources.

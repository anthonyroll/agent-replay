# 11. Reconstruire ou vider le cache sans toucher aux journaux

## Problème

Une mise à jour du lecteur peut rendre des données indexées obsolètes. Si le cache est illisible ou incomplet, je risque de voir des compteurs erronés ou de perdre l’accès à mes sessions.

## Solution

Écarter les entrées incompatibles et les reconstruire depuis les sources accessibles. Proposer une action explicite pour vider le cache. Quand le cache est indisponible, continuer à lire les journaux directement.

## Récits utilisateur

1. En tant que nouvel utilisateur, je veux ouvrir mes sessions sans préparation du cache pour pouvoir commencer immédiatement.
2. En tant qu’utilisateur après une mise à jour, je veux que les données devenues incompatibles soient recalculées pour retrouver des compteurs fiables.
3. En tant que lecteur, je veux qu’une écriture interrompue soit détectée pour éviter une bibliothèque tronquée présentée comme complète.
4. En tant qu’utilisateur sans droit d’écriture dans le cache, je veux conserver l’accès aux journaux que je peux lire.
5. En tant que propriétaire des données, je veux vider le cache depuis l’application pour retirer les métadonnées conservées localement.
6. En tant qu’utilisateur, je veux conserver mes sources et mes préférences après le vidage pour reprendre mon travail sans reconfiguration.
7. En tant que lecteur, je veux connaître l’issue du vidage pour savoir si des données restent présentes.
8. En tant qu’utilisateur d’un import limité, je veux que toute reconstruction respecte mon périmètre pour éviter de réintroduire des sessions exclues.

## Décisions de mise en œuvre

- Distinguer une première ouverture, une incompatibilité de lecture, un index endommagé et un emplacement inaccessible. La validité dépend de la capacité à interpréter les données, indépendamment du numéro de version affiché de l’application.
- Ne réutiliser une entrée que si sa compatibilité est établie. Une reconstruction interrompue ne doit jamais rendre un état incomplet utilisable comme référence.
- Donner à l’action « Vider le cache » une portée limitée aux données d’indexation d’AgentReplay. Un traitement commencé avant le vidage ne doit pas republier ces données après son achèvement.
- Conserver les préférences d’apparence et de mouvement, les journaux et les artefacts de compilation. Distinguer les erreurs du cache des avertissements d’import, sans recopier de contenu sensible.
- Le prochain chargement peut recréer l’index. Un échec de sauvegarde ne bloque ni la consultation ni l’ouverture des diffs disponibles.

## Stratégie de test

Reprendre les essais d’import avec source inaccessible et de préférences invalides. Faire varier uniquement l’état du cache dans un espace temporaire isolé. Comparer les bibliothèques visibles et les diffs ouverts à ceux d’une lecture directe. Vérifier les effets du vidage sur les données présentes avant l’action.

### Critères d’acceptation

- [ ] Un cache absent, tronqué ou de format incompatible produit le même résultat qu’un import complet, y compris les avertissements concernant les sources.
- [ ] Après une reconstruction réussie, un nouveau lancement peut réutiliser les données compatibles sans relire les journaux inchangés.
- [ ] Avec un cache inaccessible, le lecteur présente les sessions et ouvre un diff depuis la source sans planter ni boucler.
- [ ] Un vidage réussi retire les données de cache. Un second vidage est sans effet nuisible. Le contenu des journaux, les thèmes et les autres fichiers restent identiques.
- [ ] Un échec de vidage est signalé sans annoncer un succès. Une actualisation déjà en cours ne rétablit pas les entrées supprimées.
- [ ] La reconstruction limitée à une source ne fait apparaître aucune session hors périmètre.

## Hors périmètre

Effacement des journaux d’origine, suppression de préférences, migration obligatoire des anciens formats et détection fine des ajouts de fin de fichier.

## Notes

La tâche 10 fournit l’index à protéger. Cette tâche établit la solution de repli utilisée par la tâche 12 lorsqu’une modification ne peut pas être traitée avec certitude.

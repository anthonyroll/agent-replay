# 33. Suivre une session active pendant son exécution

## Problème

Une session peut multiplier les appels ou remplir rapidement le contexte pendant que le développeur travaille dans un autre outil. Il doit pouvoir suivre cette évolution sur un second écran sans imposer de traitement permanent.

## Solution

Dans le mode détaillé, proposer **Suivre en direct** sur une session. Garder ce suivi désactivé par défaut, indépendant des [hooks](32-hooks.spec.md). Le bouton **Actualiser** reste disponible dans les deux modes.

## Décisions de mise en œuvre

- Restreindre le suivi aux sources locales autorisées de la session choisie et de ses sous-agents rattachés. Afficher l’état du suivi et l’heure du dernier relevé connu. Ne pas déclencher une nouvelle découverte pendant un import explicite.
- Réutiliser l’[actualisation incrémentale](12-changements-sources.spec.md). Regrouper les changements rapprochés et ne pas empiler les imports. Ignorer une ligne incomplète jusqu’à sa fin. Écarter les réponses périmées après changement de session.
- Mettre à jour les pistes, les outils en cours lorsqu’ils sont identifiables, le contexte, les sous-agents, les erreurs, les tentatives, les compactages et les compteurs observés. Distinguer une source silencieuse d’une fin confirmée.
- Suivre le dernier événement tant que l’utilisateur y reste. S’il revient à une période antérieure, préserver zoom, sélection et focus. Un indicateur permet de rejoindre les nouveautés.
- **Suspendre** arrête le suivi. À la reprise, rattraper les changements sans doublon. Le retour au mode simple, le retrait du périmètre et la fermeture de l’application arrêtent le suivi. Aucun service résident.
- Une fois disponibles, [Accueil](34-navigation.spec.md) et [Paramètres](22-parametres.spec.md) exposent le même état. Une restauration des préférences ne démarre jamais la surveillance.

## Stratégie de test

Sur une copie temporaire de journaux fictifs, injecter une écriture en deux temps, un sous-agent, un compactage et une rotation. Comparer les résultats à un import complet. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), activer le suivi, remonter dans le temps, suspendre, reprendre puis changer de mode. Instrumenter les lectures à l’arrêt et au repos selon les [critères de performance](../../PRODUCT.md#performance-et-vérification).

### Critères d’acceptation

- [ ] Au lancement et après passage en mode détaillé, aucune surveillance ne démarre avant l’action explicite. Aucun hook n’est requis.
- [ ] Une ligne partielle ne modifie pas les compteurs. Après sa fin, une seule entrée apparaît sur la bonne piste, y compris après rotation.
- [ ] Un sous-agent et un compactage actualisent les vues concernées. Le cumul concorde avec l’import complet sans double comptage.
- [ ] L’arrivée de données laisse une sélection ancienne en place. Rejoindre la fin affiche la dernière activité observée.
- [ ] Après suspension, aucune lecture périodique ne subsiste. Reprendre rattrape le retard sans relire les bibliothèques indépendantes.
- [ ] Changer de fil, revenir au mode simple ou fermer la fenêtre invalide le suivi précédent. Une réponse tardive ne remplace jamais le fil courant.

## Notes

Prérequis 12, 19, 25 et 26. Le suivi coexiste avec la collecte facultative de la tâche 32 sans en dépendre.

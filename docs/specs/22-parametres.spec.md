# 22. Regrouper les réglages de l’application dans un onglet Paramètres

## Problème

Les thèmes se règlent dans le panneau **Apparence**, le cache se vide depuis l’accueil et certains choix de sources se font au lancement. Après la première configuration, il faut pouvoir retrouver et modifier ces choix depuis un même endroit, sans perdre la session en cours.

## Solution

Ajouter un onglet **Paramètres** à la navigation principale. Y regrouper tous les réglages d’AgentReplay dans trois sections, **Harness et sources**, **Apparence et accessibilité** et **Données locales**. Les raccourcis conservés ailleurs doivent refléter les mêmes valeurs et exécuter les mêmes actions.

## Récits utilisateur

1. Je veux ajouter ou retirer un favori et relancer la détection sans refaire tout le premier lancement.
2. Je veux voir quels emplacements sont utilisés et corriger une source que l’application ne trouve plus.
3. Je veux régler indépendamment l’apparence de l’interface et celle du code, puis revenir à mon diff.
4. Je veux savoir quelles données sont conservées et pouvoir vider le cache sans perdre mes préférences.
5. Je veux savoir si un changement s’applique immédiatement, au prochain lancement ou uniquement à la fenêtre actuelle.

## Décisions de mise en œuvre

### Harness et sources

- Reprendre les favoris et la détection de la [première configuration](21-premier-lancement.spec.md). Permettre de relancer ce parcours, d’ajouter ou de retirer un harness et de vérifier les emplacements associés à chacun.
- Permettre de choisir une source locale compatible, de corriger un chemin et de revenir aux emplacements par défaut. Montrer les erreurs à côté de la source concernée. Retirer un chemin de la configuration ne supprime aucun fichier.
- Montrer les changements avant leur application. Après validation, actualiser les bibliothèques concernées et retirer des vues et des comparaisons les fils sortis du périmètre. Une ancienne réponse d’import ou de diff ne doit pas les réintroduire.
- Si des arguments limitent le lancement en cours, afficher cette restriction. Les modifications de sources enregistrées pour les prochains lancements normaux ne peuvent pas élargir le [périmètre explicite](../../GLOSSARY.md#sessions-et-activité) de la fenêtre actuelle.

### Apparence et accessibilité

- Conserver les thèmes indépendants de l’interface et du code et les appliquer immédiatement. Le raccourci **Apparence**, s’il est conservé, ouvre la section correspondante.
- Rendre accessibles ici la [réduction des animations](15-reduction-animations.spec.md) et les [couleurs des indicateurs](19-statistiques-et-sessions.spec.md) dès que ces fonctions sont livrées. Respecter leurs règles et éviter des réglages en double ou sans effet.

### Données locales et persistance

- Expliquer ce que contiennent les index et où ils sont enregistrés. Reprendre l’action [Vider le cache](11-reconstruction-cache.spec.md) et son résultat, y compris si elle est lancée depuis l’accueil. Distinguer le cache des préférences et des journaux.
- Lire les préférences locales existantes à la mise à jour. Un champ invalide ou absent ne doit pas effacer les autres choix. En cas d’échec d’écriture, garder les choix applicables pour la session, signaler ce qui n’a pas été enregistré et permettre de réessayer.
- Conserver la session, le fil, l’édition et la position de lecture lors d’un aller-retour tant qu’ils existent. Prévoir un retour explicite à la vue précédente et un focus clavier visible.

## Stratégie de test

Partir d’un profil vierge, puis de préférences anciennes, partielles ou non modifiables. Utiliser uniquement des sources fictives et un cache isolé. Tester le passage entre l’accueil, un diff long, la comparaison et les paramètres, puis redémarrer. Refaire le parcours avec un import explicite.

### Critères d’acceptation

- [ ] L’onglet est accessible depuis chaque vue principale au clavier et à la souris. Tous les réglages disponibles restent atteignables à 820 × 480, dans les deux thèmes et avec toutes les bibliothèques activées.
- [ ] Les favoris correspondent aux choix du premier lancement. Une nouvelle détection peut être annulée sans effet. Une modification validée se retrouve après redémarrage.
- [ ] Corriger ou retirer une source met à jour les sessions et la comparaison sans supprimer les journaux. Un chemin invalide est signalé sans perdre les autres sources.
- [ ] Pendant un lancement limité, aucun changement de préférence ne fait apparaître de session hors périmètre. Les choix enregistrés sont repris au lancement normal suivant.
- [ ] Modifier le thème du code laisse celui de l’interface intact, et inversement. Revenir au diff conserve le fil, l’édition et la position de lecture si la source est toujours présente.
- [ ] Les raccourcis et l’onglet reflètent les mêmes réglages. Le résultat d’un vidage est cohérent entre les deux vues, y compris en cas d’échec. Sources, favoris et thèmes sont préservés.
- [ ] Un ancien profil conserve ses thèmes. Une préférence invalide ne réinitialise pas les autres. Une écriture impossible est signalée et un nouvel essai réussi persiste après redémarrage.

## Hors périmètre

Configuration des outils tiers, gestion de leurs identifiants, synchronisation en ligne, suppression des journaux et implémentation anticipée des fonctionnalités des tâches 15 et 19.

## Notes

La tâche 21 fournit les choix persistants et la détection. La tâche 11 fournit le vidage. Chaque nouveau réglage d’AgentReplay doit ensuite rester accessible depuis **Paramètres**, même s’il dispose aussi d’un accès contextuel.

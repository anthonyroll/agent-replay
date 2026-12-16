# 17. Harmoniser les transitions sans interrompre la navigation

## Problème

Quand j’enchaîne plusieurs changements de session, d’onglet ou de diff, une transition tardive peut masquer le code que je viens d’ouvrir, ramener l’ancienne sélection ou me faire perdre ma position.

## Solution

Appliquer des transitions courtes et cohérentes aux changements de vue. La dernière action détermine immédiatement ce qui est sélectionné et ce qui reçoit les entrées. L’application reste utilisable pendant chaque transition.

## Récits utilisateur

1. En tant que lecteur, je veux passer de l’accueil à la dernière édition pour retrouver le bon fil sans attendre une animation.
2. En tant qu’utilisateur, je veux passer rapidement de Copilot à Codex puis aux démos pour atteindre directement ma dernière destination.
3. En tant que lecteur, je veux changer d’onglet ou de session sans voir les données du fil précédent sous le nouveau titre.
4. En tant que lecteur d’un sous-agent, je veux revenir à la liste puis au parent sans perdre l’édition que je consultais.
5. En tant que lecteur de code, je veux passer au diff suivant sans superposition des lignes des deux versions.
6. En tant qu’utilisateur des statistiques, je veux ouvrir et fermer une comparaison sans perdre ma référence ni le focus.
7. En tant qu’utilisateur, je veux continuer à naviguer pendant une actualisation sans qu’un résultat tardif annule mon dernier choix.
8. En tant qu’utilisateur des réglages, je veux ouvrir et fermer Apparence et changer de thème sans déplacement du texte.
9. En tant qu’utilisateur du mode réduit, je veux retrouver les mêmes états finaux sans transition animée.

## Décisions de mise en œuvre

- Définir un comportement commun pour les changements de page, d’onglet, de session, de sous-agent et d’édition, ainsi que l’ouverture des réglages, les thèmes, les comparaisons et l’actualisation.
- S’appuyer sur le [guide des animations de GPUI Kit](https://gpui-kit.com/docs/animation/) comme référence de conception. Tout ajout de dépendance nécessite un accord distinct.
- Séparer l’état actif de son effet visuel. Une nouvelle action interrompt l’effet précédent. Aucun ancien panneau ne doit continuer à recevoir les clics ou le focus.
- Conserver la position et le focus pour un contenu qui reste sélectionné. Quand le contenu change, respecter les règles de navigation de la nouvelle vue. Ne pas réutiliser la position d’une autre édition par erreur.
- Afficher un état d’attente explicite si les données manquent encore. Une lecture terminée en retard ne peut remplacer la sélection courante. Un contenu supprimé suit le comportement de repli de la vue.
- Éviter la superposition de deux diffs, les déplacements de lignes et les phases de contraste insuffisant. Avec la réduction active, appliquer directement l’état final et les repères statiques de la tâche 16.

## Stratégie de test

Utiliser le parcours complet sous WSLg avec un diff long, des sous-agents et plusieurs sessions fictives. Reprendre les scénarios de sélection après reclassement, de fermeture de comparaison au clavier et de changement des thèmes. Comparer les états finaux obtenus avec et sans mouvement, y compris lorsque deux lectures se terminent dans l’ordre inverse des demandes.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), passer d’un projet fictif à une session, puis à une piste de sous-agent. Lancer une recherche, l’annuler et revenir au projet. Refaire le parcours à mouvement réduit.

### Critères d’acceptation

- [ ] Le retour au projet conserve les filtres et la position de lecture. Replier la barre pendant le chargement ne déplace ni le focus ni le curseur.

- [ ] Enchaîner plusieurs pages et onglets affiche immédiatement la dernière destination. Attendre ensuite ne fait réapparaître aucune vue intermédiaire.
- [ ] Ouvrir un sous-agent, changer de diff puis revenir au parent rétablit l’édition attendue. Le titre, le contexte et le diff appartiennent toujours au même fil.
- [ ] Déclencher une actualisation pendant la lecture puis changer de session laisse la dernière session choisie active si elle existe encore. Aucune réponse obsolète ne prend sa place.
- [ ] Sur un diff long, ouvrir Apparence, modifier successivement les thèmes puis fermer avec Échap conserve la ligne lue et rend le focus à une cible visible.
- [ ] Ouvrir, modifier et quitter une comparaison au clavier conserve la référence attendue et permet de poursuivre la navigation.
- [ ] Activer la réduction en cours de transition arrête immédiatement le mouvement. La désactiver ne rejoue aucun effet passé.
- [ ] À 820 × 480, répéter rapidement le parcours à la souris puis au clavier dans les deux modes ne laisse ni saut de défilement, ni perte de focus, ni animation en attente.

## Hors périmètre

Refonte des vues, ajout de fonctionnalités d’import, modification du protocole de comparaison et attente artificielle pour prolonger une animation.

## Notes

La tâche 16 fournit les retours d’interaction et la tâche 15 la préférence commune. Le travail peut commencer sur les vues disponibles. La vérification finale couvre aussi les nouveaux parcours du cache, des contrôles et de la comparaison à trois lorsqu’ils sont disponibles.

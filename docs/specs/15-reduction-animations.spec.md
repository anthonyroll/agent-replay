# 15. Respecter la préférence de réduction des animations

## Problème

Quand les mouvements à l’écran me gênent, je veux pouvoir lire un diff et passer d’une session à l’autre sans animation. Je dois quand même savoir quel élément a le focus et quelle édition est sélectionnée.

## Solution

Ajouter un réglage « Réduire les animations » dans **Apparence**. Enregistrer le choix local avec les thèmes et tenir compte de la préférence système si WSLg la transmet. Conserver des indications visuelles immédiates en mode réduit.

## Récits utilisateur

1. En tant qu’utilisateur sensible au mouvement, je veux activer la réduction des animations au clavier pour parcourir l’application confortablement.
2. En tant qu’utilisateur de WSLg, je veux que ma préférence système soit respectée lorsqu’elle est disponible pour ne pas devoir la régler deux fois.
3. En tant qu’utilisateur sans préférence système accessible, je veux pouvoir choisir localement le mode réduit pour obtenir le même confort.
4. En tant que lecteur, je veux qu’un changement de préférence s’applique immédiatement pour interrompre une transition en cours.
5. En tant que lecteur d’un diff, je veux conserver ma position pendant ce changement pour reprendre la lecture à la même ligne.
6. En tant qu’utilisateur du clavier, je veux continuer à distinguer le focus de la sélection pour savoir où agira la prochaine touche.
7. En tant qu’utilisateur régulier, je veux retrouver mon réglage après redémarrage sans perdre mes thèmes.
8. En tant qu’utilisateur d’un ancien profil, je veux conserver mon apparence actuelle lors de la première ouverture après mise à jour.

## Décisions de mise en œuvre

- Appliquer le mode réduit dès le premier affichage si la préférence locale ou la préférence système accessible le demande. Une préférence système inconnue laisse le choix local s’appliquer.
- Distinguer l’état du réglage local du mode réellement appliqué. Si la réduction vient du système, le signaler dans Apparence. Un changement de préférence système ne réécrit pas le choix local.
- Appliquer la même règle aux pages, listes, réglages, démos, comparaisons et diffs. Interrompre les mouvements non essentiels en cours et afficher directement la dernière sélection.
- Conserver les indices statiques de survol, de pression, de chargement, de sélection et de focus. La réduction n’empêche ni le défilement demandé ni l’accès aux actions.
- Préserver les préférences existantes en cas de champ absent ou invalide. Si l’enregistrement échoue, appliquer le choix pour la session en cours et signaler l’échec.

## Stratégie de test

Vérifier le mode visible depuis Apparence et le parcours de lecture sous WSLg. Reprendre les essais de préférences anciennes ou invalides et de contraste. Si l’environnement ne permet pas de changer le signal système, simuler ses trois états à la frontière de l’application sans modifier le système de la personne.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), activer la réduction pendant un zoom de la timeline fictive, ouvrir un sous-agent puis revenir au curseur initial. Vérifier la préférence après relance.

### Critères d’acceptation

- [ ] En mouvement réduit, le zoom et la sélection changent immédiatement. Le focus du clavier et l’instant choisi sont conservés sans animation résiduelle.

- [ ] Quand la préférence système est inconnue ou n’exige aucune réduction, le choix local détermine le mode appliqué.
- [ ] Une demande de réduction du système reste effective même lorsque le réglage local est désactivé. Son origine est visible.
- [ ] Activer la réduction pendant un mouvement affiche tout de suite la cible courante. Aucun effet interrompu ne reprend plus tard.
- [ ] Après redémarrage, la préférence locale et les deux thèmes sont restaurés. Un ancien profil sans préférence de mouvement conserve ses thèmes.
- [ ] Si le fichier de préférences ne peut pas être écrit, le mode choisi reste actif jusqu’à la fermeture et l’échec est indiqué.
- [ ] À 820 × 480, un parcours sur un diff long au clavier puis à la souris conserve le focus, les indications de sélection et la position de lecture dans les deux modes.

## Hors périmètre

Modification des réglages Windows ou Linux, ajout d’une dépendance sans accord, réglage individuel de chaque durée et conception détaillée des transitions.

## Notes

Cette tâche est indépendante du cache et des contrôles. Elle définit le comportement commun que les tâches 16 et 17 doivent respecter. Le support réel du signal système est à vérifier dans WSLg.

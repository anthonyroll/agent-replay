# 16. Rendre les interactions visibles à la souris et au clavier

## Problème

En parcourant une longue liste de sessions, je peux survoler une ligne, garder le focus sur une autre et lire une troisième session. Si ces états se ressemblent, je ne sais plus ce qu’Entrée va ouvrir ni quelle édition est affichée.

## Solution

Donner un retour discret et cohérent à chaque action. Distinguer visuellement la cible du pointeur, celle du clavier et la sélection active. Un clic ou une touche doit produire son effet sans attendre la fin d’une animation.

## Récits utilisateur

1. En tant qu’utilisateur de la souris, je veux reconnaître les lignes et boutons activables au survol pour anticiper mon clic.
2. En tant qu’utilisateur du clavier, je veux repérer le focus après chaque déplacement pour connaître la cible de la prochaine action.
3. En tant que lecteur, je veux que le survol d’une autre ligne laisse ma session sélectionnée identifiable.
4. En tant qu’utilisateur, je veux voir immédiatement qu’une pression a été prise en compte pour éviter de répéter la commande.
5. En tant que lecteur d’un diff long, je veux suivre mon défilement sans que les numéros de ligne ou les signes de modification changent de place.
6. En tant qu’utilisateur de la comparaison, je veux distinguer les fils ajoutés de la ligne qui a le focus pour éviter un retrait involontaire.
7. En tant qu’utilisateur qui actualise les bibliothèques, je veux distinguer une action en cours d’une action à nouveau disponible.
8. En tant qu’utilisateur du mode réduit, je veux bénéficier des mêmes repères immédiatement, même sans mouvement.
9. En tant qu’utilisateur de thèmes différents, je veux garder un contraste lisible sur les fonds clairs, sombres et les lignes du diff.

## Décisions de mise en œuvre

- Harmoniser les états déjà présents sur les boutons, onglets, lignes de session, sous-agents, sélecteurs de comparaison, réglages et commandes des démos. Préserver leurs noms accessibles, leurs rôles et l’ordre de tabulation.
- Le survol indique une cible possible. Le focus désigne la cible du clavier. La sélection représente le contenu affiché ou le choix retenu. Ces indications peuvent coexister sans déplacer le texte.
- Appliquer immédiatement les actions et leur état final. Relâcher une pression annulée ou quitter une cible ne déclenche pas l’action. Une activation produit un seul effet.
- Pendant le défilement, donner un repère de position discret sans imposer de déplacement supplémentaire, détourner le focus ni masquer le code.
- En mode réduit, représenter les mêmes états sans animation. Préserver les signes d’ajout et de suppression, les numéros de ligne et les repères de continuation.

## Stratégie de test

Parcourir les mêmes écrans avec la souris puis avec Tab, Maj+Tab, Entrée, Échap et les touches de défilement prises en charge. Tester les résultats visibles sans dépendre de la durée exacte d’un effet. Reprendre les contrôles de contraste et la navigation WSLg existante avec des sessions fictives et un diff long.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), ouvrir la barre latérale, sélectionner une piste et ouvrir la recherche au clavier, puis recommencer à la souris. Distinguer visuellement focus, survol et sélection dans les deux thèmes.

### Critères d’acceptation

- [ ] Un onglet de harness grisé reste identifiable et atteignable. Sur la timeline, un survol ne déplace pas le curseur sélectionné et le focus donne accès au même aperçu.

- [ ] Avec une session sélectionnée, le focus sur une seconde et le pointeur sur une troisième, les trois états restent distincts. Entrée active la cible du clavier une seule fois.
- [ ] Une pression annulée, un simple survol ou un déplacement du focus ne changent pas la sélection.
- [ ] Dans le sélecteur de comparaison, ajouter et retirer un fil met à jour son état et le compteur une seule fois. La fermeture restitue un focus utilisable.
- [ ] Pendant une actualisation, l’action en cours est identifiable. Des activations répétées ne lancent pas plusieurs lectures concurrentes de la même bibliothèque.
- [ ] Faire défiler rapidement un diff puis arrêter la saisie ne provoque aucun saut, mouvement différé ou perte de focus.
- [ ] À 820 × 480, les deux thèmes d’interface et les trois thèmes de code gardent les textes et repères lisibles. Rejouer le parcours avec la réduction activée donne les mêmes sélections.

## Hors périmètre

Refonte de l’apparence, nouveaux raccourcis, modification des calculs de statistiques et transitions entre vues entières.

## Notes

La tâche 15 définit la préférence de mouvement. La tâche 17 s’appuie sur ces retours pour que le remplacement d’une vue conserve les repères de navigation.

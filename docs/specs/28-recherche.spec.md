# 28. Rechercher dans les sessions avec Ctrl+K

Prérequis 19 et 27.

## Problème

Un utilisateur se souvient du nom d’un fichier ou d’une erreur, mais ignore quel harness l’a traitée. Il doit pouvoir retrouver l’événement sans rouvrir chaque conversation.

## Solution

Ouvrir une recherche locale avec **Ctrl+K** pour retrouver des sessions et leur contenu. Les résultats se précisent progressivement et proposent une action pour rejoindre l’élément trouvé.

- Rechercher les titres, projets, fichiers, skills, serveurs MCP, commandes, erreurs et règles disponibles.
- Interroger d’abord les métadonnées du périmètre autorisé. Élargir sur demande explicite aux commandes, erreurs et conversations dans les journaux. Ne rechercher des règles que dans les sources de consignes déjà ouvertes et autorisées.
- Lire le contenu local nécessaire à la demande sans créer d’index permanent de texte sensible.
- Annoncer la progression et permettre l’annulation. Interrompre la requête précédente à chaque changement et écarter ses réponses tardives. Un changement de périmètre retire les résultats devenus inaccessibles. Ne conserver ni requêtes ni extraits après fermeture.
- Identifier la session et le type de résultat afin de distinguer les homonymes.
- Ouvrir le résultat à son emplacement lorsque celui-ci est disponible.
- Permettre de fermer la recherche et de revenir à la vue précédente.
- Signaler une absence de résultat sans présenter une recherche incomplète comme exhaustive.

## Stratégie de test

Créer des sessions fictives contenant des correspondances dans chaque catégorie, des titres identiques et des données absentes. Contrôler les résultats progressifs et les fichiers persistants après recherche.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), ouvrir la recherche au clavier, lancer une recherche de contenu, suivre un résultat et revenir à la vue précédente.

### Critères d’acceptation

- [ ] **Ctrl+K** ouvre la recherche depuis les vues de navigation et le focus permet de saisir une requête.
- [ ] Chaque catégorie disponible produit un résultat identifiable avec sa session et son type.
- [ ] Deux sessions de même titre restent distinguables et ouvrent chacune le bon élément.
- [ ] La recherche dans les conversations est déclenchée à la demande et indique sa progression.
- [ ] Les résultats apparaissent progressivement et les limites ou sources non parcourues restent visibles.
- [ ] Une action ouvre l’élément trouvé et le retour restaure la vue précédente.
- [ ] Une recherche sans résultat affiche un état explicite.
- [ ] Aucun texte sensible recherché ne persiste dans un index permanent après fermeture ou redémarrage.
- [ ] Une requête annulée ne remplace jamais la suivante. Avec une source explicite, un marqueur présent uniquement dans une autre bibliothèque reste introuvable, même après actualisation.

# 34. Retrouver les nouveautés depuis une barre latérale compacte

Prérequis 19, 27, 28 et 30.

## Problème

Une session peut rester la plus récente plusieurs jours après sa lecture. À l’inverse, la reprise d’un sous-agent peut passer inaperçue. L’accueil doit distinguer ces deux situations sans imposer une deuxième navigation aux utilisateurs du mode détaillé.

## Solution

Proposer une barre latérale rétractable dont l’état est mémorisé. Elle reste minimale en affichage détaillé et donne accès à **Accueil**, **Projets**, **Optimisation**, aux quatre harness, à la recherche et à **Paramètres** lorsque cette vue est prête. Placer les démos dans l’aide.

- En position repliée, afficher les icônes seules avec leurs noms accessibles. Dans les deux modes, garder les entrées générales en haut, les harness ensemble et l’accès à Paramètres en bas. La barre laisse la place au contenu à 820 × 480.
- En position ouverte, afficher le logo et le nom des harness détectés, et le seul logo grisé des autres selon la [tâche 20](20-claude-code-antigravity.spec.md).
- Dans l’accueil simple, présenter la dernière nouveauté non lue de chaque harness et les éléments épinglés sans doublons.
- Afficher au maximum trois points d’attention et l’accès à la recherche.
- Sans nouveauté, montrer discrètement la dernière session consultée.
- Marquer une nouveauté comme vue à l’ouverture de son détail et permettre de la remettre manuellement en non lue.
- Traiter une nouvelle activité de sous-agent comme une activité de la session concernée.
- Mémoriser localement par identité de session le dernier état d’activité consulté, les exceptions manuelles et les épingles. Ces repères restent hors cache et hors fichier de réglages exportable. Une simple réindexation ou une copie de source ne crée aucune nouveauté.
- En affichage détaillé, ajouter période, activité, statistiques et évolution, ainsi que le direct s’il est activé dans la [tâche 33](33-suivi-direct.spec.md).

## Stratégie de test

Employer des sessions fictives sur les quatre harness, avec nouveautés, épingles, activité de sous-agent et état vide. Vérifier les deux modes d’affichage et les deux états de la barre au clavier et à la souris.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), ouvrir un détail, le remettre en non lu, replier la barre puis redémarrer et vérifier les états conservés.

### Critères d’acceptation

- [ ] La barre donne accès aux destinations prévues et son état replié ou ouvert persiste au redémarrage.
- [ ] Repliée, elle affiche les logos seuls avec des noms accessibles. Ouverte, les harness suivent la règle de détection de la tâche 20.
- [ ] L’accueil simple montre au plus une dernière nouveauté non lue par harness et les épingles sans doublons.
- [ ] Trois points d’attention au maximum et la recherche restent accessibles.
- [ ] Sans nouveauté, la dernière session consultée apparaît discrètement.
- [ ] Ouvrir le détail marque la nouveauté comme vue et l’action manuelle la remet en non lue.
- [ ] Une session consultée ne revient pas parmi les nouveautés après relance ou réindexation. Une nouvelle activité du parent ou d’un sous-agent la fait réapparaître une seule fois.
- [ ] Avec un import explicite, une épingle hors périmètre et ses points d’attention restent invisibles. Sans session, l’accueil vide offre l’aide et la reprise de la configuration.
- [ ] Vider le cache ou exporter les réglages ne supprime ni n’exporte l’état de lecture local.
- [ ] Le mode détaillé présente période, activité, statistiques et évolution, avec le direct uniquement lorsqu’il est activé.
- [ ] Les démos sont accessibles dans l’aide et les destinations fonctionnent au clavier et à la souris.

# 19. Lire les statistiques et retrouver une session par son titre

## Problème

Les grandes valeurs de tokens et les durées en secondes avec trois décimales rendent les sessions difficiles à comparer. La fiche réserve une place à RTK même quand il est absent. Dans la liste, un identifiant ou un nom de fichier suffit rarement à reconnaître une conversation.

## Solution

Faire du titre le premier repère de la liste et permettre de rechercher une session par son nom. Dans **Statistiques**, rendre immédiatement lisibles la durée, les tokens entrants et sortants et les erreurs. Garder les autres mesures accessibles et révéler les valeurs exactes au survol ou au focus clavier.

## Récits utilisateur

1. Je veux retrouver une conversation par quelques mots de son titre et distinguer deux sessions de même nom.
2. Je veux parcourir la liste sans voir un identifiant à la place du titre quand aucun fichier n’a été modifié.
3. Je veux lire rapidement les ordres de grandeur et retrouver les valeurs précises sans changer de vue.
4. Je veux que l’application détecte RTK et masque les statistiques associées quand il n’est pas installé.
5. Je veux choisir la couleur de chaque indicateur et pouvoir le laisser neutre.

## Décisions de mise en œuvre

### Liste des sessions

- Utiliser un titre explicitement fourni par les métadonnées autorisées de la session. Si le titre manque, proposer « Session du 14 déc. à 15 h 42 » à partir de la date disponible, ou « Session sans titre ». Ne jamais extraire un titre du premier message. Préserver le [périmètre d’import et la séparation des fils](../../GLOSSARY.md).
- Afficher l’identifiant en plus petit sous le titre dans la liste des sessions avec édition. Sans modification de fichier, masquer l’identifiant dans cette liste. Le conserver dans **Contexte** pour toutes les sessions. Garder l’identifiant comme clé interne, notamment en cas d’homonymie.
- Filtrer localement la bibliothèque active au fil de la saisie sur le nom affiché, sans distinction de casse ni d’accents. Conserver l’ordre par activité et la fiche ouverte tant qu’aucun autre résultat n’est sélectionné. Signaler une liste vide et permettre d’effacer la recherche.

### Mesures et précision

- Afficher par exemple `140,2k` pour `140 237` tokens. Conserver les petites valeurs entières. Proposer `12 min 34 s` pour `754,386 s` et `1 h 08 min` pour les durées longues. Garder les millisecondes pour les durées inférieures à une seconde.
- Donner la valeur complète et son unité au survol et au focus clavier. Réutiliser la convention sur la fiche, dans les coûts, les compactages, les comparaisons et les écarts. Calculer les écarts avant tout arrondi. Préserver les valeurs inconnues, partielles et les zéros observés.
- Détecter automatiquement la présence de l’exécutable RTK dans l’environnement de l’application, sans lancer RTK ni interroger sa base. Ne pas déduire son installation des journaux. Réévaluer sa disponibilité même si l’index des sessions est réutilisé.
- Si RTK est absent, masquer le libellé, la valeur et la note. S’il est présent, proposer de ne montrer une estimation que lorsque la trace du fil en fournit une, zéro compris. Garder les économies estimées distinctes des tokens facturés.

### Présentation retenue — Synthèse

Afficher en tête la durée, les tokens entrants, les tokens sortants et les erreurs. Placer **Activité** et **Modifications** côte à côte, puis les tokens facturés et l’estimation RTK si elle est disponible. Les coûts et les compactages se déplient sur demande. Ouvrir la fiche individuelle et réserver le tableau comparatif à l’action **Comparer** suivie du choix d’une autre session.

### Couleurs des indicateurs

- Tous les indicateurs sont neutres au départ, y compris les erreurs, les ajouts, les suppressions et les écarts. Aucun seuil, signe, thème ou type de donnée ne déclenche de coloration.
- Dans **Couleurs**, choisir un indicateur puis une teinte. Seules les valeurs de cet indicateur changent de couleur. **Neutre** retire ce choix sans modifier les autres indicateurs. Masquer aussi RTK dans ce réglage lorsque sa mesure est absente.
- Conserver les libellés, les unités et les signes, et garantir la lisibilité dans les deux thèmes. Les valeurs indisponibles restent neutres. Le thème du lecteur de diff reste indépendant.

## Stratégie de test

Utiliser des [sessions fictives](../../tests/fixtures) avec et sans titre, homonymes, éditions absentes ou partielles et compteurs connus, nuls ou absents. Simuler la présence de RTK avec un environnement isolé. Vérifier les thèmes clair et sombre, le clavier et la souris à 820 × 480 et à 1 080 × 620.

### Critères d’acceptation

- [ ] Le titre est prioritaire. L’identifiant secondaire disparaît de la liste sans édition, même si le titre manque. Aucun prompt ne sert de titre.
- [ ] Rechercher « paiement » ou « PAIEMENT » retrouve les mêmes noms. « resume » retrouve « Résumé ». Deux titres identiques restent sélectionnables séparément. Effacer la saisie restaure la liste.
- [ ] La durée, les deux compteurs de tokens et les erreurs sont visibles dès l’ouverture à 820 × 480. Le survol et le clavier donnent les mêmes valeurs exactes avec unités.
- [ ] À la première ouverture, toutes les mesures restent neutres, même en présence d’erreurs et de lignes ajoutées ou supprimées. Ouvrir **Couleurs** ou changer d’indicateur ne colore rien.
- [ ] Choisir deux couleurs distinctes, puis rétablir **Neutre** sur un seul indicateur conserve la couleur de l’autre. Vérifier la fiche et la comparaison au clavier et à la souris. Changer de thème n’attribue aucune nouvelle couleur.
- [ ] Un total partiel reste identifiable et une mesure inconnue reste distincte de zéro, y compris dans les comparaisons.
- [ ] Avec la même trace et le même index, retirer RTK de l’environnement masque toutes ses mentions. Le restaurer permet de revoir l’estimation attestée. Aucune économie n’est inventée.
- [ ] La recherche et la consultation des statistiques ne déclenchent aucune lecture de diff. Les compteurs des sous-agents restent distincts de ceux du parent.

## Notes

Le [modèle de session](../../src/imports/mod.rs) actuel ne transporte pas de titre. Avant l’implémentation, vérifier les métadonnées disponibles pour chaque source et leur compatibilité avec la [confidentialité de l’index](../adr/0001-index-sans-contenu.md). Cette fiche complète la [tâche 5 bis](../../PLAN.md#statistiques-et-comparaison-de-sessions).

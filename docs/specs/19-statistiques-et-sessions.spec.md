# 19. Lire les statistiques et retrouver une session par son titre

La [recherche globale](28-recherche.spec.md) doit conserver la fiche ouverte lorsque le filtre masque sa ligne et distinguer les homonymes par leur identité de fil. Une estimation RTK reste distincte des tokens facturés.

## Synthèse

En mode simple, afficher dans la session uniquement ces cinq indicateurs de tête. Garder les détails consultables à la demande. L’accueil reste [minimal](34-navigation.spec.md).

| Indicateur | Définition |
| --- | --- |
| Durée active | Union des intervalles de travail selon la tâche 24. Le temps écoulé reste accessible. |
| Tokens consommés | Entrées et sorties du fil, sans ajouter deux fois les tokens en cache ou de raisonnement déjà inclus. |
| Pic de contexte | Plus forte occupation observée selon la [tâche 25](25-contexte.spec.md), avec la capacité du modèle quand elle est connue. |
| Compactages | Nombre observé, avec état et détails au clic. |
| Erreurs | Échecs observés et dédupliqués du fil sélectionné. |

Le **Mode détaillé** est global et désactivé par défaut. Un réglage local accessible depuis la fiche, puis depuis [Paramètres](22-parametres.spec.md), change la densité sans perdre la sélection ni activer la collecte ou le direct.

- Déplier les pistes, les chiffres par fil et les [cumuls des agents](26-sous-agents.spec.md), le temps écoulé, les durées des outils, les attentes attestées, le délai avant la première édition et les lectures répétées.
- Rendre visibles les entrées, sorties, tokens facturés, coûts observés, RTK si disponible, fréquence des compactages, taux d’échec et taux de réutilisation du cache du modèle. Indiquer pour chaque taux le dénominateur, le périmètre et les limites. Aucun taux si la base est nulle ou incertaine.
- Distinguer une répétition mesurée d’une correction supposée. Les annulations et reprises qualifiées automatiquement dépendent des [hooks facultatifs](32-hooks.spec.md). Ne pas les déduire d’une simple répétition.
- Réserver le tableau comparatif à **Comparer**. Conserver la comparaison libre, puis intégrer le [choix du protocole](31-avant-apres.spec.md). L’ouverture explicite d’un diff ou d’un résultat de recherche reste ciblée.

[Mesures et valeurs partielles](../../src/imports/stats.rs) · [Titres et confidentialité](../../src/imports/restart.rs) · [Sélection, précision et couleurs](../../src/ui/sessions/interaction.rs)

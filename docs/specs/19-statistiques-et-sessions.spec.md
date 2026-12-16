# 19. Lire les statistiques et retrouver une session par son titre

La [recherche globale](28-recherche.spec.md) doit conserver la fiche ouverte lorsque le filtre masque sa ligne et distinguer les homonymes par leur identité de fil. Une estimation RTK reste distincte des tokens facturés.

## Titres de session

L’accueil, la liste, la recherche et la fiche utilisent le même titre. Pour Codex, reprendre le dernier `thread_name` valide de [l’index des noms](https://github.com/openai/codex/blob/main/codex-rs/rollout/src/session_index.rs) du profil autorisé, par identifiant exact du fil. À défaut, conserver le titre explicite du journal, puis le repère par date. Ne jamais déduire un titre du premier message.

Au démarrage et à l’actualisation, prendre en compte un renommage ou le retrait de l’index même si le journal n’a pas changé. Ne pas importer de session depuis cet index seul. Garder les profils Windows et WSL séparés et respecter les chemins fournis explicitement.

- Copilot CLI conserve le titre explicite du journal, y compris les renommages `rename_session` confirmés. À défaut, utiliser le champ `summary` de `workspace.yaml` si son `id` correspond au fil.
- Claude Code privilégie le renommage dans `custom-title.json`, puis le dernier `custom-title` du journal, puis le dernier `ai-title`. Ne pas transmettre le titre aux sous-agents.
- Antigravity ne recherche des titres que sur les systèmes où l’exécutable a été détecté. Sans détection, ne préparer aucun identifiant et ne consulter aucune base ou annotation. Regrouper les conversations importées par profil et interroger sa base en lecture seule, sans charger les aperçus. Réserver les annotations aux titres manquants.

Les fichiers de titres restent facultatifs. Les relire après restauration du cache et limiter leur consultation aux dossiers autorisés. Un fichier journal fourni seul reste autonome.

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

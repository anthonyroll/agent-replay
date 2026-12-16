# AgentReplay

- Journaux non fiables, hors ligne et en lecture seule. Essais sur données fictives. Captures uniquement sur demande.
- Vérifier le diff localement. Confier la validation à la CI de la PR (formatage, compilation, tests et Clippy), sans la reproduire avant un commit ou un push.
- Par défaut, ne lancer aucun test local, même filtré. Seuls un diagnostic ciblé sur un problème précis ou une vérification propre à WSLg justifient une exception. Exécuter alors uniquement les tests nécessaires, jamais la suite complète.
- Dès publication ou mise à jour d’une PR, donner son lien et terminer sans consulter la CI (« CI non vérifiée » si inconnue). Suivre uniquement sur demande ou avant fusion autorisée. En cas d’échec, résumer l’extrait utile.

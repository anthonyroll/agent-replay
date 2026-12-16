# 10. Retrouver les sessions au démarrage et charger les diffs à la demande

Le cache accélère l’accueil sans archiver le travail. La [décision de confidentialité](../adr/0001-index-sans-contenu.md) prime sur la disponibilité immédiate d’un diff. La [mesure du démarrage](../../PLAN.md#tâche-10) reste propre au jeu d’essai utilisé.

[Redémarrage et périmètre d’import](../../src/imports/restart.rs) · [Lecture différée depuis l’accueil](../../src/ui/sessions/interaction.rs)

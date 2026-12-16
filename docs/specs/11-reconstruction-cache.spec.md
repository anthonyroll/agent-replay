# 11. Reconstruire ou vider le cache sans toucher aux journaux

Un cache défaillant doit laisser la bibliothèque consultable. La compatibilité du format prime sur le numéro de version de l’application. Le vidage concerne seulement l’index, y compris si une actualisation est en cours.

[Reconstruction, accès concurrents et vidage](../../src/imports/restart.rs) · [Vidage en cours d’actualisation sous WSLg](../../src/ui/measurement.rs)

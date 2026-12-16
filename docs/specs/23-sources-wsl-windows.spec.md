# 23. Détecter les harness Windows depuis WSL et indiquer la provenance des sessions

La provenance indique quelles sources contribuent au fil. Elle ne prouve pas où l’agent a travaillé. Le dossier courant et le nom du compte Linux ne suffisent pas à autoriser un profil Windows. En cas d’ambiguïté, laisser le choix à l’utilisateur, sans parcourir les profils voisins ni lancer un outil.

[Résolution des profils](../../src/imports/profiles.rs) · [Périmètre, copies et actualisation](../../src/imports/restart.rs) · [Provenance du fil sélectionné](../../src/ui/sessions/interaction.rs)

# 27. Parcourir les projets et filtrer leurs sessions

Dans la liste et le sélecteur de rattachement, afficher le nom du dernier dossier, puis le chemin complet en plus petit. Signaler le nombre de worktrees distincts et identifier le worktree de chaque session.

Regrouper les racines `.codex/worktrees/<id>/<projet>` du même profil avec l’unique racine correspondante de ce profil. Sans racine principale connue, les présenter ensemble sous un chemin observé. Si plusieurs racines correspondent, conserver les choix distincts. Pour `<projet>/.claude/worktrees/<id>`, le chemin indique directement le projet. Ne modifier ni les racines importées ni les corrections enregistrées.

Deux projets homonymes ne justifient pas une fusion. En cas d’ambiguïté, laisser l’utilisateur corriger l’association sans parcourir son dépôt. L’historique, les règles et l’[optimisation](30-optimisation.spec.md) doivent reprendre la sélection et restaurer la position au retour.

[Racines attestées et index](../../src/imports/restart.rs) · [Regroupement des worktrees](../../src/ui/sessions/projects/worktrees.rs) · [Filtres, retours et corrections](../../src/ui/sessions/interaction.rs)

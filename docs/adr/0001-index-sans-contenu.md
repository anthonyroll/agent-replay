# Conserver les métadonnées des sessions et relire les diffs à la demande

L’accueil doit s’ouvrir sans relire les journaux inchangés. Conserver les diffs dans le cache accélérerait leur consultation, mais laisserait une seconde copie de code potentiellement sensible sur le disque.

L’index local ne conserve que les métadonnées utiles au classement, aux compteurs, aux rattachements et à la localisation des éditions. Les prompts, raisonnements, commandes, sorties brutes et contenus de fichiers en sont exclus, y compris pendant une reconstruction.

## Conséquence

Si la source disparaît ou change avant l’ouverture d’une édition, le lecteur doit vérifier le rattachement ou signaler que le diff est indisponible. Le cache ne sert pas d’archive.

Décision issue du [périmètre du cache local](../../PLAN.md#cache-local-des-sessions).

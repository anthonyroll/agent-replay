# 23. Détecter les harness Windows depuis WSL et indiquer la provenance des sessions

## Problème

Quand je lance AgentReplay depuis mon dossier personnel WSL, mes sessions Windows peuvent manquer. Si je relance la même application depuis un projet situé dans mon profil Windows, elles réapparaissent. Je ne sais pas non plus quels journaux proviennent de chaque système quand j’utilise le même harness des deux côtés.

Aujourd’hui, Codex et Copilot CLI ajoutent le profil Windows à la recherche uniquement si le dossier de lancement permet de le déduire. Cette recherche porte sur les journaux. Une installation peut encore être vide et des journaux peuvent subsister après une désinstallation.

## Solution

Sous WSL, rechercher les sources des deux systèmes au lancement normal et lors d’une actualisation, quel que soit le dossier de départ. Conserver une bibliothèque par harness. Si les deux profils contiennent des sessions différentes, les afficher ensemble par dernière activité. Si un seul en contient, ses sessions restent accessibles.

Sur **Accueil**, distinguer les systèmes détectés pour le harness de la provenance de sa dernière session. Par exemple, Codex peut avoir des journaux **WSL + Windows** et sa dernière session porter la mention **Codex CLI · Windows**. Dans la bibliothèque, chaque session indique sa propre provenance.

## Récits utilisateur

1. En tant qu’utilisateur de WSL, je veux lancer AgentReplay depuis n’importe quel projet pour retrouver le même historique.
2. En tant qu’utilisateur de Codex sous Windows uniquement, je veux retrouver mes sessions depuis WSL sans y installer Codex.
3. En tant qu’utilisateur de Copilot CLI sous WSL uniquement, je veux consulter mon historique même si Windows est inaccessible.
4. En tant qu’utilisateur des deux systèmes, je veux voir mes deux historiques Codex ensemble pour retrouver la dernière session sans changer d’onglet.
5. En tant qu’utilisateur de plusieurs harness, je veux retrouver Codex sous Windows et Copilot CLI sous WSL lors du même lancement.
6. En tant qu’utilisateur d’un harness fraîchement installé, je veux distinguer une installation sans session d’un outil dont il reste seulement les journaux.
7. En tant que lecteur de l’accueil, je veux savoir de quel système vient la session proposée avant d’ouvrir son diff.
8. En tant que lecteur d’un fil, je veux distinguer Windows et WSL tout en conservant les indications Desktop, CLI ou sous-agent.
9. En tant qu’utilisateur qui copie ses journaux, je veux retrouver une seule session avec ses deux provenances pour éviter de compter deux fois ses éditions.
10. En tant qu’utilisateur qui reconnecte un lecteur Windows, je veux retrouver les sessions avec **Actualiser** sans relancer l’application.
11. En tant qu’utilisateur d’un poste partagé, je veux que la recherche automatique se limite à mes propres profils pour préserver la confidentialité des autres comptes.
12. En tant qu’utilisateur d’un import explicite, je veux voir uniquement les sources demandées même si les deux profils ont déjà été indexés.

## Décisions de mise en œuvre

### Découverte depuis WSL

- Partager la résolution des profils entre les deux bibliothèques. Examiner indépendamment, pour chaque harness autorisé, les emplacements habituels de la distribution WSL courante et ceux du profil Windows courant. La découverte d’un côté ne met jamais fin à la recherche de l’autre.
- Identifier le profil Windows à partir d’informations locales propres au compte Windows courant, indépendantes du dossier de lancement. Accepter des noms de comptes différents. Ni le nom du compte Linux ni le dossier courant ne suffisent à autoriser la lecture d’un profil. Ne pas énumérer les autres profils, parcourir le disque ou lancer un outil.
- Si le profil est indéterminé, ambigu ou inaccessible, conserver les résultats disponibles et signaler la limite sur l’accueil avec la possibilité d’indiquer les sources au lancement. Ne pas annoncer une absence d’installation. L’absence d’un dossier de sessions dans un profil accessible est un cas normal.
- Pour chaque système, distinguer les indices vérifiables d’installation des journaux lisibles, selon les règles de la tâche 21. Une installation reconnue sans historique indique « Aucune session » sans créer de session fictive. Des journaux seuls restent lisibles. Un exécutable Windows accessible depuis WSL ne vaut pas deux installations.
- Respecter les dossiers de base configurés pour Codex et Copilot CLI, les sessions archivées de Codex et l’export OpenTelemetry configuré. Dès qu’une source est passée en argument, désactiver toute découverte automatique pour les deux bibliothèques, y compris au redémarrage avec les mêmes arguments et à l’actualisation.

### Affichage et actualisation

- Sur la ligne du harness, identifier séparément les installations attestées et les systèmes qui fournissent des journaux lorsqu’ils diffèrent. Afficher la provenance de la session récente et de chaque ligne de la bibliothèque en texte lisible sans couleur ni survol. Conserver l’origine du fil.
- Sur une session, les mentions **WSL**, **Windows** et **WSL + Windows** décrivent les sources qui contribuent au fil. Elles ne prouvent pas où l’agent s’est exécuté. Si la provenance d’une source explicite est indéterminée, afficher **Système inconnu**. Ne jamais la déduire du contenu d’une conversation.
- Conserver les règles de fusion par harness et identité de conversation. Deux accès au même journal ne créent pas deux sources distinctes. Deux copies attestées d’un même fil réunissent leurs provenances sans doubler les compteurs. Préserver les rattachements des sous-agents et le classement par dernière activité.
- Redécouvrir les sources du périmètre d’import avant de réutiliser l’index et recalculer la provenance de chaque fil à partir des contributions retenues. Si une copie disparaît, conserver la session et la sélection tant qu’elles existent encore. Retirer la mention disparue et ouvrir les diffs depuis les seules sources encore valides. Garder l’index local limité aux métadonnées et les journaux en lecture seule, hors ligne.

## Stratégie de test

Vérifier les résultats observables à deux niveaux. Utiliser exclusivement des profils temporaires, des installations simulées, des journaux fictifs et un cache isolé. Neutraliser les indices hérités du poste pour que les tests ne découvrent jamais le profil réel.

- **Import et actualisation.** Reprendre les essais de redémarrage en processus isolé, de copies et de restriction d’un import. Comparer les bibliothèques obtenues à froid, à chaud et après **Actualiser** à un import complet des seules sources attendues. Vérifier les sessions, les provenances, l’ordre, les compteurs et les diffs accessibles.
- **Parcours E2E GPUI.** Reprendre le parcours des sessions récentes et de la sélection après actualisation. Depuis l’accueil, ouvrir une session, parcourir la bibliothèque puis actualiser au clavier après retrait d’une copie. Vérifier les libellés accessibles, le fil sélectionné et le diff affiché, sans capture d’écran.

Rejouer les [E2E GPUI](../../src/ui/sessions/interaction.rs) en filtrant par projet lorsque la tâche 27 sera livrée. Une correction de rattachement ne doit pas changer la provenance attestée.

### Critères d’acceptation

- [ ] Avec des noms de comptes différents, un lancement depuis le dossier personnel WSL, un projet du profil Windows et un dossier neutre donne les mêmes résultats. Même depuis un projet situé dans un autre profil fictif, aucun journal de cet autre compte n’est consulté.
- [ ] Pour Codex et Copilot CLI, les cas WSL seul, Windows seul, les deux et aucun donnent les résultats attendus. Un harness Windows et un autre WSL apparaissent ensemble. Une installation vide d’un côté ne masque pas les journaux de l’autre.
- [ ] Deux sessions distinctes du même harness restent visibles. La session affichée à l’accueil porte son système même si les deux systèmes figurent sur la ligne du harness. Avec la tâche 34, appliquer cette règle à la dernière nouveauté non lue.
- [ ] Une session copiée apparaît une seule fois avec **WSL + Windows**. Retirer puis rétablir la copie Windows actualise le libellé sans doubler les éditions ni perdre la sélection. Un redémarrage conserve le résultat.
- [ ] Un profil Windows ambigu ou indisponible laisse la bibliothèque WSL utilisable. Une fois le profil identifié et accessible, **Actualiser** retrouve ses sessions sans redémarrage.
- [ ] Après un import des deux profils, chacune des options `--codex`, `--copilot` et `--otel` utilisée seule exclut toutes les autres sources, même après actualisation. Hors WSL, la découverte habituelle reste inchangée.
- [ ] À 820 × 480 dans les deux thèmes, les mentions du système sont lisibles sur l’accueil et dans la bibliothèque. Le clavier et la souris permettent d’ouvrir le bon fil et son diff.

## Hors périmètre

Configuration de bienvenue, gestion des favoris, nouveaux harness, recherche dans d’autres distributions WSL, découverte de WSL depuis Windows natif, synchronisation ou déplacement des journaux.

## Notes

La tâche 12 (#3) fournit le comportement de référence pour l’actualisation. Partager la détection avec la tâche 21 (#10) sans attendre son écran de bienvenue. Mettre à jour le guide d’utilisation à la livraison pour expliquer les indicateurs et le recours aux sources explicites.

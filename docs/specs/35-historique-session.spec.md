# 35. Lire les échanges et les actions sous la timeline

Prérequis 19, 24, 25 et 26. À réaliser après les [projets](27-projets.spec.md) et avant la [recherche globale](28-recherche.spec.md).

## Problème

Une longue suite d’horodatages et de libellés génériques comme « Événement Copilot » ne permet pas de reconnaître sa demande ni de comprendre ce qui a précédé un compactage. Le lecteur doit pouvoir parcourir plusieurs heures en quelques secondes, puis vérifier une action précise.

## Solution

Dans **Synthèse**, conserver la [timeline horizontale](24-timeline.spec.md) et les cinq [indicateurs](19-statistiques-et-sessions.spec.md). Remplacer la liste plate située juste en dessous par un historique vertical des échanges. La timeline situe le moment, l’historique montre ce que faisait l’agent. Les deux partagent le même curseur, les mêmes repères et la [charte graphique](../../DESIGN.md).

Réserver la couleur aux repères utiles. Bleu pour la sélection, violet pour le contexte, vert pour une réussite significative, rouge pour une erreur et orange pour un avertissement. Associer forme et libellé à chaque signal. Garder les actions ordinaires neutres et respecter les couleurs personnalisées.

## Récits utilisateur

1. Je reconnais ma demande et la réponse de l’agent sans relire tous les appels d’outils.
2. Je repère un compactage ou une erreur, y compris dans une branche repliée, puis je retrouve l’action du bon agent.
3. Je peux vérifier une modification et revenir à la même seconde sans perdre mon zoom ni mes autres branches.

## Décisions de mise en œuvre

### Un échange, deux niveaux de lecture

- Ouvrir en mode simple par défaut. Présenter chaque demande identifiable, les actions qui lui sont rattachées, puis la réponse finale attestée. Afficher deux lignes de demande et trois de réponse au maximum. **Lire la suite** développe le texte sur place. Garder les messages intermédiaires dans le détail de l’échange.
- Identifier **Vous** par une icône, le harness par son logo et son nom, chaque sous-agent par un symbole et son nom disponible. Maintenir le fil vertical entre les étapes. Utiliser des verbes concrets et des quantités vérifiables. Afficher la durée d’un groupe uniquement si elle est établie.
- Conserver les modifications, appels de skills, lancements de sous-agents, changements de modèle, compactages et erreurs. Masquer les mises à jour de compteurs et les demandes de permission ordinaires. Signaler un refus s’il bloque effectivement une action.
- Le mode détaillé enrichit le même historique avec les pistes disponibles, heures précises, outils, mesures, identifiants et provenance. Proposer **Voir le journal technique** sur demande explicite, y compris pour les événements non reconnus. Conserver la sélection en changeant de mode. Le réglage de fenêtre reste indépendant.
- En mode simple, afficher la date locale de début de session et son ancienneté, par exemple « 16 déc. 2026 · il y a 2 h ». À défaut de début connu, utiliser le premier événement daté. Le déplacement du curseur ne change pas cette date. Utiliser `HH:mm` pour les événements et séparer les journées locales. Réserver les horodatages complets avec décalage au mode détaillé et au journal technique. En cas d’échec de détection, signaler « UTC (fuseau inconnu) ». Conserver les instants d’origine pour le tri, le zoom et les durées.

### Regroupement et exceptions

- En mode simple, résumer les actions de chaque échange sur une ligne repliée, par catégorie, même si elles alternent. Limiter les comptes au fil et à la période affichés. Regrouper les erreurs de l’échange sur une ligne dépliable sans les déclarer identiques. Garder les refus bloquants, les compactages et les changements de modèle visibles. Laisser les pauses sur la timeline horizontale.
- En mode détaillé, regrouper uniquement des actions consécutives de même nature dans le même échange et le même fil. Jusqu’à quatre groupes, les montrer. Dès cinq, replier le bloc d’actions avec le nombre de groupes et les résultats connus. Réunir les échecs identiques consécutifs d’une même opération avec accès à chaque tentative.
- À heure égale, conserver l’ordre du journal dans chaque catégorie. Un fichier lu trente fois représente trente lectures d’un fichier. Conserver l’erreur même après correction. Annoncer sa résolution seulement si une réussite ultérieure est rattachée à cette opération.
- Donner à chaque [sous-agent](26-sous-agents.spec.md) une sous-branche repliée par défaut, reliée à sa propre piste. Afficher le nombre d’erreurs sur la branche et rendre chaque erreur directement accessible, même si les actions du parent sont repliées. Garder séparés les fils sans parent attesté. Éviter les doubles comptes et préserver les chevauchements.

Exemple fictif d’un échange replié. Les détails de l’échec restent consultables après la réussite.

```text
14:02  ● Vous       Corrige le filtre par projet.
       │
       ├─ ▸ 4 lectures · 2 commandes · 3 éditions
       ├─ ▸ Sous-agent · Vérification · 1 erreur
14:05  ├─ ◇ Compactage du contexte
14:06  ├─ ✓ Test du filtre réussi après correction
14:07  ● Copilot    Le filtre conserve le projet sélectionné.
```

### Du curseur à la preuve

| Interaction | Effet attendu |
| --- | --- |
| Survol ou focus clavier | Mettre en évidence la correspondance et présenter le résumé sans déplacer la sélection ni faire défiler l’autre vue. |
| Sélection sur la timeline | Révéler et mettre en évidence l’événement. Ouvrir seulement les branches nécessaires, sans écraser les choix manuels. Si l’événement est purement technique, le rendre consultable ponctuellement. |
| Dépliage d’un groupe | Passer du résumé aux éléments, par exemple de « 3 fichiers modifiés » aux trois fichiers. Distinguer le chevron de l’action de sélection. |
| Sélection d’un élément | Positionner le curseur, synchroniser la piste et le [contexte](25-contexte.spec.md), ouvrir le détail ou le diff disponible. Au retour, restaurer intervalle, défilement, branches et focus. |
| Zoom ou sélection de période | Montrer les actions de la période. Conserver la demande associée antérieure avec la mention « Avant la période », hors des comptes. Respecter les bornes, les pauses et la comparaison de la tâche 24. |

Prévoir des commandes visibles et utilisables au clavier. Animer brièvement le dépliage et la synchronisation, sans retarder une action. Avec la réduction des animations, appliquer immédiatement l’état final et conserver le focus.

### Données partielles et confidentialité

- Fonder les liens sur les rôles, identifiants de fil, bornes de tour et événements attestés. La proximité temporelle seule ne prouve ni le rattachement ni le caractère final d’une réponse. À défaut, montrer les actions connues dans l’ordre et signaler **Historique partiel** si la lacune affecte la lecture. Ne pas inventer de message, de titre, d’heure ou de résultat.
- Si seules des entrées techniques sont disponibles, présenter un seul état explicite avec accès au détail. Deux libellés génériques identiques ne prouvent pas que les actions sont identiques.
- Relire les données nécessaires à l’ouverture explicite d’une session, hors du rendu, localement et en lecture seule. Limiter le chargement au périmètre autorisé et le rendu aux lignes visibles. Annuler les résultats obsolètes si la source change. Afficher le texte comme donnée inerte. Ne copier aucun contenu dans [l’index](../adr/0001-index-sans-contenu.md), les préférences ou l’export.

## Stratégie de test

Utiliser des traces fictives des quatre harness. Couvrir les cas de regroupement et de rattachement par des tests unitaires. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), rejouer le parcours au clavier et à la souris en clair et sombre, notamment à 820 × 480. Vérifier les états accessibles et le contraste effectif sans capture. Ces tests [s’exécutent automatiquement sur la PR](../usage.md#vérification).

Sur une session fictive longue déjà chargée, mesurer séparément le temps pour retrouver un compactage et identifier l’action qui le précède, ou constater que la preuve manque. Viser moins de 30 secondes et appliquer les [critères de performance](../../PRODUCT.md#performance-et-vérification).

### Critères d’acceptation

- [ ] En mode simple, une demande longue occupe deux lignes et sa réponse trois avant dépliage. Les messages intermédiaires, permissions ordinaires et compteurs ne saturent pas le fil. Un refus bloquant reste visible.
- [ ] En mode simple, lecture, édition, lecture donnent « 2 lectures · 1 édition ». En mode détaillé, ces actions forment trois groupes. Quatre groupes y restent visibles et cinq se replient sans masquer les repères importants.
- [ ] Quinze échecs identiques forment une entrée dépliable de quinze tentatives. Une réussite sans lien ne les marque pas comme résolus.
- [ ] Deux sous-agents simultanés gardent leurs propres branches et pistes. Une erreur d’un enfant replié reste dénombrée et accessible sur le bon fil.
- [ ] Survol et focus ne déplacent pas la vue. Une sélection révèle la bonne branche dans les deux sens, y compris à horodatage égal, et respecte les autres replis.
- [ ] Depuis une période de deux minutes dans un échange de vingt minutes, la demande antérieure reste identifiable. Ouvrir un fichier puis revenir conserve le zoom, le focus et la position.
- [ ] Un passage à minuit et un changement d’heure utilisent le fuseau local dans les deux vues. Les instants exacts restent distinguables et les durées inchangées.
- [ ] Le mode détaillé conserve le curseur et donne accès au journal technique sur demande. Une trace partielle ou inconnue ne produit ni fausse réponse finale ni suite de lignes génériques en mode simple.
- [ ] Dans les deux thèmes, chaque repère reste compréhensible sans couleur. La réduction des animations laisse toutes les actions immédiatement accessibles.
- [ ] Une source retirée ne réaffiche aucun extrait périmé. Aucun contenu de conversation ne persiste dans l’index ou l’export et l’accueil à chaud ne relit pas les journaux inchangés.

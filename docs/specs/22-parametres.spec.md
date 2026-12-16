# 22. Regrouper les réglages de l’application dans un onglet Paramètres

## Problème

Les thèmes se règlent dans le panneau **Apparence**, le cache se vide depuis l’accueil et certains choix de sources se font au lancement. Après la première configuration, il faut pouvoir retrouver et modifier ces choix depuis un même endroit, sans perdre la session en cours.

## Solution

Ajouter un onglet **Paramètres** à la navigation principale. Y regrouper tous les réglages d’AgentReplay dans trois sections, **Harness et sources**, **Apparence et accessibilité** et **Données locales**. Les raccourcis conservés ailleurs doivent refléter les mêmes valeurs et exécuter les mêmes actions.

Placer **Paramètres** en bas de la barre latérale rétractable. Centraliser les options progressives et proposer l’export et la restauration volontaires des préférences portables.

## Récits utilisateur

1. Je veux ajouter ou retirer un favori et relancer la détection sans refaire tout le premier lancement.
2. Je veux voir quels emplacements sont utilisés et corriger une source que l’application ne trouve plus.
3. Je veux régler indépendamment l’apparence de l’interface et celle du code, puis revenir à mon diff.
4. Je veux savoir quelles données sont conservées et pouvoir vider le cache sans perdre mes préférences.
5. Je veux savoir si un changement s’applique immédiatement, au prochain lancement ou uniquement à la fenêtre actuelle.
6. Je veux lire les heures dans le fuseau de mon choix et pouvoir revenir à celui du système.
7. Je veux retrouver à la prochaine ouverture le mode de fenêtre que j’ai choisi, y compris depuis les commandes du système.
8. Je veux lire une session sans les panneaux secondaires et retrouver ma vue complète sans perdre ma position.
9. Je veux voir quels harness sont détectés sur mon poste et quels autres harness sont disponibles dans AgentReplay.
10. Je veux activer un mode détaillé global pour enrichir l’accueil et la densité d’affichage.
11. Je veux transférer mes préférences sans exporter de données de session ni d’autorisations de collecte.

## Décisions de mise en œuvre

### Harness et sources

- Répartir les harness pris en charge entre **Détectés sur ce poste** et **Autres harness disponibles**. Afficher pour chacun son logo, son nom, son état de détection et son statut de favori. Garder les noms visibles dans **Paramètres**, y compris lorsque la [barre de navigation](20-claude-code-antigravity.spec.md) affiche uniquement le logo grisé.
- Une installation détectée suffit pour figurer dans le premier groupe, même sans session. Dans le second, distinguer les journaux seuls, l’absence d’indice, un emplacement inaccessible et une détection non effectuée. Permettre le choix manuel dans les deux groupes. Une détection ne modifie pas les favoris sans validation.
- Reprendre les favoris et la détection de la [première configuration](21-premier-lancement.spec.md). Permettre de relancer ce parcours, d’ajouter ou de retirer un harness et de vérifier les emplacements associés à chacun.
- Permettre de choisir une source locale compatible, de corriger un chemin et de revenir aux emplacements par défaut. Montrer les erreurs à côté de la source concernée. Retirer un chemin de la configuration ne supprime aucun fichier.
- Montrer les changements avant leur application. Après validation, actualiser les bibliothèques concernées et retirer des vues et des comparaisons les fils sortis du périmètre. Une ancienne réponse d’import ou de diff ne doit pas les réintroduire.
- Si des arguments limitent le lancement en cours, afficher cette restriction. Les modifications de sources enregistrées pour les prochains lancements normaux ne peuvent pas élargir le [périmètre explicite](../../GLOSSARY.md#sessions-et-activité) de la fenêtre actuelle.

### Apparence et accessibilité

- Proposer **Mode détaillé** comme préférence globale, désactivée par défaut. Il enrichit l’accueil et ajuste la densité d’affichage. Il reste indépendant de l’affichage simplifié d’une session.
- Faire de **Paramètres** la source unique des options progressives des tâches [15](15-reduction-animations.spec.md), [19](19-statistiques-et-sessions.spec.md), [32](32-hooks.spec.md) et [33](33-suivi-direct.spec.md). Les accès contextuels utilisent les mêmes valeurs et actions.

#### Affichage de la fenêtre

- Proposer **Fenêtré**, **Maximisé** et **Plein écran**. Appliquer le choix immédiatement et refléter aussi les changements effectués avec les commandes du système.
- Par défaut, rouvrir l’application dans le dernier mode utilisé avant la fermeture. Ignorer la réduction dans la barre des tâches. Sans préférence exploitable ou si le mode est indisponible, ouvrir une fenêtre visible sur un écran disponible.
- Proposer **Affichage simplifié** indépendamment du mode de fenêtre et mémoriser ce choix. Dans une session, laisser le contenu au premier plan en masquant la navigation et les panneaux secondaires. Retirer les bordures et la barre de titre lorsque le système le permet.
- Garder une commande **Quitter l’affichage simplifié** visible et accessible au clavier. Rétablir la navigation et les panneaux sans changer le mode de fenêtre, l’édition ni la position de lecture. En l’absence de session ouverte, garder la navigation et **Paramètres** accessibles.

#### Thèmes, fuseau horaire et accessibilité

- Conserver les thèmes indépendants de l’interface et du code et les appliquer immédiatement. Le raccourci **Apparence**, s’il est conservé, ouvre la section correspondante.
- Ajouter un réglage **Fuseau horaire**. Sélectionner **Système** par défaut et indiquer le fuseau détecté. Permettre de choisir un fuseau nommé, par exemple `Europe/Paris` ou `America/Toronto`, ou UTC. Enregistrer le choix du système ou le nom du fuseau, jamais un décalage fixe.
- Appliquer le changement immédiatement à toutes les dates et heures, y compris les libellés accessibles. Utiliser le décalage en vigueur à la date de chaque événement. Si le fuseau enregistré est inconnu, le signaler et revenir à **Système**.
- Rendre accessibles ici la [réduction des animations](15-reduction-animations.spec.md) et les [couleurs des indicateurs](19-statistiques-et-sessions.spec.md) dès que ces fonctions sont livrées. Respecter leurs règles et éviter des réglages en double ou sans effet.

### Données locales et persistance

- Proposer un export et une restauration volontaires limités aux thèmes, couleurs, mouvement, affichage, mode, fuseau et favoris. Utiliser une liste blanche explicite. Exclure les données de sessions, historiques, chemins, notes, identifiants, dernières lectures, épingles et autorisations de collecte.
- Montrer un aperçu avant restauration, vérifier les valeurs et demander de valider ou corriger les emplacements locaux séparément. Une annulation ou un format invalide laisse les préférences intactes. Reprendre le parcours de la [tâche 21](21-premier-lancement.spec.md) au premier lancement.
- La restauration n’active ni hook ni suivi direct. Reconstruire les sessions depuis les journaux locaux apportés séparément. Ne modifier aucun fichier de configuration des harness.
- Expliquer ce que contiennent les index et où ils sont enregistrés. Reprendre l’action [Vider le cache](11-reconstruction-cache.spec.md) et son résultat, y compris si elle est lancée depuis l’accueil. Distinguer le cache des préférences et des journaux.
- Lire les préférences locales existantes à la mise à jour. Un champ invalide ou absent ne doit pas effacer les autres choix. En cas d’échec d’écriture, garder les choix applicables pour la session, signaler ce qui n’a pas été enregistré et permettre de réessayer.
- Conserver la session, le fil, l’édition et la position de lecture lors d’un aller-retour tant qu’ils existent. Prévoir un retour explicite à la vue précédente et un focus clavier visible.

## Stratégie de test

Partir d’un profil vierge, puis de préférences anciennes, partielles ou non modifiables. Utiliser uniquement des sources fictives et un cache isolé. Tester le passage entre l’accueil, un diff long, la comparaison et les paramètres, puis redémarrer. Refaire le parcours avec un import explicite.

Dans les [tests E2E GPUI](../../src/ui/sessions/interaction.rs), simuler une détection complète, partielle et vide. Vérifier les changements de mode et la sortie de l’affichage simplifié au clavier et à la souris. Sous WSLg, vérifier la restauration de la fenêtre après un changement depuis le système et un redémarrage, sans capture.

Avec des profils fictifs, vérifier aussi la navigation rétractée, les options progressives et les parcours d’export et de restauration depuis les deux points d’entrée. Examiner le contenu exporté et vérifier les valeurs conservées après annulation ou erreur.

### Critères d’acceptation

- [ ] L’onglet est accessible depuis chaque vue principale au clavier et à la souris. Tous les réglages disponibles restent atteignables à 820 × 480, dans les deux thèmes et avec toutes les bibliothèques activées.
- [ ] Une installation sans session apparaît dans **Détectés sur ce poste**. Un outil dont seuls les journaux subsistent reste identifiable dans **Autres harness disponibles**. Si aucune installation n’est détectée, tous les harness pris en charge restent visibles et sélectionnables.
- [ ] Après validation d’une nouvelle détection, chaque harness apparaît une seule fois. La liste et la barre de navigation reflètent le même état de détection, indépendamment des favoris.
- [ ] Les favoris correspondent aux choix du premier lancement. Une nouvelle détection peut être annulée sans effet. Une modification validée se retrouve après redémarrage.
- [ ] Corriger ou retirer une source met à jour les sessions et la comparaison sans supprimer les journaux. Un chemin invalide est signalé sans perdre les autres sources.
- [ ] Pendant un lancement limité, aucun changement de préférence ne fait apparaître de session hors périmètre. Les choix enregistrés sont repris au lancement normal suivant.
- [ ] Modifier le thème du code laisse celui de l’interface intact, et inversement. Revenir au diff conserve le fil, l’édition et la position de lecture si la source est toujours présente.
- [ ] Après fermeture et relance, le dernier mode utilisé est restauré pour chacun des trois modes, qu’il ait été choisi dans **Paramètres** ou depuis le système. Une fenêtre réduite ou un mode indisponible ne rend jamais l’application inaccessible.
- [ ] L’affichage simplifié persiste après redémarrage. Dans un diff, il masque la navigation, les panneaux secondaires et, si possible, les décorations de la fenêtre. Le quitter au clavier ou à la souris restitue le même diff à la même position, sans quitter le plein écran s’il était actif.
- [ ] Le fuseau suit le système par défaut. Un choix manuel persiste après redémarrage et le retour à **Système** rétablit l’heure locale. Vérifier un passage à minuit et un changement d’heure sur l’accueil, dans les listes, les éditions et les compactages, sans réimport ni modification du tri ou des durées.
- [ ] Les raccourcis et l’onglet reflètent les mêmes réglages. Le résultat d’un vidage est cohérent entre les deux vues, y compris en cas d’échec. Sources, favoris et thèmes sont préservés.
- [ ] Un ancien profil conserve ses thèmes. Une préférence invalide ne réinitialise pas les autres. Une écriture impossible est signalée et un nouvel essai réussi persiste après redémarrage.
- [ ] **Paramètres** reste accessible en bas de la barre latérale rétractée au clavier et à la souris. Le mode détaillé est désactivé par défaut, enrichit l’accueil et ajuste la densité sans modifier l’affichage simplifié.
- [ ] Les options des tâches 15, 19, 32 et 33 sont accessibles depuis **Paramètres** dès leur livraison. Les accès contextuels reflètent les mêmes choix.
- [ ] L’export contient uniquement les champs autorisés. Aucune donnée de session, aucun chemin, historique, note, identifiant, dernière lecture, épingle ou autorisation de collecte n’y figure.
- [ ] La restauration prévisualise les choix et permet de corriger les emplacements locaux. Annuler ou fournir un format invalide préserve les choix existants. Aucun hook ni suivi direct n’est réactivé et aucun fichier des harness n’est modifié.

## Hors périmètre

Configuration des outils tiers, gestion de leurs identifiants, synchronisation en ligne, suppression des journaux et implémentation anticipée des fonctionnalités des tâches 15 et 19.

## Notes

Prérequis de la tâche 22 — [Tâche 11](11-reconstruction-cache.spec.md) et [tâche 21](21-premier-lancement.spec.md). Voir aussi [Navigation](34-navigation.spec.md).

La tâche 21 fournit les choix persistants et la détection. La tâche 11 fournit le vidage. Chaque nouveau réglage d’AgentReplay doit ensuite rester accessible depuis **Paramètres**, même s’il dispose aussi d’un accès contextuel.

# 21. Configurer AgentReplay au premier lancement et détecter les harness installés

## Problème

AgentReplay distingue les installations et les journaux des quatre harness. Il reste à choisir lesquels suivre. Un outil neuf peut n’avoir aucune session, et des journaux peuvent subsister après sa désinstallation.

## Solution

Afficher un écran de bienvenue interactif (splash screen) au premier lancement. Proposer **Choisir mes favoris**, **Détecter automatiquement**, **Restaurer une configuration** et **Passer**. Montrer les résultats de la détection et laisser l’utilisateur corriger sa sélection avant d’ouvrir les bibliothèques choisies.

## Récits utilisateur

1. Je veux choisir mes harness favoris sans connaître le chemin de leurs journaux.
2. Je veux laisser AgentReplay repérer les outils installés sur mon poste, puis écarter ceux que je ne souhaite pas suivre.
3. Je veux retrouver les sessions d’un outil désinstallé ou sélectionner un outil que la détection a manqué.
4. Je veux pouvoir découvrir l’application sans configurer de source et reprendre la configuration plus tard.
5. Je veux retrouver mes choix dès le lancement suivant et conserver mes thèmes après une mise à jour.

## Décisions de mise en œuvre

### Premier lancement

- Au premier démarrage sans source explicite, afficher l’écran avant tout import. Présenter brièvement ce que l’application lit et conserve localement. Laisser le temps de choisir, sans fermeture automatique.
- **Choisir mes favoris** affiche les harness pris en charge et permet d’en sélectionner plusieurs. **Détecter automatiquement** propose une sélection modifiable. Les deux parcours aboutissent au même récapitulatif.
- **Continuer** ouvre l’accueil et charge les favoris validés. **Passer** ouvre l’accueil sans import et laisse les démos accessibles. Proposer de reprendre la configuration depuis l’accueil vide, puis depuis [Paramètres](22-parametres.spec.md) lorsque cet onglet est disponible.
- Mémoriser localement la fin du parcours et la sélection, y compris une sélection vide. Une fermeture avant validation permet de reprendre au lancement suivant. Conserver les préférences d’un ancien profil. Une erreur d’écriture doit être visible et laisser le choix actif pour la session en cours.
- Un lancement avec des sources explicites ouvre directement les seules sources indiquées. Il ne déclenche ni cet écran ni la détection, ne remplace pas les favoris et ne marque pas la première configuration comme terminée.
- **Restaurer une configuration** utilise le même parcours que la restauration volontaire de [Paramètres](22-parametres.spec.md). Prévisualiser les préférences portables autorisées avant validation et demander de vérifier ou corriger les emplacements locaux. Annuler ou refuser un format invalide laisse les choix existants intacts.
- Une configuration ne contient aucun historique de session et ne réactive aucun hook ni suivi direct sans action distincte. Reconstruire les sessions uniquement depuis les journaux locaux apportés séparément. Ne modifier aucun fichier de configuration des harness.

### Détection locale

- Rechercher en arrière-plan des indices d’installation vérifiables pour chaque harness pris en charge, par exemple un exécutable accessible ou une installation d’application reconnue. Examiner séparément les emplacements habituels des journaux. Ne pas déduire une installation de la seule présence d’un dossier de sessions.
- Distinguer une installation détectée avec ou sans journaux, des journaux seuls, une absence d’indice et un emplacement inaccessible. Rendre la sélection manuelle possible dans tous les cas. Regrouper les variantes d’un même harness et éliminer les doublons.
- Limiter les vérifications aux emplacements connus du poste et au profil courant, y compris le profil Windows identifiable sous WSL. Ne pas parcourir le disque entier ou les autres profils. Ne lancer aucun outil, ne lire aucun contenu de conversation pendant la détection et ne faire aucun appel réseau.
- Après validation, **Actualiser** respecte les favoris. Une nouvelle détection suggère les changements et laisse l’utilisateur décider de les appliquer. Un résultat tardif ne remplace jamais un choix manuel.

## Stratégie de test

Utiliser des profils temporaires isolés, des installations simulées et des journaux fictifs. Couvrir un poste vide, des outils installés sans historique, des journaux orphelins, un emplacement inaccessible, des doublons Windows et WSL et un ancien profil avec thèmes. Compter les lectures de journaux et tester deux démarrages successifs par parcours.

Dans les [tests E2E GPUI](../../src/ui/sessions/interaction.rs), exercer la restauration depuis le premier lancement avec des profils fictifs, un fichier valide, un format invalide et des emplacements locaux à corriger. Vérifier l’annulation et l’absence de lecture de sessions avant validation.

### Critères d’acceptation

- [ ] Au premier lancement normal, l’écran est utilisable au clavier et à la souris à 820 × 480 dans les deux thèmes. Aucun contenu de journal n’est lu avant validation.
- [ ] Le choix manuel de deux favoris ouvre uniquement leurs bibliothèques. Après redémarrage, l’écran ne revient pas et **Actualiser** conserve ce périmètre.
- [ ] La détection distingue un outil installé sans session de journaux seuls. Une installation repérée plusieurs fois apparaît une seule fois. Un emplacement inaccessible ne bloque pas les autres résultats.
- [ ] La liste détectée est modifiable avant validation. Retirer un outil empêche l’import de ses sessions, même si elles étaient déjà indexées.
- [ ] **Passer** reste possible sans outil détecté. L’accueil vide permet de reprendre la configuration. Fermer l’application avant de finir le parcours ne vaut pas validation.
- [ ] Un lancement avec une source explicite ignore le parcours et les favoris sans modifier les préférences. Le démarrage normal suivant reprend l’état antérieur.
- [ ] Les thèmes existants sont conservés. Une sauvegarde impossible est signalée sans annoncer que le choix sera restauré.
- [ ] La restauration affiche les préférences portables avant validation et permet de corriger les emplacements locaux. Une annulation ou un format invalide ne modifie aucun choix.
- [ ] La restauration ne lit aucun historique depuis les réglages, ne réactive aucun hook ni suivi direct et ne modifie aucun fichier de configuration des harness. Les sessions sont reconstruites depuis les journaux locaux fournis séparément.

## Hors périmètre

Installation ou lancement des harness, modification de leurs réglages, connexion à un compte et surveillance continue des installations.

## Notes

Prérequis de la tâche 21 — [Tâche 20](20-claude-code-antigravity.spec.md).

Couvrir Codex, Copilot CLI, Claude Code et Antigravity. Le parcours de restauration est défini ici et réutilisé depuis Paramètres. Les deux entrées partagent les mêmes favoris et règles de validation.

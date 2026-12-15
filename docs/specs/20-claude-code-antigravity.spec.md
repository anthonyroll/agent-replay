# 20. Lire les sessions de Claude Code et de Google Antigravity

## Problème

Une même tâche peut commencer dans Claude Code, se poursuivre dans Antigravity et se terminer dans Codex. Aujourd’hui, seules les sessions de Codex et de Copilot CLI sont consultables dans AgentReplay. Il manque une partie du travail au moment de comparer les exécutions.

## Solution

Ajouter deux bibliothèques distinctes, **Claude Code** et **Antigravity**. Pour chacune, retrouver la dernière session depuis l’accueil, parcourir ses fils, ouvrir les éditions disponibles et comparer les mesures observées avec celles des autres harness.

Dans la barre de navigation, afficher **le logo et le nom** de chaque harness détecté. Pour un harness non détecté, afficher **uniquement son logo grisé**.

## Récits utilisateur

1. Je veux ouvrir un journal de Claude Code ou d’Antigravity sans relancer l’outil qui l’a produit.
2. Je veux retrouver la dernière activité d’une conversation, y compris celle de ses sous-agents.
3. Je veux savoir quelles modifications ont abouti et lesquelles ne disposent pas d’un diff consultable.
4. Je veux comparer deux sessions de harness différents en distinguant une mesure inconnue d’une valeur nulle.
5. Je veux limiter un import à des fichiers choisis, même si d’autres sessions sont déjà indexées sur mon poste.
6. Je veux repérer les harness détectés dans la barre de navigation et pouvoir consulter les anciennes sessions d’un outil désinstallé.

## Décisions de mise en œuvre

### Barre de navigation

- Conserver un onglet par harness pour **Codex**, **Copilot CLI**, **Claude Code** et **Antigravity**. Appliquer la règle d’affichage à chaque onglet indépendamment de l’onglet actif.
- Reprendre les critères de détection de la [tâche 21](21-premier-lancement.spec.md). Une installation détectée suffit, même sans session. La présence de journaux seuls ne prouve pas l’installation. Un import explicite ne déclenche aucune détection supplémentaire.
- Conserver le nom accessible de chaque onglet et la navigation au clavier et à la souris, même lorsque seul le logo grisé est visible.

### Sources locales

- Pour [Claude Code](https://code.claude.com/docs/en/how-claude-code-works), prendre en charge les journaux JSONL de projet sous `~/.claude/projects/`.
- Pour [Google Antigravity](https://antigravity.google/docs/hooks/), cibler les fichiers `brain/<conversationId>/.system_generated/logs/transcript.jsonl` sous les racines locales documentées de l’application, de la CLI et de l’IDE. Regrouper ces variantes dans une même bibliothèque et préciser leur origine si elle est vérifiable.
- Pour chaque lecteur, accepter un fichier ou un dossier indiqué explicitement et reconnaître les emplacements usuels lors de la découverte autorisée. Documenter les sources prises en charge et les limites constatées. Une installation peut ne fournir aucun journal exploitable.
- Respecter le [périmètre d’import](../../GLOSSARY.md#sessions-et-activité) pour les quatre bibliothèques. Lire les journaux existants sans lancer de harness, installer de hook ni contacter de service. Ne lire ni identifiants de connexion ni fichiers du projet pour compléter une trace.

### Sessions et éditions

- Distinguer les sessions par harness et identité de conversation. Éviter les doublons en cas de copie et rattacher un sous-agent uniquement sur preuve. Son activité contribue à la date du parent, ses compteurs et ses éditions restent séparés.
- Alimenter **Contexte**, **Modifications**, **Statistiques** et **Comparer** avec les données attestées. Distinguer un appel d’outil, une édition confirmée et un diff disponible. Indiquer les mesures absentes, partielles ou non comparables.
- Appliquer aux deux bibliothèques la [politique de l’index](../adr/0001-index-sans-contenu.md), la lecture des diffs à la demande, la reconstruction et le vidage. Signaler un format illisible sans masquer les autres sessions ni exposer le contenu de la trace.

## Stratégie de test

Créer des journaux fictifs propres à chaque format. Inclure deux conversations de même identifiant dans des harness différents, une copie, un sous-agent, une ligne invalide, une modification confirmée et une tentative échouée. Comparer les résultats de l’import direct, du redémarrage avec index et de l’actualisation. Vérifier les quatre bibliothèques à 820 × 480 au clavier et à la souris.

Dans les [tests E2E GPUI](../../src/ui/sessions/interaction.rs), simuler un poste sans harness détecté, puis une détection partielle et enfin les quatre installations. Vérifier le rendu des onglets et leur nom accessible avant et après un changement de sélection.

### Critères d’acceptation

- [ ] Pour chacun des quatre harness, une installation détectée affiche le logo et le nom dans la barre de navigation, même sans session.
- [ ] Sans installation détectée, seul le logo grisé apparaît dans l’onglet, même si des journaux subsistent. L’onglet conserve son nom accessible et reste utilisable au clavier et à la souris.
- [ ] Un import de chaque nouvelle source, seule puis avec les trois autres harness, affiche la bonne bibliothèque, la dernière activité et les fils attendus. Codex Desktop et CLI restent regroupés.
- [ ] Les identifiants identiques entre harness restent distincts. Une copie ne double ni les éditions ni les compteurs. Le sous-agent conserve ses propres données.
- [ ] Une tentative échouée ne crée aucune édition. Un diff disponible s’ouvre depuis la source. Une édition sans diff reste visible avec une indication explicite.
- [ ] La comparaison reprend les valeurs de la fiche individuelle et n’invente aucun zéro ni écart pour les mesures indisponibles.
- [ ] Après un import large, un lancement limité à une seule source n’affiche aucune autre session, même après **Actualiser**. Un journal invalide laisse les autres sources lisibles.
- [ ] À périmètre inchangé, le redémarrage avec index restitue les mêmes sessions sans relire le contenu des journaux. Le vidage retire les nouveaux index sans modifier les sources ni les préférences.
- [ ] Aucun marqueur fictif de prompt, raisonnement, commande, sortie brute, contenu de fichier ou diff ne figure dans les index, les fichiers temporaires ou les avertissements.

## Hors périmètre

Installation des harness, collecte en direct, synchronisation en ligne, déchiffrement de formats privés et fusion automatique de conversations entre produits.

## Notes

Partager la détection avec la [tâche 21](21-premier-lancement.spec.md) sans attendre son écran de bienvenue. Le choix des favoris relève de cette dernière. Vérifier séparément les données disponibles dans chaque format avant d’annoncer la couverture d’un indicateur.

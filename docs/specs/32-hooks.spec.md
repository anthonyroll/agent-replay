# 32. Repérer les corrections avec des hooks facultatifs

## Problème

Une commande répétée, un diff annulé ou une reprise manuelle peuvent expliquer pourquoi une session mérite d’être relue. Une répétition peut aussi être intentionnelle. Collecter systématiquement ces signaux ralentirait tous les utilisateurs.

## Solution

Permettre à l’utilisateur d’activer séparément chaque hook pour un couple projet et harness. Par défaut, aucun hook installé, aucune collecte et aucun diagnostic automatique de correction. La lecture habituelle des événements, des erreurs et des diffs reste disponible.

## Décisions de mise en œuvre

- Montrer le périmètre, les données requises et les étapes d’activation, de suspension et de retrait. L’utilisateur effectue l’installation. Ne jamais modifier automatiquement la configuration d’un harness. Indiquer les sources incompatibles.
- Réutiliser d’abord les traces autorisées. Le hook ne dépose localement que le complément nécessaire au rapprochement, par exemple un horodatage, un type et une référence d’événement. Exclure les prompts, secrets, commandes, extraits de code et sorties brutes. Ni analyse dans le hook, ni appel réseau, ni attente d’AgentReplay.
- Analyser côté lecteur les annulations d’édition, reprises d’un même fichier, suites d’échecs identiques, demandes répétées, échecs après compactage et travaux d’un sous-agent remplacés. Rapprocher uniquement les faits documentés. Indiquer les cas non observables et la période de couverture.
- Proposer sur la [timeline](24-timeline.spec.md) un point de navigation vers la séquence et son motif. Permettre de confirmer, écarter ou marquer manuellement un événement. Conserver cette annotation localement, hors index et hors export. Un événement postérieur au compactage ne démontre pas une régression causée par celui-ci.
- [Optimisation](30-optimisation.spec.md) présente ces observations par session. Pour l’[avant/après](31-avant-apres.spec.md), une période sans collecte reste inconnue. Distinguer les annotations humaines des détections.
- Le retrait arrête les nouveaux relevés. Un événement invalide, en double, tardif ou hors périmètre ne doit ni interrompre le travail du harness ni contaminer une autre session.

## Stratégie de test

Sur deux projets fictifs, simuler un harness compatible et un second sans hook. Mesurer le même scénario désactivé puis activé, application ouverte puis fermée. Relever durée ajoutée, volume et nombre de dépôts. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), activer un seul hook, rejoindre son repère, le qualifier puis suspendre la collecte.

### Critères d’acceptation

- [ ] Un profil vierge ou restauré n’ajoute aucun appel au harness. Le passage au mode détaillé et l’activation du direct ne changent rien.
- [ ] Sélectionner un seul projet et un seul hook ne collecte rien pour les autres. Désactiver puis retirer ce hook interrompt les nouveaux relevés.
- [ ] Un doublon crée un seul repère. Deux échecs suivis d’une réussite restent consultables sans conclure que les essais étaient inutiles.
- [ ] Une modification annulée et un travail de sous-agent repris mènent aux événements correspondants. Le lecteur distingue le signal automatique du choix manuel.
- [ ] Sans preuve suffisante, aucune correction n’est inventée. Une période sans collecte ne reçoit pas un total nul.
- [ ] L’application fermée ou un dépôt indisponible ne bloque pas la tâche. Les relevés sont limités aux métadonnées annoncées et le surcoût mesuré est consigné.

## Hors périmètre

Installation silencieuse, surveillance permanente et modification des journaux ou fichiers de configuration des harness.

## Notes

Prérequis 27 et 30. L’accès depuis [Paramètres](22-parametres.spec.md) reprendra les mêmes choix.

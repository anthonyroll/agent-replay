# 30. Repérer les optimisations possibles

## Problème

Une extension peut être annoncée à chaque session sans être chargée, ou chargée sans être invoquée. Pour décider de revoir sa configuration, il faut savoir ce qui est réellement observé et retrouver les sessions concernées.

## Solution

Après les tâches [19](19-statistiques-et-sessions.spec.md), [27](27-projets.spec.md) et [29](29-audit-regles.spec.md), proposer un onglet filtrable par projet, harness et période. Ventiler les observations par session et extension, notamment skills, MCP, hooks et agents. Les [sous-agents](26-sous-agents.spec.md) restent rattachés à leurs fils.

## Décisions de mise en œuvre

- Dans **Optimisation**, commencer par un constat court, la période et le nombre de sessions observables. Déplier les éléments par extension, puis par session. Un clic rejoint l’instant concerné. Le retour conserve les filtres.
- Séparer disponibilité, chargement, invocation, réussite et échec. Pour un serveur MCP, distinguer la mise à disposition de ses outils de leurs appels. Indiquer fréquence, temps, erreurs et coût documenté par agent, skill, hook ou serveur. Montrer l’évolution si les périodes sont comparables.
- Calculer les fréquences sur les sessions pour lesquelles le signal existe. Distinguer zéro invocation, données manquantes et sources incompatibles. Un outil de secours rarement utilisé peut rester indispensable.
- Pour chaque économie potentielle, donner l’hypothèse, l’unité et la couverture. Retenir uniquement les contributions de chargement identifiables et non recouvrantes. Ne pas convertir des octets en tokens exacts ou extrapoler aux sessions absentes. Réserver les écarts mesurés à la [comparaison avant/après](31-avant-apres.spec.md).
- Proposer une vérification concrète, le chemin vers les réglages concernés et la consultation manuelle du fichier choisi. Aucun chemin lu dans un journal n’autorise son ouverture. Ne pas éditer, désactiver ou exécuter une extension.
- Les repères automatiques de correction nécessitent l’activation explicite des [hooks](32-hooks.spec.md). Les mesures déjà présentes dans un journal restent exploitables sans installation.

### Repérer les échecs récurrents d’une extension

> **Exemple fictif** — L’outil MCP `catalogue.search` a dépassé le délai trois fois dans deux des trois sessions évaluables. Dans l’une d’elles, la même opération a ensuite réussi. Une quatrième session reste indéterminée.

Déplier le constat pour retrouver chaque tentative sur le bon fil, voir les réussites liées et choisir une vérification, par exemple consulter le délai configuré pour ce serveur. Un échec d’appel ne suffit à établir ni sa cause ni le résultat de la tâche.

| Motif initial | Preuve requise | Limite |
| --- | --- | --- |
| Délai dépassé | Appel en échec avec code structuré reconnu par le lecteur du harness, par exemple `ETIMEDOUT`. | Une durée élevée ou le mot « timeout » dans une sortie ne suffisent pas. Sans code exploitable, garder l’échec générique. |
| Refus bloquant | Décision explicite de refus qui bloque l’action identifiée. | Une demande de permission seule ne suffit pas. Si l’appel n’a pas démarré, ne pas compter d’invocation. |
| Échec suivi d’une réussite | Réutiliser le lien de l’[historique](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/activity/exchanges.rs#L122-L153) entre tentatives de la même opération, dans le même échange et le même fil. | Garder les échecs. Un succès voisin ou du parent ne les résout pas. Sans lien, afficher « aucune réussite liée attestée ». |

**Calcul par motif**

- Utiliser des détecteurs locaux intégrés, déterministes et versionnés. Par session, indiquer **observé** avec au moins une preuve localisable, **non observé** si les données requises sont complètes et le motif absent, **indéterminé** sinon. Distinguer les formats incompatibles et les cas non applicables.
- Pour chaque projet, harness, extension, outil et version du détecteur, afficher les sessions avec le motif sur les sessions évaluables (observé + non observé). Donner les inconnues à part. Partir des appels attestés pour les délais et des actions soumises à autorisation pour les refus. Aucun taux sur base nulle ou incertaine.
- Afficher « récurrent » à partir de **deux sessions distinctes** après filtrage. Plusieurs motifs ou fils d’une session comptent une seule fois dans le total des sessions touchées. Dédupliquer un appel commun au journal et à OpenTelemetry par identité attestée dans son fil.
- Cumuler une seule fois par appel en échec les durées et coûts directement attribuables, avec unité et couverture. Ces mesures ne quantifient ni le temps actif perdu ni un gain possible. Les diagnostics automatiques de correction restent réservés aux hooks de la fiche 32.

**Lecture locale**

Calculer à la demande sur les seules sources autorisées et filtrées, hors du rendu. Réutiliser les [résultats structurés](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/activity/narrative.rs#L232-L249) et la [déduplication des appels](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/stats.rs#L307-L330). Normaliser les codes reconnus avant que [`error_text`](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/activity/narrative.rs#L167-L171) ne privilégie le message. L’[identité d’opération](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/activity/narrative.rs#L209-L220) contient les arguments. Continuer à la [supprimer après rapprochement](https://github.com/anthonyroll/agent-replay/blob/b856979818fd01c5dabcc6045b25b3fe500bee1a/src/imports/activity.rs#L295-L300). Ne conserver en mémoire pour ces constats que les catégories, compteurs et références d’événements. Invalider les résultats si la source, la sélection ou la version du détecteur change. Fonctionner sans modèle, réseau, script importé ni collecte supplémentaire.

## Stratégie de test

Utiliser quatre sessions fictives. Trois attestent le chargement du même outil, dont une son invocation. Deux chargements sans appel mesurent chacun 300 tokens de contexte. Le quatrième journal ne renseigne pas ce serveur. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), déplier le constat, ouvrir la session source, revenir puis changer la période.

### Cas complémentaires sur les échecs

Utiliser un second jeu fictif, indépendant du scénario des 600 tokens. Même projet, même harness et même outil MCP dans les quatre sessions.

| Session | Trace | Résultat attendu |
| --- | --- | --- |
| A | Deux délais dépassés (120 et 180 ms) puis réussite de la même opération dans le même échange. Le premier appel figure aussi dans OpenTelemetry. | Deux échecs, une réussite et deux motifs dans une seule session. |
| B | Délai dépassé (200 ms) dans un sous-agent. Le parent réussit un appel du même outil. | Un échec sur le fil enfant, sans réussite liée. |
| C | Appel réussi dont la sortie contient « timeout ». | Délai dépassé non observé. |
| D | Appel attesté, fin du journal manquante. | Résultat indéterminé. |

### Critères d’acceptation

- [ ] Les filtres combinés affichent une invocation sur trois sessions documentées et une session inconnue. La liste montre les trois sessions concernées.
- [ ] En supposant les deux chargements évitables, afficher au plus 600 tokens potentiels au total, avec le calcul. Aucune économie réalisée n’est annoncée.
- [ ] La ventilation distingue sessions et types d’extensions. Un outil rare n’est pas déclaré inutile.
- [ ] Les mesures absentes restent inconnues et les économies potentielles sont distinguées des mesures constatées.
- [ ] Chaque piste explique ses observations et permet de rejoindre les sessions associées au clavier et à la souris.
- [ ] L’ouverture d’un fichier choisi est manuelle et ne provoque aucune écriture ni requête réseau.

### Critères d’acceptation complémentaires

- [ ] Le motif « Délai dépassé » affiche **3 appels en échec, 2 sessions sur 3 évaluables, 1 indéterminée**. Le total tous motifs confondus reste de deux sessions touchées. Restreindre la période à A retire la mention « récurrent ». D seule ne produit aucun taux.
- [ ] A et B totalisent **500 ms cumulées** sur trois appels distincts, sans gain annoncé. Retirer la durée de B donne 300 ms mesurées pour 2 des 3 appels. La réussite en A reste visible et ne fait disparaître aucun échec.
- [ ] Un refus bloquant avant exécution donne un refus et zéro invocation pour cette action. Une permission demandée sans décision ne donne aucun refus attesté. Un échec sans code reste générique et son motif précis indéterminé.
- [ ] Au clavier et à la souris, ouvrir l’échec de B sur le fil enfant et revenir avec les mêmes filtres. Ne pas lier une réussite si l’échange ou la cible diffère, ou si l’identité est ambiguë.
- [ ] Hors ligne et sans hook, les constats restent accessibles sans ajouter de repère de correction. Une source exclue du périmètre d’import n’est jamais lue. Changer une source ou la version d’un détecteur invalide les constats concernés. À périmètre inchangé, aucun octet supplémentaire de journal n’est lu au démarrage à chaud ni au repos.
- [ ] Un secret fictif placé dans les arguments et le message d’erreur reste absent des regroupements, de l’index, des diagnostics, des préférences et de l’export. Un chemin ou une commande dans le journal ne déclenche ni ouverture, ni exécution, ni requête réseau.

## Hors périmètre

Score de productivité, classement des personnes, écriture de configuration et suppression d’extensions.

<details>
<summary>Choix de conception inspirés de NVIDIA AutoFA</summary>

- Le [préfiltrage](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/docs/cheating-check.md#what-gets-checked) repère des actions candidates avant examen. Retenir la navigation vers les faits. Une modification de test peut être légitime et ne justifie aucune accusation.
- La [découverte](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/docs/detectors.md#concepts) génère et évalue des détecteurs Python. La [classification](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/docs/taxonomy-classification.md) demande à un juge une cause principale pour une exécution évaluée en échec. Les sessions ordinaires d’AgentReplay n’ont pas de verdict de référence comparable. Écarter l’attribution de faute, les scores de précision ou de rappel et tout diagnostic d’intention.
- Reprendre les [critères versionnés](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/docs/modular-detectors.md), la séparation entre observation et résultat, la [preuve obligatoire](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/src/autofa/detectors/detector.py#L129-L153) et le [décompte sans doublons](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/src/autofa/metrics/library_coverage.py#L152-L164). Le seuil de deux sessions est une convention d’affichage proposée pour AgentReplay.
- Les [limites de sécurité d’AutoFA](https://github.com/NVIDIA/AutoFA/blob/70980d4e42882adb6a7b264117b4305f4369a1cc/SECURITY.md#autofa-security-boundaries) excluent ici la reprise de son moteur. Les fournisseurs de modèles peuvent recevoir des traces et les détecteurs Python s’exécutent dans le processus.

</details>

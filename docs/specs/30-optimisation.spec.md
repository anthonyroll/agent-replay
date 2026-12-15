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

## Stratégie de test

Utiliser quatre sessions fictives. Trois attestent le chargement du même outil, dont une son invocation. Deux chargements sans appel mesurent chacun 300 tokens de contexte. Le quatrième journal ne renseigne pas ce serveur. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), déplier le constat, ouvrir la session source, revenir puis changer la période.

### Critères d’acceptation

- [ ] Les filtres combinés affichent une invocation sur trois sessions documentées et une session inconnue. La liste montre les trois sessions concernées.
- [ ] En supposant les deux chargements évitables, afficher au plus 600 tokens potentiels au total, avec le calcul. Aucune économie réalisée n’est annoncée.
- [ ] La ventilation distingue sessions et types d’extensions. Un outil rare n’est pas déclaré inutile.
- [ ] Les mesures absentes restent inconnues et les économies potentielles sont distinguées des mesures constatées.
- [ ] Chaque piste explique ses observations et permet de rejoindre les sessions associées au clavier et à la souris.
- [ ] L’ouverture d’un fichier choisi est manuelle et ne provoque aucune écriture ni requête réseau.

## Hors périmètre

Score de productivité, classement des personnes, écriture de configuration et suppression d’extensions.

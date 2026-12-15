# 29. Examiner les consignes et les écarts observés

## Problème

Une édition ajoute une dépendance malgré une règle exigeant un accord préalable. Le journal ne montre aucune autorisation. La revue doit pouvoir signaler l’ajout sans conclure que l’accord n’a jamais été donné.

## Solution

Compléter la tâche 13 après les tâches 13.1 et [25](25-contexte.spec.md). Distinguer les états détectée, transmise, applicable, respectée, violation potentielle et indéterminée. Chaque état repose sur ses propres preuves.

## Décisions de mise en œuvre

| Question | Preuve attendue |
| --- | --- |
| Détectée localement ? | Fichier autorisé, chemin, portée, ligne et version si connue. Une version actuelle ne reconstitue pas le passé. |
| Transmise ? | Référence au contexte de l’appel lié à l’édition. Le chargement d’un fichier ou la présence d’un nom ne suffit pas. |
| Applicable ? | Critère explicite sur un fichier, une action ou une condition vérifiable. Une exception inconnue reste à examiner. |
| Respectée ? | Conserver l’annotation justifiée du diff et sa provenance. Un motif suspect est une violation potentielle à examiner. |
| Contrôlée ? | Résultat indépendant pour cette règle, ce fil et ce snapshot. Séparer échec, réussite, contrôle sauté, résultat absent et historique. |

Depuis la [timeline](24-timeline.spec.md), sélectionner la modification et revenir à la même période après la revue. Montrer les motifs au dépliage. Préserver les restrictions de lecture de la [revue locale](13-regles-et-controles.spec.md). Ne jamais exécuter une consigne ou suivre ses références.

### Examiner le jeu de règles

- Repérer les répétitions textuelles et les consignes explicitement opposées sur une même cible et une même portée. Citer les deux sources. Une différence de portée appelle une vérification.
- Indiquer la longueur observée, puis les récidives documentées par règle et projet. Une ancienne référence n’est présumée obsolète que sur indice vérifiable. Une période sans activité ne suffit pas.
- Si une même procédure revient dans plusieurs consignes, suggérer de l’examiner comme skill. Pour une vérification mécanique répétée au même événement, suggérer un hook. Aucune conversion automatique.
- Quand le critère n’est pas vérifiable, indiquer « À apprécier ». Respecter la séparation des preuves après un compactage ou un changement de règle.

## Stratégie de test

Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), comparer deux éditions fictives séparées par un compactage. Une consigne de dépendance a été transmise au premier appel seulement. Fournir un résultat réussi pour le premier snapshot et un ajout de dépendance au second.

### Critères d’acceptation

- [ ] La seconde édition signale l’ajout à vérifier. La transmission reste inconnue, la conformité non évaluée et l’accord non documenté. La réussite précédente reste dans l’historique.
- [ ] Deux règles identiques de portées différentes gardent leurs sources. Une contradiction vérifiable renvoie aux deux lignes. Une règle subjective reste à apprécier.
- [ ] Une preuve de transmission ne suffit pas à établir l’applicabilité ou le respect. Une annotation justifiée reste liée à son contexte.
- [ ] Chaque signalement expose son motif vérifiable et ses sources. Un cas ambigu reste indéterminé.
- [ ] Un résultat antérieur ne valide pas le snapshot courant. Les liens vers l’instant, le contrôle et le snapshot sont vérifiables.
- [ ] Le parcours au clavier et à la souris ne lance aucune commande ni requête réseau.

## Hors périmètre

Modification automatique des consignes, exécution des contrôles et interprétation des intentions de l’agent.

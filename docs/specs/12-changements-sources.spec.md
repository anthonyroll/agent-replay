# 12. Actualiser les sessions quand les sources changent

## Problème

Une conversation peut reprendre après le dernier import. Une rotation d’export peut aussi déplacer une partie des événements vers un autre fichier. Si l’index conserve les anciens rattachements, l’accueil affiche une session périmée ou compte deux fois la même activité.

## Solution

Au lancement et avec **Actualiser**, détecter les sources ajoutées, modifiées ou disparues. Mettre à jour leurs contributions et les fils qui en dépendent. L’utilisateur doit retrouver le résultat d’un import complet du même périmètre.

## Récits utilisateur

1. En tant que lecteur, je veux retrouver une conversation reprise en tête de liste pour ouvrir sa dernière édition.
2. En tant qu’utilisateur de Codex, je veux qu’un nouveau sous-agent rejoigne son parent sans mélanger leurs statistiques.
3. En tant qu’utilisateur de Copilot CLI, je veux qu’une trace répartie sur plusieurs exports reste rattachée à la bonne session après une rotation.
4. En tant que lecteur, je veux qu’un fichier remplacé sous le même nom cesse de contribuer aux anciens compteurs.
5. En tant que lecteur, je veux que les sessions supprimées disparaissent sans perdre celles qui restent attestées ailleurs.
6. En tant qu’utilisateur d’un import explicite, je veux que les sessions hors périmètre restent absentes après actualisation.
7. En tant que lecteur d’un diff, je veux retrouver la même édition si elle existe encore après un reclassement.
8. En tant qu’utilisateur d’une comparaison, je veux que les fils disparus quittent la sélection sans modifier les chiffres des fils conservés.

## Décisions de mise en œuvre

- Redécouvrir les sources dans le périmètre courant avant toute réutilisation. Distinguer une source absente, devenue illisible, tronquée, remplacée ou prolongée.
- Pour un ajout en fin de journal, ne reprendre au dernier événement complet que si la continuité est établie. Sinon, relire la source concernée. Ne jamais ignorer une ligne incomplète qui se termine à l’actualisation suivante.
- Retirer les contributions périmées avant de recalculer la fusion. Prendre en compte les copies d’une session, les relations parent et sous-agent et les opérations OpenTelemetry réparties sur plusieurs exports.
- Recalculer l’activité, les avertissements et les statistiques des fils affectés. Une trace ambiguë reste sans attribution. Conserver la sélection par identité et écarter les réponses tardives d’une version précédente.
- En cas d’incertitude, privilégier la reconstruction prévue à la tâche 11. La lecture des sources inchangées doit rester évitable lorsqu’elles sont indépendantes.

## Stratégie de test

Partir d’une copie temporaire des journaux fictifs. Après chaque mutation, comparer une actualisation avec cache à un import complet indépendant. Reprendre les essais de rotation OpenTelemetry, de doublons, de rattachement des sous-agents et de restauration de la sélection. Ouvrir les diffs pour vérifier le contenu réellement accessible.

### Critères d’acceptation

- [ ] Après création, ajout en fin de fichier, rotation, remplacement de même taille, troncature et suppression, l’ordre, les identités, les dates, les compteurs, les avertissements et les diffs correspondent à l’import complet.
- [ ] Une ligne coupée en deux écritures est comptée une seule fois après réception de sa fin. Deux actualisations sans modification conservent les mêmes résultats.
- [ ] L’ajout et le retrait d’un sous-agent actualisent la date du parent sans lui attribuer les éditions de l’enfant. Un orphelin suit les mêmes règles qu’en lecture directe.
- [ ] Un export tardif peut lever une ambiguïté. La suppression de cet export retire le rattachement devenu incertain. Aucun doublon ne survit à la rotation.
- [ ] Une source retirée du périmètre explicite ne réapparaît ni dans l’accueil ni dans la comparaison.
- [ ] La sélection suit l’édition conservée après réordonnancement. Si elle disparaît, aucun diff de l’ancien fil ne reste affiché.
- [ ] Une actualisation sans changement ne relit pas les journaux. Modifier une source indépendante n’entraîne pas la relecture des autres bibliothèques.

## Hors périmètre

Surveillance continue du disque, collecte active, réparation des journaux et obligation de traiter chaque modification sans relire la source concernée.

## Notes

La tâche 11 fournit la reconstruction de secours. Cette fiche termine le chantier ouvert par la tâche 10. Vérifier ensemble les trois fiches sur les mêmes données fictives.

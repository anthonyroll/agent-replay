# 14. Comparer trois exécutions d’une tâche à conditions identiques

## Problème

Comparer deux durées ou deux volumes de tokens ne permet pas de savoir si les agents avaient la même tâche, le même modèle et le même point de départ. Un résultat de test peut aussi concerner une version antérieure du travail.

## Solution

Depuis la comparaison de sessions, proposer sur demande un protocole à trois variantes. Présenter les conditions communes, la consommation de chaque exécution et les contrôles du snapshot retenu. Signaler les conditions manquantes avant d’interpréter les écarts.

| Variante | Consigne | Test fourni |
| --- | --- | --- |
| A | Consigne de référence | Aucun |
| B | Même consigne que A | Test de référence |
| C | Version courte de la consigne | Même test que B |

## Récits utilisateur

1. En tant que développeur, je veux sélectionner trois exécutions distinctes pour comparer les variantes A, B et C.
2. En tant que lecteur, je veux vérifier la tâche, le modèle et la révision initiale pour écarter une comparaison trompeuse.
3. En tant que lecteur, je veux savoir si A et B ont reçu la même consigne pour examiner l’effet observé de l’ajout du test.
4. En tant que lecteur, je veux savoir si B et C ont reçu le même test pour comparer les deux formulations de la consigne.
5. En tant que lecteur, je veux distinguer le test fourni du test effectivement exécuté pour savoir si un résultat existe.
6. En tant que lecteur, je veux voir les consommations et les erreurs avec leurs unités pour comparer l’effort observé.
7. En tant que lecteur, je veux consulter le snapshot associé à chaque résultat pour vérifier ce que le contrôle couvre.
8. En tant que lecteur, je veux connaître précisément les informations manquantes pour compléter la comparaison en local.
9. En tant que propriétaire des données, je veux identifier mes variantes sans recopier mes consignes ou mes historiques dans un service externe.
10. En tant qu’utilisateur du clavier, je veux parcourir les trois variantes et revenir à ma fiche pour poursuivre ma lecture.

## Décisions de mise en œuvre

- Conserver la fiche individuelle à l’ouverture et la comparaison libre existante. Le mode à trois variantes est une action explicite qui réutilise les mesures et la navigation existantes.
- Identifier séparément la tâche, le modèle, la révision initiale, la variante, la consigne, le test fourni et le snapshot examiné. Utiliser des références locales vérifiables ou des indications explicites fournies par l’utilisateur, en distinguant leurs origines.
- Permettre de compléter les données avec un rapport local volontaire. Ne déduire aucune identité du nom de la session, de son horaire ou de la similarité de deux diffs. Ne conserver ni texte de consigne, ni corps du test, ni historique personnel dans le cache.
- Distinguer une condition identique, incompatible ou inconnue. Une variante déclarée « sans test » diffère d’une variante sans information sur le test. Une exécution à plusieurs modèles exige une attribution vérifiable au périmètre comparé.
- Afficher les valeurs disponibles même si le protocole est incomplet. Réserver les écarts du protocole aux triplets admissibles et aux mesures de même définition et de même périmètre. Calculer B moins A puis C moins B, avec une base explicitement nommée.
- Présenter pour chaque variante les résultats du snapshot choisi selon la tâche 13. Un test simplement fourni ne vaut ni exécution ni succès. Ne pas attribuer une différence observée à une cause certaine.

## Stratégie de test

Partir du parcours de comparaison existant et utiliser un triplet entièrement fictif. Faire varier un seul paramètre à la fois. Comparer les chiffres affichés à ceux des fiches individuelles et les contrôles à la revue du snapshot sélectionné. Réutiliser les cas de dénominateur nul, de métrique partielle et de sélection après actualisation.

### Critères d’acceptation

- [ ] Le triplet valide affiche A, B et C dans le bon ordre, indépendamment de l’ordre des clics. Une même exécution ne peut pas occuper deux rôles.
- [ ] Avec des durées fictives de 30, 36 et 27 secondes, les écarts indiquent +6 secondes par rapport à A et −9 secondes par rapport à B.
- [ ] Changer la tâche, le modèle, la révision initiale, la consigne de B ou le test de C signale précisément la divergence et suspend les écarts du protocole.
- [ ] Une condition inconnue est signalée comme telle. Une valeur partielle, un tour de définition différente ou un fil de périmètre différent ne produit pas d’écart trompeur. Une base nulle ne produit pas de pourcentage.
- [ ] Un ancien succès reste historique. Une variante avec test fourni mais sans résultat courant ne reçoit aucun succès implicite.
- [ ] À 820 × 480, les trois variantes sont accessibles au clavier, la référence de chaque écart reste visible et quitter ramène à la fiche de départ.
- [ ] Retirer une session lors d’une actualisation invalide la comparaison concernée. Aucun rapport ou historique ne quitte la machine.

## Hors périmètre

Lancement des agents, génération des trois consignes, récupération de révisions distantes, exécution des tests, publication des historiques et classement automatique des modèles.

## Notes

La tâche 13 fournit les résultats par règle et snapshot. Le cache local et les animations peuvent évoluer indépendamment de ce protocole.

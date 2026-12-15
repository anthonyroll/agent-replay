# 26. Suivre les sous-agents en parallèle

## Problème

Des fils simultanés peuvent sembler séquentiels ou être confondus avec le travail du parent.

## Solution

Présenter d’abord l’arbre des relations et les pistes synchronisées, puis les mesures individuelles et cumulées disponibles.

## Récits utilisateur

1. Je veux repérer les sous-agents et leurs chevauchements dans une session.
2. Je veux distinguer leurs compteurs de ceux du parent et comprendre le périmètre du cumul.
3. Je veux retrouver les fils dont le parent est absent sans inventer de rattachement.

## Décisions de mise en œuvre

- Afficher les relations attestées sous forme d’arbre et aligner les pistes sur la timeline de la tâche 24. Chaque piste ouvre le détail du fil correspondant.
- Montrer le nom disponible, l’intervalle et les enfants de chaque agent avant ses chiffres. La sélection synchronise la piste et le nœud de l’arbre. Accéder à ses outils, erreurs, changements et relevés de contexte sans sortir de la session.
- Afficher par défaut les compteurs du fil. Dans le cumul, préciser les descendants inclus et dédupliquer les appels rapprochés. Ne pas additionner un total parent déjà inclusif à celui d’un enfant. Si le périmètre est ambigu, signaler un cumul indéterminé.
- Montrer les orphelins et leur périmètre sans les rattacher arbitrairement à un parent. Respecter le périmètre d’import et la séparation des fils du [glossaire](../../GLOSSARY.md).
- Calculer la durée globale par union des intervalles attestés et conserver les durées propres aux fils. Ne pas confondre temps cumulé des fils et temps écoulé.
- Respecter le budget et la confidentialité du [produit](../../PRODUCT.md). Les journaux restent locaux, non fiables et en lecture seule.

## Stratégie de test

Utiliser des traces fictives hors ligne avec trois sous-agents simultanés pendant dix minutes, un orphelin et des compteurs partiels. Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), déplier l’arbre, sélectionner un enfant sur sa piste, basculer le cumul, ouvrir une édition puis revenir au parent.

### Critères d’acceptation

- [ ] L’arbre montre les relations attestées et les pistes alignées révèlent les trois sous-agents simultanés pendant dix minutes.
- [ ] Les trois durées individuelles de dix minutes donnent trente minutes cumulées et dix minutes par union. Les deux mesures sont identifiées.
- [ ] Ouvrir une piste affiche le bon fil. Les compteurs du parent et des enfants restent individuels et le cumul indique les fils inclus.
- [ ] Pour un parent à 100 tokens propres et deux enfants à 20 et 30, afficher 100 pour le parent et 150 au total. Un doublon du premier enfant ne change rien. Un compteur manquant rend le cumul partiel.
- [ ] Un orphelin reste visible sans parent inventé. Une source hors périmètre ne contribue ni à l’arbre ni aux mesures.
- [ ] Le clavier et la souris permettent de sélectionner chaque fil et de consulter les mêmes mesures.

## Hors périmètre

Création de sous-agents, collecte active et réparation des relations absentes.

## Notes

Prérequis 24. Les liens et les mesures dépendent des traces disponibles.

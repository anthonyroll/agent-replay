# 31. Comparer les sessions avant et après un changement

## Problème

Après avoir raccourci des instructions, un développeur observe moins de compactages. Le modèle a aussi changé sur certaines sessions. Il doit pouvoir les isoler avant d’interpréter l’écart.

## Solution

Après les tâches [14](14-trois-executions.spec.md) et [30](30-optimisation.spec.md), réunir comparaison libre et comparaison avant/après dans une interface commune. Conserver en détail le protocole A/B/C déjà livré, ses conditions et ses résultats.

Maintenir un historique manuel des changements annotés. À l’ouverture ou à l’actualisation, détecter localement les changements des configurations autorisées et conserver hors cache leur empreinte et leurs métadonnées, sans contenu. La date de détection ne vaut pas date de changement. Une annotation peut préciser le changement et sa date connue.

## Décisions de mise en œuvre

- L’utilisateur désigne les configurations à suivre. Ne pas élargir la détection des consignes au démarrage. Aucun contenu, secret, diff ou historique de session dans les empreintes ou l’export portable. Si deux relevés bornent un changement non daté, isoler les sessions de l’intervalle incertain.
- Choisir une modification, le périmètre et les périodes dans **Comparer**. Séparer par projet, harness, modèle et type de fil. Montrer les autres changements connus. Une session à cheval sur le repère reste à part. Montrer effectifs inclus, exclus et inconnus.
- Comparer les médianes par session du contexte initial, des compactages, des répétitions d’outils et, avec les [hooks](32-hooks.spec.md) activés des deux côtés, des corrections documentées. Indiquer les unités et effectifs par mesure. Afficher les valeurs individuelles sur demande.
- Calculer les écarts sur valeurs complètes de sens identique. Un dénominateur nul interdit le pourcentage. Une couverture incompatible suspend l’écart. Une variation ne démontre pas à elle seule l’effet d’un réglage.
- Offrir **Libre** et **Avant/après** en mode simple. Le mode détaillé donne aussi accès à **A/B/C** avec ses rapports existants. Aucun rapport A/B/C n’est requis pour les deux autres parcours.

## Stratégie de test

Dans les [E2E GPUI](../../src/ui/sessions/interaction.rs), comparer trois sessions fictives avant le repère (8, 10 et 12 milliers de tokens au démarrage) et trois après (5, 6 et 7). Ajouter une session d’un autre modèle, une session à cheval sur le changement et une sans relevé initial. Changer de protocole et revenir au même repère.

### Critères d’acceptation

- [ ] Une annotation manuelle définit un repère avant/après et reste modifiable.
- [ ] Une configuration autorisée modifiée est détectée à l’ouverture ou à l’actualisation. La date de détection reste distincte de la date de changement inconnue.
- [ ] L’historique conserve empreinte et métadonnées hors cache sans contenu de configuration.
- [ ] Les médianes du contexte initial sont 10 000 puis 6 000 tokens, soit −4 000 et −40 %. Les trois exclusions sont justifiées pour cette mesure.
- [ ] Un groupe vide, une mesure absente ou une collecte activée seulement après le changement ne produit aucun écart trompeur.
- [ ] La comparaison présente les limites sans conclure à une causalité ni produire de score de productivité.
- [ ] Les deux modes sont accessibles au clavier et à la souris. Le protocole A/B/C conserve ses conditions et résultats détaillés.
- [ ] Changer de protocole ne modifie aucun fichier du projet et ne déclenche aucun appel réseau.

## Hors périmètre

Aucune modification automatique des configurations ou comportements. Voir [PRODUCT.md](../../PRODUCT.md).

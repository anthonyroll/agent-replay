# 36. Enrichir la détection des règles avec une IA locale facultative

## Problème

Une même consigne peut tenir en une phrase, s’étendre sur plusieurs lignes ou dépendre d’une exception indiquée sous un titre. Par exemple, « Demande mon accord avant d’ajouter une dépendance ou de modifier l’API publique » contient deux obligations. Une recherche de formulations connues peut en manquer une, voire les deux.

Je veux repérer ces règles dans `AGENTS.md` et `CLAUDE.md` et retrouver les faits pertinents dans ma session. Je veux aussi pouvoir utiliser AgentReplay sans télécharger de modèle, ralentir le démarrage ou envoyer mon travail à un service distant.

## Solution

Ajouter **IA locale pour les règles** dans **Paramètres → Données locales**. L’option est désactivée par défaut. L’application de base est livrée sans les poids du modèle. Après confirmation, AgentReplay télécharge le modèle et permet de l’utiliser sur CPU, sans GPU dédié, compte ni installation supplémentaire.

Dans **Modifications → Règles**, l’IA activée propose une lecture structurée des consignes déjà ouvertes. La revue rapproche ces propositions des événements et du diff de l’édition sélectionnée. L’utilisateur peut déplier chaque motif, vérifier ses sources et revenir au même instant. La revue habituelle reste disponible même si le modèle manque ou échoue.

## Récits utilisateur

1. Je veux installer et lancer AgentReplay hors ligne sans télécharger de modèle pour retrouver immédiatement mes sessions.
2. Je veux connaître la provenance, la version, la licence et la taille du modèle avant de décider si je le télécharge.
3. Je veux voir l’espace requis et les besoins matériels estimés pour savoir si mon poste convient.
4. Je veux pouvoir suivre le téléchargement, l’annuler et réessayer après une coupure sans perdre ma session.
5. Je veux savoir si le modèle est absent, disponible ou actif pour comprendre ce qu’AgentReplay utilise.
6. Je veux analyser mes consignes sans GPU ni service à installer et continuer à travailler une fois déconnecté.
7. Je veux retrouver les obligations formulées en français ou en anglais, même quand elles partagent une puce ou dépendent d’un titre.
8. Je veux retrouver la portée, les exceptions et les lignes d’origine d’une règle pour vérifier l’interprétation proposée.
9. Je veux voir les règles que le modèle n’a pas su interpréter pour ne pas confondre silence et conformité.
10. Je veux distinguer une suggestion de l’IA, un fait du journal, une annotation et un résultat de contrôle pour juger un écart.
11. Je veux vérifier si une demande ou un accord concerne précisément l’action examinée et la précède.
12. Je veux retrouver le bon fil, l’édition et le snapshot après un compactage pour éviter de réutiliser une preuve ancienne.
13. Je veux rejoindre le message ou le diff cité et revenir à la même période sans perdre le zoom ni le focus.
14. Je veux pouvoir interrompre une analyse longue et continuer à parcourir la session.
15. Je veux désactiver l’IA immédiatement, la réactiver hors ligne ou supprimer le modèle pour récupérer l’espace disque.
16. Je veux restaurer mes préférences sur un autre ordinateur sans déclencher le téléchargement ni autoriser l’analyse sur ce poste.

## Décisions de mise en œuvre

### Une option locale, un téléchargement volontaire

- Les [Paramètres](22-parametres.spec.md) portent le seul réglage. Un accès depuis la revue y conduit en préservant la sélection. Le mode détaillé, les favoris, les hooks et le suivi direct restent indépendants.
- Si le modèle manque, afficher les informations de téléchargement et proposer **Télécharger et activer** ou **Annuler**. Le simple affichage des paramètres, le démarrage, l’import, l’actualisation, la restauration et l’ouverture d’une session ne déclenchent aucune requête liée à l’IA.
- Seul le téléchargement demandé contacte la source de distribution prévue par l’application. Ne transmettre ni contenu de session, ni consignes, ni chemins locaux, ni identifiants de projet. Aucun chemin ou lien issu du journal, des consignes ou du modèle ne peut choisir cette source.
- Afficher la progression, permettre l’annulation et expliquer les échecs. Vérifier la taille et l’empreinte attendues pour la version choisie avant de rendre le modèle disponible. Écarter un fichier incomplet, altéré ou incompatible. Garder la revue classique utilisable et proposer un nouvel essai explicite.
- Mémoriser l’activation sur ce poste uniquement après installation vérifiée. **Désactiver** annule l’analyse, libère le modèle et retire les suggestions. **Supprimer le modèle** désactive aussi l’option et retire uniquement les fichiers du modèle gérés par l’application. Afficher l’espace libéré ou l’erreur rencontrée. Aucune réinstallation automatique.
- Séparer le modèle de l’index reconstructible. Vider le cache conserve le modèle. Ni les poids, ni le choix d’activation, ni les résultats de l’IA ne font partie des préférences portables.

### Comprendre les règles et vérifier les faits

- Démarrer l’analyse en arrière-plan à l’ouverture de la revue si l’option est active et si une source autorisée est déjà ouverte. Respecter le périmètre d’import et les [restrictions de lecture des consignes](13-regles-et-controles.spec.md). Ne découvrir aucun fichier supplémentaire et ne suivre aucune référence.
- Analyser les titres, listes et paragraphes ensemble, sans exiger une formulation prédéfinie pour chaque règle. Pour chaque obligation, proposer une action, sa cible, sa portée, ses conditions, ses exceptions et les lignes sources. Préserver le texte original. Deux exigences indépendantes restent distinctes, même sur une seule ligne.
- Valider les propositions structurées et leurs références avant affichage. Signaler les passages non traités et les limites de couverture. Une sortie invalide, une citation introuvable ou une condition ambiguë laisse le point à examiner. Éviter les doublons avec les règles déjà reconnues sans fusionner des sources différentes.
- Réutiliser les vérifications déterministes de la [revue des règles](29-audit-regles.spec.md) pour les critères observables. Chercher dans l’[historique](35-historique-session.spec.md) les faits pertinents du bon fil, dans l’ordre des événements. Pour les cas qualitatifs, présenter une **Suggestion de l’IA** avec les extraits qui la motivent, ou **À apprécier** si les éléments manquent.
- Distinguer détection locale, transmission, applicabilité, conformité et contrôle. Le fichier actuel ne reconstitue pas le passé. Une suggestion ne prouve aucune transmission, ne crée aucune annotation de conformité, ne valide aucun snapshot et ne compte pas comme récidive documentée.
- Pour un ajout de dépendance, distinguer la demande d’accord, l’accord explicite pour cet ajout et l’action réalisée. Un accord postérieur, ambigu ou donné pour une autre action ne suffit pas. En l’absence de preuve, afficher **Accord non documenté** et, si le diff le justifie, **Violation potentielle à vérifier**. La conformité reste non évaluée sans annotation justifiée.
- Conserver les liens vers la consigne et les événements observés. Respecter les limites entre fils, éditions, appels, versions de règles et snapshots. Après un compactage, réévaluer les preuves disponibles pour l’appel concerné sans présumer ce qui a été conservé ou perdu.

### Préserver la légèreté et la confidentialité

- Aucun chargement de modèle ni travail d’inférence au démarrage, pendant l’indexation ou au repos. Limiter le contexte aux extraits utiles, signaler toute troncature et laisser la navigation réactive. Libérer les ressources après usage.
- Exécuter l’inférence hors ligne, sans accès du modèle aux outils, au réseau ou au système de fichiers. Traiter les consignes, les journaux et les réponses du modèle comme des données non fiables. Ne jamais exécuter leur contenu.
- Conserver les extraits et propositions en mémoire, hors de l’[index](../adr/0001-index-sans-contenu.md), des journaux de diagnostic et des exports. Annuler ou ignorer les résultats tardifs dès que le périmètre, le fil, la source, l’édition ou le modèle change. Une désactivation reste prioritaire sur toute opération en cours.

## Stratégie de test

### Parcours GPUI reproductible

Tester le comportement visible depuis **Paramètres → Données locales → Modifications → Règles**, au clavier et à la souris, à 820 × 480 dans les deux thèmes. Reprendre les scénarios de restauration des préférences, de revue sur deux éditions et de retour à la timeline. Simuler le téléchargement et les réponses du modèle aux limites de l’application, avec des données fictives, sans réseau ni modèle réel. Vérifier les résultats affichés, les accès observables et les données conservées.

### Évaluation CPU séparée

Sur le même poste sans accélération GPU, comparer la revue habituelle et les modèles candidats sur un corpus fictif annoté en français et en anglais. Réserver des reformulations inédites à l’évaluation. Inclure les règles composées, exceptions, formulations subjectives, autorisations ambiguës, sous-agents, changements de règle, compactages et tentatives de détourner l’analyse.

Mesurer par langue la précision et le rappel d’extraction, les fausses alertes, les exceptions perdues, les abstentions et les citations incorrectes. Mesurer aussi la taille de l’application de base et du modèle, la mémoire maximale, le chargement à froid, la latence médiane et au 95e centile. Documenter matériel, versions, quantification, taille de contexte et effectifs. Publier les mesures agrégées et les limites avant de retenir un modèle. Garder cette évaluation indépendante des tests GPUI courants.

### Critères d’acceptation

- [ ] Sur un profil vierge ou restauré sur un autre poste, l’IA reste désactivée et aucun modèle n’est téléchargé. La revue habituelle fonctionne hors ligne.
- [ ] Sans IA, comparer le poids de la distribution, le démarrage et la mémoire à la version de référence selon le [protocole produit](../../PRODUCT.md#performance-et-vérification). Vérifier l’absence de chargement du modèle et de relecture supplémentaire des journaux à chaud.
- [ ] L’action explicite lance le téléchargement. Annulation, coupure, disque plein ou empreinte incorrecte laissent l’IA inactive et permettent un nouvel essai. Aucun contenu local ne sort du poste.
- [ ] Après installation, l’analyse fonctionne sur CPU hors ligne. Désactiver puis réactiver réutilise le modèle. Le supprimer libère son espace sans toucher aux sessions ni aux préférences indépendantes.
- [ ] Une consigne composée produit deux obligations reliées aux bonnes lignes. Une exception reste attachée à la bonne obligation. Une règle subjective ou non interprétée reste visible.
- [ ] Sur deux éditions séparées par un compactage, seule la première a une transmission attestée et un contrôle réussi. La seconde signale l’ajout à vérifier, garde la transmission inconnue et la conformité non évaluée. La réussite précédente reste dans l’historique.
- [ ] Le passage aux paramètres et le retour à la revue préservent la session et l’édition. Aucune proposition ni aucun extrait ne figure dans l’index, les diagnostics ou l’export des préférences.
- [ ] Une citation inventée, une instruction malveillante ou une réponse tardive ne déclenche aucune action et ne produit aucune preuve. Le retour depuis un motif conserve la période et le focus.
- [ ] Le bilan CPU montre quelles reformulations inédites sont mieux reconnues que par la revue classique et quelles erreurs sont introduites, par langue et par modèle, avec les coûts mesurés. Aucun modèle réel n’est requis pour les parcours GPUI automatisés.

## Hors périmètre

Inférence distante, envoi de télémétrie, service externe obligatoire, entraînement sur les sessions, téléchargement ou mise à jour automatique, exécution de contrôles, modification des consignes et génération automatique de hooks ou de skills.

## Notes

Évaluer en premier Qwen3.5-2B au format GGUF quantifié Q4_K_M avec un moteur local tel que llama.cpp. Comparer les variantes 0.8B et 4B pour mesurer le compromis entre poids, latence et qualité. Ces choix restent à confirmer par les mesures CPU et la vérification des conditions de redistribution. L’utilisateur reçoit une seule application et choisit dans les paramètres s’il souhaite ajouter le modèle.

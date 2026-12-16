# AgentReplay

AgentReplay permet de relire le travail d’un agent à partir de traces locales. Ce vocabulaire distingue ce que les traces montrent de ce que l’on peut en conclure.

## Sessions et activité

**Session**

Conversation ouverte dans Codex, Copilot CLI, Claude Code ou Antigravity. Elle réunit un **fil principal** et, le cas échéant, les **fils** de ses **sous-agents**.

**Fil**

Suite des événements attribués à un même agent dans une **session**. Le **fil principal** est celui de l’agent auquel la tâche a été confiée.

**Sous-agent**

Agent chargé d’une partie de la tâche par un autre agent. Son activité contribue à la date de la **session** parente, tandis que ses **éditions** et ses compteurs restent propres à son **fil**.

**Dernière activité**

Date du dernier événement connu du **fil** ou de ses **sous-agents**. Elle détermine l’ordre des **sessions** à l’accueil.
_À éviter_ — Date de début, date de modification du journal.

**Périmètre d’import**

Ensemble des sources autorisées pour une lecture. Dès qu’une source est indiquée explicitement, seules les sources indiquées comptent, pour les quatre bibliothèques.

**Import complet**

Lecture de toutes les sources du **périmètre d’import** sans réutiliser les données d’une lecture précédente. C’est la référence pour comparer deux résultats d’import.

## Modifications et preuves

**Édition**

Modification d’un ou plusieurs fichiers attestée dans un **fil**. Une **édition** peut être connue alors que son **diff** manque.
_À éviter_ — Appel d’outil, proposition de changement.

**Diff**

Ensemble des différences disponibles pour une **édition**. Il peut être partiel.

**Snapshot**

État précis du travail auquel s’applique un résultat de **contrôle**. Deux états successifs d’une même tâche constituent deux snapshots distincts.
_À éviter_ — Diff, session, capture d’écran.

**Règle**

Exigence du projet dont on veut vérifier le respect pour une modification donnée.

**Transmission**

Présence attestée d’une **règle** dans le contexte qui a produit une **édition**. Sans preuve pour ce contexte, la transmission reste inconnue.

**Conformité**

Appréciation justifiée du respect d’une **règle** par un **diff**. Une **transmission** attestée ne suffit pas à l’établir.

**Contrôle**

Vérification d’une **règle** sur un **snapshot** précis. Un contrôle peut réussir, échouer ou être sauté.
_À éviter_ — Succès d’un outil, conformité du diff.

**Résultat courant**

Résultat de **contrôle** correspondant à la **règle** et au **snapshot** examinés. Les résultats des snapshots précédents appartiennent à l’historique.

**Exécution**

Tentative de réaliser une tâche donnée avec un modèle, une révision initiale et une variante de consigne identifiés. Une **session** seule ne suffit pas toujours à établir ces informations.

**Révision initiale**

État du projet au départ d’une **exécution**, avant la première modification.
_À éviter_ — Snapshot final, révision du dernier contrôle.

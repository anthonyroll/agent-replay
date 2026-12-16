---
name: AgentReplay
description: "Charte de l’interface native de lecture et d’analyse des sessions."
colors:
  bg-dark: "#191a1d"
  bg-light: "#ffffff"
  panel-dark: "#151619"
  panel-light: "#f7f8fa"
  text-dark: "#f2f2f3"
  text-light: "#191b21"
  muted-dark: "#b1b3bb"
  muted-light: "#555c69"
  line-dark: "#383a40"
  line-light: "#dcdfe5"
  hover-dark: "#24262b"
  hover-light: "#f1f3f6"
  selected-dark: "#303238"
  selected-light: "#e6e9ef"
  focus-dark: "#c3ceeb"
  focus-light: "#33476f"
  blue-dark: "#93c5fd"
  blue-light: "#184f9d"
  purple-dark: "#d8b4fe"
  purple-light: "#6b21a8"
  green-dark: "#86efac"
  green-light: "#16603b"
  orange-dark: "#fdba74"
  orange-light: "#94380e"
  red-dark: "#ffc4c6"
  red-light: "#87232e"
typography:
  heading:
    fontFamily: "Inter"
    fontSize: "0.9375rem"
    fontWeight: 600
  note:
    fontFamily: "Inter"
    fontSize: "0.8125rem"
    lineHeight: "1.25rem"
  track:
    fontFamily: "Inter"
    fontSize: "0.75rem"
  event:
    fontFamily: "Inter"
    fontSize: "0.8125rem"
    lineHeight: "1.625rem"
  code:
    fontFamily: "JetBrains Mono"
    fontSize: "0.875rem"
components:
  track-label:
    typography: "{typography.track}"
    width: "5rem"
  event-dark:
    backgroundColor: "{colors.bg-dark}"
    textColor: "{colors.text-dark}"
    typography: "{typography.event}"
  event-light:
    backgroundColor: "{colors.bg-light}"
    textColor: "{colors.text-light}"
    typography: "{typography.event}"
  event-selected-dark:
    backgroundColor: "{colors.selected-dark}"
    textColor: "{colors.text-dark}"
  event-selected-light:
    backgroundColor: "{colors.selected-light}"
    textColor: "{colors.text-light}"
---

# Design System: AgentReplay

## Overview

**Le fil d’exécution** relie ce que l’utilisateur a demandé, ce que l’agent a fait et le résultat qu’on peut vérifier. La timeline horizontale répond à « quand ? », l’historique vertical à « que s’est-il passé ? ». Un même repère permet de passer de l’une à l’autre.

Le lecteur doit pouvoir retrouver un compactage dans une longue session en moins de trente secondes. La demande et le résultat structurent la lecture. Les outils, les mesures et les preuves apparaissent progressivement, au même endroit dans les deux modes.

- Une seule chronologie, des branches pour les sous-agents.
- Des mots et des formes compréhensibles sans couleur.
- Un retour au même événement après chaque consultation.

Cette charte guide d’abord la [timeline et l’historique](docs/specs/35-historique-session.spec.md). L’adopter ensuite lors des évolutions de la synthèse, de l’accueil et de la navigation, des statistiques et de l’optimisation, puis des paramètres. Respecter les [contraintes produit](PRODUCT.md#ce-qui-reste-visible).

## Colors

Le [thème GPUI](src/ui/theme.rs) fournit les couleurs à l’exécution. Les valeurs de référence figurent en tête de ce fichier. Choisir la variante du thème de l’interface, indépendamment du thème du code.

| Rôle | Sombre | Clair | Emploi |
| --- | --- | --- | --- |
| Fond et panneau | `#191a1d` / `#151619` | `#ffffff` / `#f7f8fa` | Lecture et navigation latérale |
| Texte et texte secondaire | `#f2f2f3` / `#b1b3bb` | `#191b21` / `#555c69` | Action, puis heure et provenance |
| Filet | `#383a40` | `#dcdfe5` | Séparation discrète, jamais seul indice d’état |
| Survol et sélection | `#24262b` / `#303238` | `#f1f3f6` / `#e6e9ef` | Fond temporaire et position persistante |
| Focus | `#c3ceeb` | `#33476f` | Contour intérieur visible même sur la sélection |

### Repères de la timeline et de l’historique

| Accent | Sombre | Clair | Quand l’utiliser |
| --- | --- | --- | --- |
| Bleu | `#93c5fd` | `#184f9d` | Curseur et repère de l’action sélectionnée |
| Violet | `#d8b4fe` | `#6b21a8` | Losange d’un compactage ou étape importante du contexte |
| Vert | `#86efac` | `#16603b` | Coche d’une réussite significative ou d’une résolution attestée |
| Orange | `#fdba74` | `#94380e` | Avertissement qui réclame une attention |
| Rouge | `#ffc4c6` | `#87232e` | Croix d’une erreur ou d’un blocage |

La couleur porte sur le repère. Le texte garde son contraste. Une erreur sélectionnée conserve sa croix rouge sur le fond de sélection, avec le curseur bleu à côté. Une lecture ordinaire reste neutre. Les indicateurs de synthèse conservent leurs couleurs personnalisées ou leur état neutre.

Les quatre premières teintes reprennent `Tint`. Le rouge proposé pour l’interface reprend les valeurs de suppression des palettes de code sombre et claire. Sa variante doit suivre l’interface, même quand le diff utilise Minuit. Les signes + et − du diff gardent leur sens propre.

## Typography

[Inter](src/ui/mod.rs) pour l’interface et la conversation. JetBrains Mono pour le [code](src/ui/diff.rs), les commandes et les extraits techniques.

| Niveau | Référence GPUI | Usage |
| --- | --- | --- |
| Titre | Inter demi-gras, 0,9375 rem | Nom de section ou intervenant |
| Ligne d’activité | Inter, 0,8125 rem sur 1,625 rem | Action et résultat court |
| Note | Inter, 0,8125 rem sur 1,25 rem | Heure, durée, source, information partielle |
| Piste | Inter, 0,75 rem | Libellé court du graphique |
| Code | JetBrains Mono, 0,875 rem | Contenu technique à examiner |

Commencer par le verbe ou le résultat. Préférer « 3 fichiers modifiés » à trois occurrences de « Événement ». Laisser le texte long se déplier sur place. Réserver la hauteur d’une ligne aux actions courtes pour que la conversation reste lisible lorsque la largeur diminue.

## Layout

La [timeline](src/ui/sessions/timeline/plot.rs) réserve 5 rem aux libellés de piste. Aligner les heures du fil sur cette colonne et le début du texte sur la zone tracée. Conserver les marges `px_3` de la [vue](src/ui/sessions/timeline/view.rs), `gap_1` entre éléments liés et `gap_2` entre groupes de commandes.

À 820 × 480, garder le curseur, la demande et les actions accessibles. Laisser les messages revenir à la ligne, reporter les métadonnées secondaires dans le détail et limiter le retrait des branches profondes. Indiquer le parent par son nom si le retrait ne suffit plus. Le mode détaillé déplie les pistes et enrichit le même fil.

## Elevation & Depth

Le fond distingue la lecture du panneau latéral. Un filet relie les événements. L’espace entre deux demandes marque le changement d’échange. Éviter les cartes imbriquées et les ombres sur chaque action. Réserver les surfaces superposées aux menus et aux aides temporaires, sans couvrir le repère actif.

## Shapes

Un point ouvre une prise de parole. Le trait vertical relie les étapes, une bifurcation identifie le travail parallèle et un chevron indique un contenu dépliable. Conserver les mêmes symboles sur les pistes et dans le fil. Accompagner chaque symbole d’un nom accessible. Garder les formes et rayons natifs des commandes GPUI Kit.

## Components

- **Navigation et onglets.** Garder la barre compacte. Distinguer sélection persistante, survol et focus clavier. Contrôler le fond effectivement peint par le segment actif dans chaque thème.
- **Boutons.** Reprendre les boutons compacts à contour de la timeline. Donner un libellé aux actions principales. Une icône seule a un nom accessible et une aide au survol et au focus. Une commande indisponible ne réagit pas au survol comme une commande active.
- **Échange.** Afficher « Vous » avec une icône, le harness avec son logo et son nom. Distinguer les rôles par leur emplacement et leur libellé. Laisser les messages respirer sur le fond commun.
- **Groupe et branche.** Le chevron déplie les éléments. Sélectionner une action rejoint sa preuve. Un sous-agent replié conserve son identifiant lisible et son nombre d’erreurs. Annoncer au clavier l’état ouvert ou fermé.
- **Curseur et détails.** Mettre en évidence au survol ou au focus. Déplacer le curseur sur sélection explicite. Synchroniser les deux vues par une transition courte et interruptible. En [mouvement réduit](docs/specs/15-reduction-animations.spec.md), appliquer l’état final immédiatement.
- **Données manquantes.** Dire « Historique partiel » si la lacune change l’interprétation. Garder les faits vérifiables et donner accès à leur source.

## Do's and Don'ts

### Do

- Rendre chaque signal compréhensible en monochrome et accessible au clavier.
- Vérifier un contraste de texte d’au moins 4,5 pour 1 sur les fonds réellement peints des deux thèmes.
- Préserver le curseur, le focus et le zoom lorsque le lecteur revient d’un détail.

### Don't

- Éviter d’attribuer une couleur à chaque outil ou une coche à chaque action réussie.
- Éviter les lignes techniques répétitives et les dates complètes devant chaque action.
- Ne jamais transformer une information manquante en résultat, durée ou résolution supposés.

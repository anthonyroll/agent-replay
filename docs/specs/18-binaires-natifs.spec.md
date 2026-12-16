# 18. Lancer AgentReplay sans compiler sous Windows et Linux

## Problème

Je veux ouvrir AgentReplay directement depuis Windows ou Linux, sans cloner le dépôt, installer Rust ou passer par Cargo pour lancer l’application.

## Solution

Fournir deux exécutables précompilés pour une même version, `agent-replay.exe` sous Windows et `agent-replay` sous Linux. Indiquer pour chacun les systèmes et architectures pris en charge, les éventuelles bibliothèques nécessaires et la procédure de lancement.

## Récits utilisateur

1. Sous Windows, je veux ouvrir l’application par double-clic sans installer WSL.
2. Sous Linux, je veux lancer le binaire depuis le répertoire de mon choix et pouvoir le relancer sans compilation.
3. Sur les deux systèmes, je veux retrouver mes sessions et consulter les diffs avec les mêmes options d’import.

## Décisions de mise en œuvre

- Distinguer dans le README le lancement d’une version précompilée de la compilation depuis les sources.
- Vérifier la configuration graphique de chaque cible et préserver le fonctionnement sous Linux avec Wayland et sous WSLg.
- Adapter les chemins des journaux, les préférences et le cache à chaque système. Préserver la lecture seule des sources et la [confidentialité de l’index](../adr/0001-index-sans-contenu.md).

## Stratégie de test

Sur chaque système, copier la version à tester et les [journaux fictifs](../../tests/fixtures) hors du dépôt dans un environnement sans Rust ni Cargo. Ouvrir l’application, la fermer puis la relancer avec un import explicite.

Dans les [parcours E2E GPUI](../../src/ui/sessions/interaction.rs), rejouer sur les données fictives le parcours accueil, synthèse, compactage, diff puis retour. Vérifier sur chaque cible les mêmes parcours et les [mesures de démarrage](../../PRODUCT.md#performance-et-vérification) en distinguant le binaire testé et le contexte matériel.

### Critères d’acceptation

- [ ] Le passage entre les vues reste utilisable au clavier et à la souris. La navigation sans réseau et les réglages locaux restent disponibles après relance.

- [ ] Sous Windows, un double-clic sur `agent-replay.exe` ouvre la fenêtre sans WSL.
- [ ] Sous Linux, `./agent-replay` ouvre la fenêtre dans l’environnement graphique documenté.
- [ ] Sur chaque système, les deux lancements réussissent sans compilation ni accès aux sources du projet.
- [ ] Les options `--codex`, `--copilot`, `--otel`, `--claude` et `--antigravity` respectent le périmètre explicite. Pour chaque bibliothèque, retrouver la session fictive et ouvrir un diff depuis le journal d’origine si le format le permet.
- [ ] Le README indique comment choisir et lancer chaque exécutable et précise les prérequis système.

## Hors périmètre

Installateur graphique, mise à jour automatique et automatisation de la publication.

## Notes

La [procédure WSL actuelle](../../README.md#installing-on-wsl) permet déjà de relancer `agent-replay` après installation. Pour le portage Windows, examiner en particulier [la configuration de GPUI](../../Cargo.toml) et les accès spécifiques à Unix dans [l’index](../../src/imports/index.rs) et [le lecteur de diffs](../../src/imports/edition.rs).

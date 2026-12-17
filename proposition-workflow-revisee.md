# Proposition : workflow spec-driven (version révisée)

## Règle absolue

Les specs doivent permettre de créer l'application dans son intégralité, avec un périmètre fonctionnel défini et des tests automatisés. Ce qui ne peut pas être testé automatiquement est indiqué comme tel.

## Glossaire

| Terme | Sens |
| --- | --- |
| Spec | Le document qui décrit une partie de l'application. |
| Family | Une catégorie de specs : structural, building block ou domain. |
| Structural | La family des specs qui décrivent le socle de l'application. |
| Domain | Une partie de l'application, hors du socle, qui répond à un use case. |
| Building block | Un morceau réutilisable, qui fournit le même fonctionnement à deux domains. |
| Data source | Ce qui fournit des données à un domain depuis l'extérieur de l'application, et les traduit dans les termes de ce domain. |
| Feature | Une partie d'un domain, qui a sa propre définition, son propre cycle de vie et ses parties fonctionnel, affichage et tests. |
| Use case | Un besoin de l'utilisateur auquel l'application répond. |
| Test bench | L'outil qui fait tourner l'application sans intervention humaine, sur des données fixes. |
| Reference | Un ouvrage que l'on consulte pour trouver une information précise. Une reference n'est pas une spec. |

## 1. Trois families de specs

| Family | Dossier |
| --- | --- |
| Structural | `specs-v2/structural/` |
| Building block | `specs-v2/building-block/` |
| Domain | `specs-v2/domain/` |

Chaque spec est rangée dans le dossier de sa family. Chaque family a son template, rangé dans `specs-v2/_template/`. Le guide de rédaction d'une spec est rangé dans `specs-v2/guide.md`. Le glossaire est rangé dans `specs-v2/glossary.md`.

**Structural.** La première spec structural définit le découpage en domains.

**Building block.** Un building block n'existe que si deux domains partagent le même fonctionnement. Sa spec définit ce fonctionnement et son contrat d'interface : ce qui entre, ce qui sort.

**Domain.** Un domain par use case, pas par data source. Un domain se découpe en features. Chaque feature a sa définition, son cycle de vie, et ses parties fonctionnel, affichage et tests. Tout comportement d'un domain est défini dans une feature, sauf celui dont il hérite d'un building block. Une data source se branche sur un domain et traduit ses données dans les termes de ce domain.

## 2. La spec

La spec décrit le produit, rien d'autre : ni décision, ni justification, ni implémentation, ni ticket, ni exemple.

Un glossaire fixe les termes propres au projet : les specs les emploient dans ce sens. Un mot pris dans son sens courant, ou dans son sens Windows, n'y figure pas.

Le format d'une spec est défini par le template de sa family.

| Family | Parties du template |
| --- | --- |
| Structural | Fonctionnel, Affichage, Tests (avec Cas limites) |
| Building block | Contrat d'interface (ce qui entre, ce qui sort), Fonctionnel, Affichage, Tests (avec Cas limites) |
| Domain | Use case, Data sources, Building blocks (optionnel), puis pour chaque feature : Définition, Cycle de vie, Fonctionnel, Affichage, Tests (avec Cas limites) |

Le guide donne les règles de rédaction communes à toutes les specs, et ce que contient chaque partie.

### 2.1 Fonctionnel

Le fonctionnel décrit ce que fait la partie décrite : les données qu'elle reçoit, les règles qu'elle leur applique et ce qu'elle produit.

- Il décrit le comportement observable, pas la façon de l'obtenir.
- Chaque règle se réalise sans interprétation.
- Dans un domain, chaque règle appartient à une feature. Une data source n'y apparaît que par les données qu'elle fournit, dans les termes du domain.
- Dans un building block, le fonctionnel ne porte que sur ce qui entre et ce qui sort selon son contrat d'interface.

### 2.2 Affichage

L'affichage décrit ce que l'utilisateur voit et ce qu'il peut faire : les éléments affichés, leur contenu, leurs états, les actions possibles et leur effet.

- L'apparence des éléments vient du design system, une reference écrite sur gpui-base (gpui-kit) et alignée sur les recommandations Microsoft. La spec nomme les éléments du design system ; elle ne décrit pas leur apparence.
- Aucune animation, aucune traduction.

### 2.3 Tests

Les tests décrivent ce qu'on valide, pas le code.

- Chaque règle du fonctionnel et de l'affichage, et chaque changement d'état du cycle de vie, a au moins un test. Ce qui ne peut pas être testé automatiquement est indiqué comme tel.
- Un test donne les règles et les changements d'état qu'il valide, les données fixes de départ, l'action, et le résultat attendu.
- Tout test passe par le test bench, sur des données fixes.
- Aucun test ne s'exécute en temps réel : aucun test n'attend un délai ni ne mesure sur une durée. Le temps d'un test est celui que fixent les données fixes du test bench.
- Les cas limites sont écrits dans la partie Cas limites, chacun avec son résultat attendu.

## 3. Un changement modifie les specs directement

- Un changement passe par une seule validation, sans ajouts sur des ajouts. Après la validation, plus de question ni d'interprétation.
- Une session réalise une seule étape. L'étape suivante démarre dans une session neuve, à partir des documents du dépôt seuls.

## 4. Les étapes

### Avant la validation

1. **Relecture.** L'agent de relecture ne reçoit que le document relu. Il ne propose aucun ajout : un cas imaginé n'entre dans les specs que si l'utilisateur le demande, ou si une preuve l'a constaté.
2. **Validation** par l'utilisateur.

## 5. Le blocage est la seule sortie

Ce que la spec ne permet pas de réaliser sans interprétation arrête l'agent, sans contournement.

## 6. Mise en place

Les étapes se suivent dans cet ordre :

1. L'existant est supprimé. Chaque fichier est ensuite créé neuf.
2. Le guide.
3. Le design system.
4. Les templates.
5. Les specs structural.

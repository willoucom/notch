# Exigences du workflow

1. **Réécriture complète** : rien n'est repris de l'existant.
2. **La spec permet de créer l'application dans son intégralité.**
3. **La spec décrit le produit, rien d'autre** : ni décision, ni justification, ni implémentation, ni ticket, ni exemple.
4. **Une seule validation**, sans ajouts sur des ajouts. Après la validation, plus de question ni d'interprétation.
5. **Les specs sont rangées par family** (structural, building block, domain), avec un template par family.
6. **Un domain se découpe en features.** Chaque feature a sa définition, son cycle de vie, et ses parties fonctionnel, affichage et tests. Tout comportement d'un domain est défini dans une feature, sauf celui dont il hérite d'un building block.
7. **Deux domains qui partagent le même fonctionnement passent par un building block.** Un building block a un contrat d'interface : ce qui entre, ce qui sort.
8. **Le design system est une référence, écrite sur gpui-base (gpui-kit)**, lisible par un humain dans sa vitrine, alignée sur les recommandations Microsoft. Pas d'animations, pas de traduction.
9. **Tests** : tout passe par le test bench, sur des données fixes ; tout ce qui peut être testé automatiquement l'est, ce qui ne peut pas l'être est indiqué comme tel. On décrit ce qu'on valide, pas le code. Les cas limites sont écrits dans la spec. Aucun test ne s'exécute en temps réel : aucun test n'attend un délai ni ne mesure sur une durée.
10. **Les templates d'abord**, écrits par un autre agent.
11. **La relecture ne propose aucun ajout** : un cas imaginé n'entre dans les specs que si l'utilisateur le demande, ou si une preuve l'a constaté.
12. **L'existant est supprimé en premier** ; chaque fichier est créé neuf, et un agent de relecture ne reçoit que le document relu.
13. **Une session par étape** : la suivante démarre dans une session neuve, à partir des documents du dépôt seuls.
14. **Approche** : le DDD donne le découpage et le vocabulaire, le SDD donne le déroulement.
15. **Un domain par use case, pas par data source** : une data source se branche sur un domain et traduit ses données dans les termes de ce domain.
16. **La première spec structural définit le découpage en domains.**
17. **Processus** : spec, puis code, puis livraison.
18. **Un glossaire fixe les termes propres au projet** : les specs les emploient dans ce sens. Un mot pris dans son sens courant, ou dans son sens Windows, n'y figure pas.
19. **Une référence unique** décrit le workflow. Les autres fichiers y renvoient, sans la reformuler.
20. **Format des exigences** : chaque exigence suit la syntaxe EARS. La spec est fermée : un cas qu'aucune exigence n'énonce n'est pas demandé, et ce n'est pas un défaut. Chaque exigence déclare son mode de vérification.
21. **La relecture est un test de compréhension et de désambiguïsation.** L'agent de relecture restitue ce qu'il a compris de chaque exigence et de chaque test ; quand une phrase permet plusieurs lectures, il les donne toutes. Le contributeur compare avec ce qu'il a voulu : chaque écart est une ambiguïté à corriger, et rien d'autre n'est un défaut.

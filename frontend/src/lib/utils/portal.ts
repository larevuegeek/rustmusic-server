// Action `use:portal` : l'élément part au bout de <body>. Un menu ouvert depuis
// la barre latérale (qui défile, et se replie) n'y est plus rogné.

export function portal(node: HTMLElement) {
    node.ownerDocument.body.appendChild(node);
    return {
        destroy() {
            node.remove();
        },
    };
}

/**
 * Ferme au clic à côté et sur Échap. Le clic qui a ouvert ne compte pas : on
 * attend la fin de son cycle avant d'écouter. Rend la fonction qui arrête.
 * `doc` : le document de l'élément (le mini-lecteur vit dans une autre fenêtre).
 */
export function closeOnOutside(inside: () => (Node | null | undefined)[], close: () => void, doc: Document = document) {
    const dehors = (e: MouseEvent) => {
        const cible = e.target as Node;
        if (!inside().some((el) => el?.contains(cible))) close();
    };
    const echap = (e: KeyboardEvent) => {
        if (e.key === "Escape") close();
    };
    const timer = setTimeout(() => doc.addEventListener("click", dehors), 50);
    doc.addEventListener("keydown", echap);
    return () => {
        clearTimeout(timer);
        doc.removeEventListener("click", dehors);
        doc.removeEventListener("keydown", echap);
    };
}

/** Carte de choix du panneau Filtres (qualité, format), cochée ou non. */
export const cardClass = (on: boolean) =>
    `rounded-xl border-[1.5px] text-left cursor-pointer transition-colors disabled:opacity-40 disabled:cursor-default ${
        on ? "bg-(--rg-gbg) border-(--rg-g) text-(--rg-tx)" : "bg-(--rg-s2) border-transparent text-(--rg-tx2) hover:border-(--rg-bd2)"
    }`;

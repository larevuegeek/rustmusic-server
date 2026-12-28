import { edgeSpeed } from "#lib/utils/edgeScroll.ts";

/**
 * Glisser-déposer d'une liste par la poignée, qui capture le pointeur (souris, doigt, stylet).
 * Les lignes portent leur rang dans la file dans `data-qi` : un titre qui démarre pendant le
 * geste ne le change pas. `move(from, to)` : le titre lâché prend la place `to`.
 */
export class QueueDrag {
    from = $state<number | null>(null);
    private over = $state<number | null>(null);
    private pointer = { x: 0, y: 0 };
    private handle: HTMLElement | null = null;
    private frame = 0;

    /** `first` : le premier rang où déposer, celui qui suit le titre en cours. */
    constructor(private move: (from: number, to: number) => void, private first: () => number = () => 0) {}

    grab(e: PointerEvent, i: number) {
        if (e.button !== 0) return;
        e.preventDefault();
        e.stopPropagation();
        this.cancel();
        this.from = i;
        this.pointer = { x: e.clientX, y: e.clientY };
        this.handle = e.currentTarget as HTMLElement;
        this.handle.setPointerCapture(e.pointerId);
        // En capture : Échap annule le geste avant de fermer le panneau.
        this.window?.addEventListener("keydown", this.onKeydown, true);
        this.frame = this.window?.requestAnimationFrame(this.scroll) ?? 0;
    }

    drag = (e: PointerEvent) => {
        if (this.from === null) return;
        this.pointer = { x: e.clientX, y: e.clientY };
        this.aim();
    };

    drop = () => {
        const { from, over } = this;
        this.cancel();
        // La lecture a pu avancer pendant le geste : un titre déjà passé ne bouge plus.
        if (from === null || over === null || from < this.first()) return;
        const to = Math.max(over, this.first());
        if (from !== to) this.move(from, to);
    };

    cancel = () => {
        this.window?.removeEventListener("keydown", this.onKeydown, true);
        this.window?.cancelAnimationFrame(this.frame);
        this.handle = null;
        this.from = null;
        this.over = null;
    };

    /** Le bord de la ligne `i` où le titre tombera : au-dessus en remontant, au-dessous en descendant. */
    mark(i: number): "above" | "below" | null {
        if (this.from === null || this.over !== i || this.from === i) return null;
        return this.from < i ? "below" : "above";
    }

    /** La fenêtre de la liste : le mini-lecteur vit dans la sienne. */
    private get window() {
        return this.handle?.ownerDocument.defaultView ?? null;
    }

    private aim() {
        const row = this.handle?.ownerDocument.elementFromPoint(this.pointer.x, this.pointer.y)?.closest<HTMLElement>("[data-qi]");
        if (row) this.over = Number(row.dataset.qi);
    }

    /** À chaque image : près d'un bord, la liste défile sous le titre tenu, même immobile. */
    private scroll = () => {
        const box = this.handle?.closest<HTMLElement>(".overflow-y-auto");
        if (!this.handle?.isConnected || !box) return this.cancel();
        const { top, bottom } = box.getBoundingClientRect();
        const speed = edgeSpeed(this.pointer.y, top, bottom);
        if (speed) {
            box.scrollTop += speed;
            this.aim();
        }
        this.frame = this.window?.requestAnimationFrame(this.scroll) ?? 0;
    };

    private onKeydown = (e: KeyboardEvent) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopImmediatePropagation();
        this.cancel();
    };
}

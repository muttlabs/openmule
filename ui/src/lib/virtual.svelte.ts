import { rowWindow } from "./rowwindow";

/** Renders only the rows of a long table near the screen. Give `attach` to the tbody,
 * draw rows `start`..`end` of the list and spacer rows of `before` and `after` pixels. */
export class Rows {
  #top = $state(0);
  #height = $state(typeof innerHeight === "number" ? innerHeight : 800);
  #rowH = $state(40);

  range(n: number) { return rowWindow(n, this.#top, this.#height, this.#rowH); }

  attach = (body: HTMLElement) => {
    let frame = 0;
    const measure = () => {
      frame = 0;
      // The page viewport bounds what any scroller can show, whichever of them scrolls.
      const r = body.getBoundingClientRect();
      this.#top = -r.top;
      this.#height = innerHeight;
      const real = body.querySelectorAll(":scope > tr:not(.spacer)");
      if (real.length > 10) {
        const h = Array.from(real).reduce((s, tr) => s + (tr as HTMLElement).offsetHeight, 0) / real.length;
        if (Math.abs(h - this.#rowH) > 1) this.#rowH = h;
      }
    };
    const later = () => { frame ||= requestAnimationFrame(measure); };
    addEventListener("scroll", later, { capture: true, passive: true });
    addEventListener("resize", later);
    later();
    return () => { cancelAnimationFrame(frame); removeEventListener("scroll", later, { capture: true }); removeEventListener("resize", later); };
  };
}

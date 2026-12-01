import * as React from "react";
import { createPortal } from "react-dom";

/**
 * Anchored popups (dropdowns, date pickers, menus) rendered in a portal with `position: fixed`,
 * so no `overflow` ancestor (modal body, card, scroll area) can clip them. The panel opens below
 * its trigger, flips above when there is more room there, is clamped inside the viewport with an
 * 8px margin, and caps its height to the space available (contents scroll inside).
 */

const MARGIN = 8;

export interface FloatingOptions {
  /** Horizontal alignment to the trigger. */
  align?: "start" | "end";
  /** Panel width follows the trigger width. */
  matchWidth?: boolean;
  /** Gap between trigger and panel (px). */
  gap?: number;
}

export function useFloatingPanel(
  open: boolean,
  anchorRef: React.RefObject<HTMLElement | null>,
  { align = "start", matchWidth = false, gap = 6 }: FloatingOptions = {}
) {
  const panelRef = React.useRef<HTMLDivElement>(null);
  const [style, setStyle] = React.useState<React.CSSProperties>(HIDDEN);

  const update = React.useCallback(() => {
    const anchor = anchorRef.current;
    const panel = panelRef.current;
    if (!anchor || !panel) return;
    const r = anchor.getBoundingClientRect();
    const vw = document.documentElement.clientWidth;
    const vh = window.visualViewport?.height ?? window.innerHeight;
    const width = matchWidth ? Math.min(r.width, vw - MARGIN * 2) : undefined;

    // Measure the natural size (without the previous height cap).
    const prevMax = panel.style.maxHeight;
    panel.style.maxHeight = "none";
    if (width !== undefined) panel.style.width = `${width}px`;
    const pw = panel.offsetWidth;
    const ph = panel.offsetHeight;
    panel.style.maxHeight = prevMax;

    let left = align === "end" ? r.right - pw : r.left;
    left = Math.max(MARGIN, Math.min(left, vw - pw - MARGIN));

    const below = vh - r.bottom - gap - MARGIN;
    const above = r.top - gap - MARGIN;
    let top: number;
    let maxHeight: number;
    if (ph <= below || below >= above) {
      maxHeight = Math.max(below, 120);
      top = r.bottom + gap;
    } else {
      maxHeight = Math.max(above, 120);
      top = r.top - gap - Math.min(ph, maxHeight);
    }

    const next: React.CSSProperties = {
      position: "fixed",
      top: Math.round(top),
      left: Math.round(left),
      width,
      maxWidth: vw - MARGIN * 2,
      maxHeight: Math.floor(maxHeight),
      zIndex: 70,
    };
    setStyle((prev) => (sameStyle(prev, next) ? prev : next));
  }, [anchorRef, align, matchWidth, gap]);

  React.useLayoutEffect(() => {
    if (!open) {
      setStyle(HIDDEN);
      return;
    }
    update();
    let raf = 0;
    const schedule = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(update);
    };
    window.addEventListener("scroll", schedule, true);
    window.addEventListener("resize", schedule);
    window.visualViewport?.addEventListener("resize", schedule);
    const ro = typeof ResizeObserver !== "undefined" ? new ResizeObserver(schedule) : null;
    if (panelRef.current) ro?.observe(panelRef.current);
    return () => {
      cancelAnimationFrame(raf);
      window.removeEventListener("scroll", schedule, true);
      window.removeEventListener("resize", schedule);
      window.visualViewport?.removeEventListener("resize", schedule);
      ro?.disconnect();
    };
  }, [open, update]);

  return { panelRef, style };
}

/** Closes on a press outside both the trigger container and the (portaled) panel, and on Escape. */
export function useDismiss(
  open: boolean,
  onClose: () => void,
  refs: Array<React.RefObject<HTMLElement | null>>
) {
  const refsRef = React.useRef(refs);
  refsRef.current = refs;
  React.useEffect(() => {
    if (!open) return;
    function onPointerDown(e: PointerEvent | MouseEvent) {
      const t = e.target as Node;
      if (refsRef.current.some((r) => r.current?.contains(t))) return;
      onClose();
    }
    function onKeyDown(e: KeyboardEvent) {
      if (e.key !== "Escape") return;
      // Close only this popup, not a modal that contains it.
      e.stopPropagation();
      onClose();
    }
    document.addEventListener("pointerdown", onPointerDown);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [open, onClose]);
}

export function FloatingPortal({ children }: { children: React.ReactNode }) {
  if (typeof document === "undefined") return null;
  return createPortal(children, document.body);
}

const HIDDEN: React.CSSProperties = { position: "fixed", top: 0, left: 0, visibility: "hidden", zIndex: 70 };

function sameStyle(a: React.CSSProperties, b: React.CSSProperties) {
  return (
    a.top === b.top &&
    a.left === b.left &&
    a.width === b.width &&
    a.maxWidth === b.maxWidth &&
    a.maxHeight === b.maxHeight &&
    a.visibility === b.visibility
  );
}

import { useEffect, useId, useRef, type CSSProperties, type ReactNode } from "react";

import { arm, float, follow, hot, ink } from "@/shared/helpers/line-art";

type ArtProps = {
  width: number;
  height: number;
  className?: string;
  delay?: number;
  ink?: boolean;
  float?: boolean;
  children: (id: string) => ReactNode;
};

type LabelProps = {
  x: number;
  y: number;
  text: string;
  end?: boolean;
  start?: boolean;
  lit?: boolean;
};

type BoxProps = { x: number; y: number; w: number; h: number };
type Go = "draw" | "pop" | "flash" | "bead" | "press" | "grow" | "slot" | "keep";
type OnProps = {
  name: string;
  go?: Go;
  wait?: number;
  path?: string;
  children: ReactNode;
};
type PointProps = { x: number; y: number };
type BackdropProps = { id: string; w: number; h: number; glow: [number, number, number, number] };

const CURSOR = "M0 0 L0 10 L2.6 7.6 L4.6 11.8 L6.4 11 L4.4 6.8 L8 6.6 Z";

/**
 * @name round
 * @description Rounds a computed coordinate to two decimals so the server and the
 * browser render the same attribute text and React does not report a hydration mismatch.
 *
 * @example
 * <line x1={round(66 + 26 * Math.sin(angle))} />
 */
export function round(value: number) {
  return Number(value.toFixed(2));
}

/**
 * @name polar
 * @description Converts a radius and an angle (clockwise from the top) into rounded
 * x and y coordinates around a centre.
 *
 * @example
 * const [x, y] = polar(66, 60, 30, Math.PI / 6);
 */
export function polar(cx: number, cy: number, radius: number, angle: number) {
  return [round(cx + radius * Math.sin(angle)), round(cy - radius * Math.cos(angle))] as const;
}

/**
 * @name useDrawn
 * @description Arms every drawing under the returned ref for the draw-in, marks the
 * container live while it is in view, and starts the draw-in the first time it scrolls
 * into view. Reduced motion leaves the container untouched so the static scene shows.
 *
 * @example
 * const grid = useDrawn<HTMLUListElement>();
 * return <ul ref={grid} className="kk-drawn">...</ul>;
 */
export function useDrawn<Node extends HTMLElement>(threshold = 0.15, step = 14, cap = 420) {
  const ref = useRef<Node>(null);

  useEffect(() => {
    const node = ref.current;
    if (!node || window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    arm(node, step, cap);
    node.dataset["live"] = "false";
    const observer = new IntersectionObserver(
      ([entry]) => {
        const seen = Boolean(entry?.isIntersecting);
        node.dataset["live"] = String(seen);
        if (seen) node.dataset["draw"] = "on";
      },
      { threshold },
    );
    observer.observe(node);
    return () => observer.disconnect();
  }, [threshold, step, cap]);

  return ref;
}

export function Art({
  width,
  height,
  className,
  delay = 0,
  ink: inked = true,
  float: floated = true,
  children,
}: ArtProps) {
  const id = `kk-${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const svg = useRef<SVGSVGElement>(null);

  useEffect(() => {
    const node = svg.current;
    const surface = node?.closest(".kk-surface");
    if (!node || !(surface instanceof HTMLElement)) return;
    const stopFloat = floated ? float(node, surface) : undefined;
    const stopInk = inked ? ink(node, surface) : undefined;
    const stopHot = hot(node, surface);
    return () => {
      stopFloat?.();
      stopInk?.();
      stopHot();
    };
  }, [inked, floated]);

  const style = { "--kk-delay": `${delay}ms` } as CSSProperties;
  return (
    <svg
      ref={svg}
      className={className ? `kk-art ${className}` : "kk-art"}
      viewBox={`0 0 ${width} ${height}`}
      aria-hidden="true"
      focusable="false"
      style={style}
    >
      {children(id)}
    </svg>
  );
}

/**
 * @name useFollow
 * @description Calls the handler with the pointer position in the drawing's user
 * space while the pointer moves over the surrounding `.kk-surface`, and with null when
 * it leaves. Attach the returned ref to a group inside the drawing.
 *
 * @example
 * const live = useFollow((point) => setPoint(point));
 * return <g ref={live}>...</g>;
 */
export function useFollow(onPoint: (point: DOMPoint | null) => void) {
  const ref = useRef<SVGGElement>(null);
  const handler = useRef(onPoint);

  useEffect(() => {
    handler.current = onPoint;
  });

  useEffect(() => {
    const node = ref.current;
    const svg = node?.ownerSVGElement;
    const surface = svg?.closest(".kk-surface");
    if (!svg || !(surface instanceof HTMLElement)) return;
    return follow(svg, surface, (point) => handler.current(point));
  }, []);

  return ref;
}

export function Hot({ name, x, y, w, h }: BoxProps & { name: string }) {
  return <rect className="kk-art-hit" data-hot={name} x={x} y={y} width={w} height={h} />;
}

export function On({ name, go, wait, path, children }: OnProps) {
  const vars: Record<string, string> = {};
  if (wait) vars["--kk-wait"] = `${wait}ms`;
  if (path) vars["--kk-path"] = `"${path}"`;
  return (
    <g data-on={name} className={go ? `kk-go-${go}` : undefined} style={vars as CSSProperties}>
      {children}
    </g>
  );
}

export function Label({ x, y, text, end, start, lit }: LabelProps) {
  const anchor = end ? "end" : start ? "start" : "middle";
  return (
    <text
      className={lit ? "kk-art-label kk-art-label-lit" : "kk-art-label"}
      x={x}
      y={y}
      textAnchor={anchor}
    >
      {text}
    </text>
  );
}

export function Backdrop({ id, w, h, glow }: BackdropProps) {
  const [gx, gy, grx, gry] = glow;
  return (
    <>
      <defs>
        <pattern id={`${id}-dots`} width="12" height="12" patternUnits="userSpaceOnUse">
          <circle cx="6" cy="6" r="0.6" style={{ fill: "var(--faint)", stroke: "none" }} />
        </pattern>
        <radialGradient id={`${id}-fade`}>
          <stop offset="0" stopColor="#fff" stopOpacity="0.5" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
        <radialGradient id={`${id}-glow`}>
          <stop offset="0" style={{ stopColor: "var(--accent)", stopOpacity: 0.1 }} />
          <stop offset="0.55" style={{ stopColor: "var(--accent)", stopOpacity: 0.03 }} />
          <stop offset="1" style={{ stopColor: "var(--accent)", stopOpacity: 0 }} />
        </radialGradient>
        <mask id={`${id}-mask`}>
          <rect width={w} height={h} style={{ fill: `url(#${id}-fade)`, stroke: "none" }} />
        </mask>
      </defs>
      <rect
        className="kk-art-dash"
        width={w}
        height={h}
        mask={`url(#${id}-mask)`}
        style={{ fill: `url(#${id}-dots)`, stroke: "none" }}
      />
      <path
        className="kk-art-fine"
        d={`M6 14 V6 H14 M${w - 14} 6 H${w - 6} V14 M${w - 6} ${h - 14} V${h - 6} H${w - 14} M14 ${h - 6} H6 V${h - 14}`}
      />
      <g className="kk-art-layer" data-depth="0.15">
        <ellipse
          className="kk-art-dash"
          cx={gx}
          cy={gy}
          rx={grx}
          ry={gry}
          style={{ fill: `url(#${id}-glow)`, stroke: "none" }}
        />
      </g>
    </>
  );
}

export function Aperture({ x, y, r }: PointProps & { r: number }) {
  return (
    <>
      <circle cx={x} cy={y} r={r} />
      <circle className="kk-art-fine" cx={x} cy={y} r={r * 0.38} />
    </>
  );
}

export function Shadow({ x, y, rx, ry }: PointProps & { rx: number; ry: number }) {
  return (
    <ellipse className="kk-art-dash kk-art-fine kk-art-shadow" cx={x} cy={y} rx={rx} ry={ry} />
  );
}

export function Dim({
  x1,
  y1,
  x2,
  y2,
  text,
}: {
  x1: number;
  y1: number;
  x2: number;
  y2: number;
  text: string;
}) {
  const vertical = x1 === x2;
  const tick = 3;
  const mx = (x1 + x2) / 2;
  const my = (y1 + y2) / 2;
  return (
    <>
      <line className="kk-art-fine" x1={x1} y1={y1} x2={x2} y2={y2} />
      {vertical ? (
        <>
          <line className="kk-art-fine" x1={x1 - tick} y1={y1} x2={x1 + tick} y2={y1} />
          <line className="kk-art-fine" x1={x2 - tick} y1={y2} x2={x2 + tick} y2={y2} />
          <text className="kk-art-label" x={x1 - 4} y={my + 2.4} textAnchor="end">
            {text}
          </text>
        </>
      ) : (
        <>
          <line className="kk-art-fine" x1={x1} y1={y1 - tick} x2={x1} y2={y1 + tick} />
          <line className="kk-art-fine" x1={x2} y1={y2 - tick} x2={x2} y2={y2 + tick} />
          <text className="kk-art-label" x={mx} y={y1 - 3} textAnchor="middle">
            {text}
          </text>
        </>
      )}
    </>
  );
}

export function Lead({
  x,
  y,
  tx,
  ty,
  text,
  end,
}: PointProps & { tx: number; ty: number; text: string; end?: boolean }) {
  const width = text.length * 4.1;
  const ux = end ? tx - width : tx;
  return (
    <>
      <line className="kk-art-fine" x1={x} y1={y} x2={tx} y2={ty} />
      <line className="kk-art-fine" x1={ux} y1={ty} x2={ux + width} y2={ty} />
      <text
        className="kk-art-label"
        x={end ? tx : tx}
        y={ty - 2.5}
        textAnchor={end ? "end" : "start"}
      >
        {text}
      </text>
    </>
  );
}

export function Screen({ x, y, w, h }: BoxProps) {
  const cx = x + w / 2;
  return (
    <>
      <rect className="kk-art-face" x={x} y={y} width={w} height={h} rx="2" />
      <rect className="kk-art-fine" x={x + 4} y={y + 4} width={w - 8} height={h - 8} />
      <line x1={cx} y1={y + h} x2={cx} y2={y + h + 7} />
      <line x1={cx - 14} y1={y + h + 7} x2={cx + 14} y2={y + h + 7} />
    </>
  );
}

export function Win({ x, y, w, h }: BoxProps) {
  return (
    <>
      <rect className="kk-art-face" x={x} y={y} width={w} height={h} rx="2" />
      <line className="kk-art-fine" x1={x} y1={y + 8} x2={x + w} y2={y + 8} />
      <circle className="kk-art-fine" cx={x + 5} cy={y + 4} r="1.1" />
      <circle className="kk-art-fine" cx={x + 10} cy={y + 4} r="1.1" />
      <line className="kk-art-fine" x1={x + 8} y1={y + 18} x2={x + w * 0.62} y2={y + 18} />
      <line className="kk-art-fine" x1={x + 8} y1={y + 26} x2={x + w * 0.8} y2={y + 26} />
      <line className="kk-art-fine" x1={x + 8} y1={y + 34} x2={x + w * 0.5} y2={y + 34} />
    </>
  );
}

export function Doc({ x, y, w, h }: BoxProps) {
  const fold = w * 0.3;
  return (
    <>
      <path
        className="kk-art-face"
        d={`M${x} ${y} H${x + w - fold} L${x + w} ${y + fold} V${y + h} H${x} Z`}
      />
      <path d={`M${x + w - fold} ${y} V${y + fold} H${x + w}`} />
      <line className="kk-art-fine" x1={x + 7} y1={y + h * 0.5} x2={x + w - 7} y2={y + h * 0.5} />
      <line
        className="kk-art-fine"
        x1={x + 7}
        y1={y + h * 0.64}
        x2={x + w - 11}
        y2={y + h * 0.64}
      />
      <line className="kk-art-fine" x1={x + 7} y1={y + h * 0.78} x2={x + w - 7} y2={y + h * 0.78} />
    </>
  );
}

export function Clip({ x, y, w, h }: BoxProps) {
  return (
    <>
      <rect className="kk-art-face" x={x} y={y} width={w} height={h} rx="3" />
      <rect x={x + w / 2 - 8} y={y - 4} width="16" height="7" rx="2" />
      <line className="kk-art-fine" x1={x + 8} y1={y + h * 0.38} x2={x + w - 8} y2={y + h * 0.38} />
      <line
        className="kk-art-fine"
        x1={x + 8}
        y1={y + h * 0.54}
        x2={x + w - 14}
        y2={y + h * 0.54}
      />
      <line className="kk-art-fine" x1={x + 8} y1={y + h * 0.7} x2={x + w - 10} y2={y + h * 0.7} />
    </>
  );
}

export function Tiles({ x, y }: PointProps) {
  const cells = [0, 1, 2, 3, 4, 5];
  return (
    <>
      {cells.map((cell) => (
        <rect
          key={cell}
          className="kk-art-fine"
          x={x + (cell % 3) * 11}
          y={y + Math.floor(cell / 3) * 11}
          width="9"
          height="9"
        />
      ))}
    </>
  );
}

export function Cloud({ x, y }: PointProps) {
  return (
    <path
      className="kk-art-face"
      transform={`translate(${x} ${y})`}
      d="M0 23 H36 A8 8 0 0 0 36 7 A12 12 0 0 0 15 0 A10 10 0 0 0 0 8 A7.5 7.5 0 0 0 0 23 Z"
    />
  );
}

export function Handles({ x, y, w, h }: BoxProps) {
  const points: [number, number][] = [
    [x, y],
    [x + w / 2, y],
    [x + w, y],
    [x + w, y + h / 2],
    [x + w, y + h],
    [x + w / 2, y + h],
    [x, y + h],
    [x, y + h / 2],
  ];
  return (
    <>
      {points.map(([px, py], index) => (
        <rect
          key={index}
          className="kk-art-fill"
          x={px - 1.8}
          y={py - 1.8}
          width="3.6"
          height="3.6"
        />
      ))}
    </>
  );
}

export function Cursor({ x, y }: PointProps) {
  return <path className="kk-art-lit" transform={`translate(${x} ${y})`} d={CURSOR} />;
}

export function Loupe({ x, y, r }: PointProps & { r: number }) {
  const lines = [-1, 0, 1].map((at) => {
    const offset = round((at * r) / 2);
    return [offset, round(Math.sqrt(r * r - offset * offset))] as const;
  });
  return (
    <g className="kk-art-loupe">
      <circle className="kk-art-fine" cx={x} cy={y} r={r + 3} />
      <circle className="kk-art-face" cx={x} cy={y} r={r} />
      {lines.map(([at, half]) => (
        <g key={at}>
          <line className="kk-art-fine" x1={x + at} y1={y - half} x2={x + at} y2={y + half} />
          <line className="kk-art-fine" x1={x - half} y1={y + at} x2={x + half} y2={y + at} />
        </g>
      ))}
      <rect className="kk-art-fill" x={x - 2.5} y={y - 2.5} width="5" height="5" />
    </g>
  );
}

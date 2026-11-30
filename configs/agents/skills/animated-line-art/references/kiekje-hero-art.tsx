import { Art, Backdrop, Clip, Doc, Handles, Label, Loupe, Tiles, Win } from "./art";

type PlaneProps = { y: number; depth: number; children?: React.ReactNode };

const PLANE_X = 160;
const PLANE_W = 200;
const PLANE_H = 90;
const SHEAR = 52;
const PLANES = [248, 192, 136, 80, 24] as const;
const LABELS = [
  "your screen",
  "raw frame, every monitor",
  "selection",
  "annotations",
  "clipboard, file, gallery",
];

function outline(y: number) {
  return `M${PLANE_X} ${y} H${PLANE_X + PLANE_W} L${PLANE_X + PLANE_W - SHEAR} ${y + PLANE_H} H${PLANE_X - SHEAR} Z`;
}

function Plane({ y, depth, children }: PlaneProps) {
  return (
    <g className="kk-art-layer" data-depth={depth}>
      <g transform={`translate(${PLANE_X} ${y}) skewX(-30)`}>
        <rect className="kk-art-face" width={PLANE_W} height={PLANE_H} />
        {children}
      </g>
    </g>
  );
}

function Leader({ y, text, sub }: { y: number; text: string; sub?: string | undefined }) {
  const mid = y + PLANE_H / 2;
  return (
    <>
      <line className="kk-art-fine" x1={PLANE_X + PLANE_W - 30} y1={mid} x2={372} y2={mid} />
      <Label x={378} y={mid + 2.2} text={text} start />
      {sub && <Label x={378} y={mid + 11.5} text={sub} start />}
    </>
  );
}

export function HeroArt() {
  return (
    <Art width={480} height={360} className="kk-art-hero">
      {(id) => (
        <>
          <Backdrop id={id} w={480} h={360} glow={[220, 190, 190, 150]} />
          <g className="kk-art-layer" data-depth="0.8">
            <line
              className="kk-art-dash kk-art-fine"
              x1={PLANE_X - SHEAR}
              y1={PLANES[0] + PLANE_H}
              x2={PLANE_X - SHEAR}
              y2={PLANES[4] + PLANE_H - 20}
            />
            <line
              className="kk-art-dash kk-art-fine"
              x1={PLANE_X + PLANE_W}
              y1={PLANES[0]}
              x2={PLANE_X + PLANE_W}
              y2={PLANES[4] - 10}
            />
          </g>
          <Plane y={PLANES[0]} depth={0.5}>
            <Win x={18} y={14} w={84} h={54} />
            <Win x={76} y={30} w={104} h={52} />
          </Plane>
          <Plane y={PLANES[1]} depth={0.7}>
            <rect className="kk-art-dash" x="10" y="8" width="180" height="74" />
            <path
              className="kk-art-lit"
              d="M10 20 V8 H22 M178 8 H190 V20 M190 70 V82 H178 M22 82 H10 V70"
            />
          </Plane>
          <Plane y={PLANES[2]} depth={0.9}>
            <rect x="60" y="22" width="80" height="44" />
            <line className="kk-art-fine" x1="60" y1="16" x2="140" y2="16" />
            <line className="kk-art-fine" x1="60" y1="13" x2="60" y2="19" />
            <line className="kk-art-fine" x1="140" y1="13" x2="140" y2="19" />
          </Plane>
          <Plane y={PLANES[3]} depth={1.1}>
            <rect className="kk-art-fine" x="20" y="8" width="90" height="10" rx="5" />
            <circle className="kk-art-fine" cx="30" cy="13" r="1.3" />
            <circle className="kk-art-fine" cx="40" cy="13" r="1.3" />
            <circle className="kk-art-fine" cx="50" cy="13" r="1.3" />
            <circle className="kk-art-fine" cx="60" cy="13" r="1.3" />
            <circle className="kk-art-fine" cx="70" cy="13" r="1.3" />
            <circle className="kk-art-fine" cx="80" cy="13" r="1.3" />
            <rect className="kk-art-lit" x="60" y="36" width="70" height="34" />
            <path className="kk-art-lit" d="M36 70 L72 44" />
            <path className="kk-art-lit" d="M64 44 L72 44 L71 51" />
          </Plane>
          <Plane y={PLANES[4]} depth={1.3} />
          <g className="kk-art-layer" data-depth="0.9">
            <Loupe x={262} y={214} r={10} />
          </g>
          <g className="kk-art-layer" data-depth="1.1">
            <circle className="kk-art-face kk-art-lit" cx="286" cy="112" r="6.5" />
          </g>
          <g className="kk-art-layer" data-depth="1.3">
            <Clip x={158} y={40} w={30} h={40} />
            <Doc x={216} y={38} w={30} h={42} />
            <Tiles x={272} y={46} />
          </g>
          <g className="kk-art-layer" data-depth="0.8">
            <g className="kk-art-late">
              {PLANES.map((y, index) => (
                <path
                  key={y}
                  className="kk-art-accent kk-x-act kk-h-flash"
                  style={{ "--kk-i": String(index) } as React.CSSProperties}
                  d={outline(y)}
                />
              ))}
              <circle
                className="kk-art-fill kk-x-act kk-h-bead"
                cx={PLANE_X - SHEAR}
                cy={PLANES[0] + PLANE_H}
                r="2.6"
              />
              <g transform="translate(160 136) skewX(-30)">
                <Handles x={60} y={22} w={80} h={44} />
              </g>
              <text className="kk-art-label kk-art-label-lit" x="286" y="114.3" textAnchor="middle">
                1
              </text>
              {PLANES.map((y, index) => (
                <Leader
                  key={y}
                  y={y}
                  text={LABELS[index] ?? ""}
                  sub={index === 1 ? "14:32:18.004" : index === 2 ? "640 x 300" : undefined}
                />
              ))}
              <Label x={PLANE_X - SHEAR - 6} y={PLANES[4] + PLANE_H - 22} text="one capture" end />
            </g>
          </g>
        </>
      )}
    </Art>
  );
}

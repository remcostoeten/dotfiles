import { useState } from "react";

import {
  Art,
  Backdrop,
  Cursor,
  Handles,
  Label,
  Loupe,
  Screen,
  Shadow,
  Win,
  round,
  useFollow,
} from "./art";

type Point = { x: number; y: number };

const SWATCHES = [112, 124, 136, 148, 160, 172, 184];
const TOOLS = [196, 204, 212];

const SCREEN = { x: 32, y: 34, w: 228, h: 142 };

function onScreen(point: DOMPoint) {
  return (
    point.x >= SCREEN.x &&
    point.x <= SCREEN.x + SCREEN.w &&
    point.y >= SCREEN.y &&
    point.y <= SCREEN.y + SCREEN.h
  );
}

function Track() {
  const [at, setAt] = useState<Point | null>(null);
  const live = useFollow((point) => {
    setAt(point && onScreen(point) ? { x: round(point.x), y: round(point.y) } : null);
  });
  const lx = at ? Math.min(at.x + 28, 338) : 0;
  const ly = at ? Math.min(Math.max(at.y + 22, 30), 236) : 0;
  const left = lx > 290;

  return (
    <g ref={live} className="kk-y-track">
      {at && (
        <>
          <line
            className="kk-art-dash kk-art-fine"
            x1={SCREEN.x}
            y1={at.y}
            x2={SCREEN.x + SCREEN.w}
            y2={at.y}
          />
          <line
            className="kk-art-dash kk-art-fine"
            x1={at.x}
            y1={SCREEN.y}
            x2={at.x}
            y2={SCREEN.y + SCREEN.h}
          />
          <Loupe x={lx} y={ly} r={13} />
          <Label
            x={left ? lx - 19 : lx + 19}
            y={ly + 2.4}
            text={`${Math.round((at.x - SCREEN.x) * 10)}, ${Math.round((at.y - SCREEN.y) * 10)}`}
            end={left}
            start={!left}
          />
        </>
      )}
    </g>
  );
}

function Chevron({ x, y, turn }: { x: number; y: number; turn: number }) {
  return (
    <path
      className="kk-art-accent"
      transform={`translate(${x} ${y}) rotate(${turn})`}
      d="M-3 2 L0 -2 L3 2"
    />
  );
}

export function KeyboardArt() {
  return (
    <Art width={360} height={260} className="kk-art-keys" ink={false} float={false}>
      {(id) => (
        <>
          <Backdrop id={id} w={360} h={260} glow={[160, 120, 150, 100]} />
          <g className="kk-art-layer" data-depth="0.5">
            <line className="kk-art-fine" x1="20" y1="188" x2="340" y2="188" />
            <Shadow x={146} y={188} rx={110} ry={3} />
            <Shadow x={306} y={188} rx={34} ry={3} />
          </g>
          <g className="kk-art-layer" data-depth="0.8">
            <Screen x={28} y={30} w={236} h={150} />
            <Screen x={276} y={70} w={60} h={42} />
            <Win x={44} y={48} w={90} h={60} />
            <Win x={110} y={70} w={120} h={70} />
            <rect
              className="kk-art-face kk-art-fine"
              x="96"
              y="160"
              width="128"
              height="12"
              rx="6"
            />
            <rect className="kk-art-fine" x="28" y="208" width="236" height="14" rx="3" />
          </g>
          <g className="kk-art-layer" data-depth="1.1">
            <rect className="kk-art-face" x="100" y="78" width="120" height="76" />
            <line className="kk-art-fine" x1="112" y1="100" x2="196" y2="100" />
            <line className="kk-art-fine" x1="112" y1="112" x2="182" y2="112" />
            <line className="kk-art-fine" x1="112" y1="124" x2="200" y2="124" />
            <line className="kk-art-fine" x1="112" y1="136" x2="170" y2="136" />
            <rect
              className="kk-art-face kk-art-fine"
              x="104"
              y="60"
              width="112"
              height="10"
              rx="5"
            />
            {SWATCHES.map((x) => (
              <circle key={x} className="kk-art-fine" cx={x} cy="65" r="2.4" />
            ))}
            {TOOLS.map((x) => (
              <circle key={x} className="kk-art-fine" cx={x} cy="65" r="1.4" />
            ))}
          </g>
          <g className="kk-art-late">
            <g className="kk-y-base">
              <Handles x={100} y={78} w={120} h={76} />
            </g>
            <Label x={160} y={168.3} text="shot  video  gif  text" />
            <Label x={146} y={218.3} text="enter copy   esc cancel   g mode   ? hints" />
            <Track />

            <g className="kk-y kk-y-freeze">
              <rect className="kk-art-dash" x="34" y="22" width="236" height="150" />
              <path
                className="kk-art-accent"
                d="M34 34 V22 H46 M258 22 H270 V34 M270 160 V172 H258 M46 172 H34 V160"
              />
              <Label x={152} y={16} text="frozen, 14:32:18.004" />
            </g>
            <g className="kk-y kk-y-every">
              <rect className="kk-art-accent" x="28" y="30" width="236" height="150" rx="2" />
              <rect className="kk-art-accent" x="276" y="70" width="60" height="42" rx="2" />
              <Label x={306} y={126} text="every monitor" />
            </g>
            <g className="kk-y kk-y-capture">
              <rect className="kk-art-accent kk-y-flash" x="100" y="78" width="120" height="76" />
              <g className="kk-y-pop">
                <rect
                  className="kk-art-face kk-art-lit"
                  x="178"
                  y="36"
                  width="80"
                  height="14"
                  rx="3"
                />
                <Label x={218} y={46.3} text="copied, saved" />
              </g>
            </g>
            <g className="kk-y kk-y-monitor">
              <rect
                className="kk-art-accent kk-y-flash"
                x="28"
                y="30"
                width="236"
                height="150"
                rx="2"
              />
              <Label x={146} y={194} text="the monitor under the pointer" />
            </g>
            <g className="kk-y kk-y-window">
              <rect
                className="kk-art-accent kk-y-alt-a"
                x="44"
                y="48"
                width="90"
                height="60"
                rx="2"
              />
              <rect
                className="kk-art-accent kk-y-alt-b"
                x="110"
                y="70"
                width="120"
                height="70"
                rx="2"
              />
              <Label x={146} y={194} text="w cycles, enter takes one" />
            </g>
            <g className="kk-y kk-y-repeat">
              <rect
                className="kk-art-dash kk-art-accent kk-y-flash"
                x="100"
                y="78"
                width="120"
                height="76"
              />
              <Label x={160} y={194} text="the last region, no overlay" />
            </g>
            <g className="kk-y kk-y-nudge">
              <g className="kk-y-shake">
                <rect className="kk-art-accent" x="100" y="78" width="120" height="76" />
              </g>
              <Chevron x={160} y={70} turn={0} />
              <Chevron x={228} y={116} turn={90} />
              <Chevron x={160} y={162} turn={180} />
              <Chevron x={92} y={116} turn={270} />
            </g>
            <g className="kk-y kk-y-slow">
              <g className="kk-y-creep">
                <Cursor x={214} y={148} />
              </g>
              <Loupe x={252} y={176} r={14} />
              <Label x={252} y={204} text="one pixel at a time" />
            </g>
            <g className="kk-y kk-y-drawfirst">
              <path
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                d="M56 150 C70 120 84 160 98 134 S122 104 136 130"
              />
              <rect
                className="kk-art-dash kk-art-accent kk-y-late"
                x="48"
                y="112"
                width="100"
                height="52"
              />
            </g>
            <g className="kk-y kk-y-mode">
              <rect
                className="kk-art-accent kk-y-cycle4"
                x="112"
                y="162"
                width="22"
                height="8"
                rx="4"
              />
            </g>
            <g className="kk-y kk-y-loupe">
              <Loupe x={252} y={176} r={16} />
            </g>
            <g className="kk-y kk-y-colour">
              <Loupe x={252} y={176} r={14} />
              <rect className="kk-art-fill" x="286" y="150" width="10" height="10" />
              <Label x={300} y={158.3} text="#fe5101" start />
              <Label x={300} y={169.3} text="copied" start />
            </g>
            <g className="kk-y kk-y-cancel">
              <rect className="kk-art-face kk-y-cover" x="98" y="76" width="124" height="80" />
              <Label x={146} y={194} text="nothing saved" />
            </g>

            <g className="kk-y kk-y-select">
              <rect className="kk-art-lit" x="112" y="90" width="40" height="28" />
              <Handles x={112} y={90} w={40} h={28} />
              <line className="kk-art-fine" x1="132" y1="90" x2="132" y2="82" />
              <circle className="kk-art-fill" cx="132" cy="80" r="2" />
            </g>
            <g className="kk-y kk-y-box">
              <rect
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                x="112"
                y="90"
                width="40"
                height="28"
              />
            </g>
            <g className="kk-y kk-y-ellipse">
              <ellipse
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                cx="180"
                cy="104"
                rx="22"
                ry="14"
              />
            </g>
            <g className="kk-y kk-y-arrow">
              <path
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                d="M112 140 L168 100 M158 100 L168 100 L166 110"
              />
            </g>
            <g className="kk-y kk-y-line">
              <line
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                x1="110"
                y1="100"
                x2="210"
                y2="146"
              />
            </g>
            <g className="kk-y kk-y-pen">
              <path
                className="kk-art-accent kk-y-stroke"
                pathLength={1}
                d="M108 130 C120 110 130 150 142 128 S160 112 172 134 S196 118 210 134"
              />
            </g>
            <g className="kk-y kk-y-marker">
              <line
                className="kk-art-accent kk-y-stroke kk-y-thick"
                pathLength={1}
                x1="112"
                y1="112"
                x2="190"
                y2="112"
              />
            </g>
            <g className="kk-y kk-y-number">
              <g className="kk-y-pop">
                <circle className="kk-art-face kk-art-accent" cx="124" cy="96" r="6.5" />
                <text
                  className="kk-art-label kk-art-label-lit"
                  x="124"
                  y="98.3"
                  textAnchor="middle"
                >
                  1
                </text>
              </g>
              <g className="kk-y-pop kk-y-second">
                <circle className="kk-art-face kk-art-accent" cx="196" cy="140" r="6.5" />
                <text
                  className="kk-art-label kk-art-label-lit"
                  x="196"
                  y="142.3"
                  textAnchor="middle"
                >
                  2
                </text>
              </g>
            </g>
            <g className="kk-y kk-y-text">
              <Label x={132} y={147.3} text="label" lit />
              <line className="kk-art-accent kk-y-caret" x1="146" y1="141" x2="146" y2="149" />
            </g>
            <g className="kk-y kk-y-check">
              <g className="kk-y-pop">
                <circle className="kk-art-face kk-art-accent" cx="160" cy="116" r="12" />
                <path className="kk-art-accent" d="M153 116 L158 121 L168 110" />
              </g>
            </g>
            <g className="kk-y kk-y-cross">
              <g className="kk-y-pop">
                <circle className="kk-art-face kk-art-accent" cx="160" cy="116" r="12" />
                <path className="kk-art-accent" d="M154 110 L166 122 M166 110 L154 122" />
              </g>
            </g>
            <g className="kk-y kk-y-emoji">
              <g className="kk-y-pop">
                <circle className="kk-art-face kk-art-accent" cx="160" cy="116" r="12" />
                <circle className="kk-art-accent" cx="155.5" cy="113" r="1.2" />
                <circle className="kk-art-accent" cx="164.5" cy="113" r="1.2" />
                <path className="kk-art-accent" d="M154 119 A7 7 0 0 0 166 119" />
              </g>
              <Label x={160} y={194} text=":) and <3 work in the picker" />
            </g>
            <g className="kk-y kk-y-pixelate">
              <rect
                className="kk-art-accent kk-art-hatch kk-y-grow"
                x="112"
                y="108"
                width="72"
                height="8"
              />
            </g>
            <g className="kk-y kk-y-crop">
              <path className="kk-art-accent kk-y-crop-tl" d="M100 90 V78 H112" />
              <path className="kk-art-accent kk-y-crop-tr" d="M208 78 H220 V90" />
              <path className="kk-art-accent kk-y-crop-br" d="M220 142 V154 H208" />
              <path className="kk-art-accent kk-y-crop-bl" d="M112 154 H100 V142" />
            </g>
            <g className="kk-y kk-y-swatch">
              <circle className="kk-art-accent kk-y-cycle7" cx="112" cy="65" r="4" />
            </g>
            <g className="kk-y kk-y-undo">
              <rect
                className="kk-art-accent kk-y-undo-shape"
                x="112"
                y="90"
                width="40"
                height="28"
              />
              <Label x={132} y={132} text="undone" />
            </g>
          </g>
        </>
      )}
    </Art>
  );
}

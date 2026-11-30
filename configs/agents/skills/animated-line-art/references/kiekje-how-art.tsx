import { useState } from "react";

import type { StepId } from "@/kiekje/content";

import {
  Aperture,
  Art,
  Backdrop,
  Clip,
  Cursor,
  Dim,
  Doc,
  Handles,
  Hot,
  Label,
  Lead,
  Loupe,
  On,
  Screen,
  Shadow,
  Tiles,
  Win,
  round,
  useFollow,
} from "./art";

type Props = {
  step: StepId;
  delay: number;
};

type Point = { x: number; y: number };

const BUS_TICKS = [150, 162, 174, 186, 198];
const PRINT_PATH = "M84 38 C118 38 118 70 150 70";
const TRAY_PATH = "M92 72 C120 72 120 72 150 72";
const CLI_PATH = "M100 105 C126 105 126 76 150 76";
const DESK = { x: 30, y: 24, w: 180, h: 100 };
const ANCHOR = { x: 80, y: 54 };
const MODES: [string, number, number, string][] = [
  ["shot", 49, 18, "screenshot, png"],
  ["video", 73, 23, "screen recording"],
  ["gif", 101, 15, "animated gif"],
  ["text", 121, 19, "copies the text in the region"],
];

function TriggerScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={166} y={96} rx={34} ry={4} />
        <line className="kk-art-fine" x1="140" y1="132" x2="210" y2="132" />
        {BUS_TICKS.map((x) => (
          <line key={x} className="kk-art-fine" x1={x} y1="130" x2={x} y2="134" />
        ))}
        <rect className="kk-art-dash kk-art-fine" x="140" y="54" width="70" height="44" rx="4" />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face kk-art-fine" x="14" y="26" width="22" height="24" rx="3" />
        <rect className="kk-art-face" x="40" y="26" width="44" height="24" rx="3" />
        <rect className="kk-art-fine" x="43" y="29" width="38" height="16" rx="2" />
        <line className="kk-art-fine" x1="18" y1="52" x2="80" y2="52" />
        <rect className="kk-art-face" x="30" y="66" width="62" height="13" rx="2" />
        <circle className="kk-art-fine" cx="40" cy="72.5" r="1.3" />
        <circle className="kk-art-fine" cx="47" cy="72.5" r="1.3" />
        <circle className="kk-art-fine" cx="54" cy="72.5" r="1.3" />
        <Aperture x={82} y={72.5} r={3.6} />
        <rect className="kk-art-face" x="30" y="96" width="70" height="18" rx="2" />
        <path className="kk-art-dash kk-art-fine" d={PRINT_PATH} />
        <path className="kk-art-dash kk-art-fine" d={TRAY_PATH} />
        <path className="kk-art-dash kk-art-fine" d={CLI_PATH} />
        <rect className="kk-art-face" x="150" y="60" width="32" height="26" rx="3" />
        <Aperture x={166} y={73} r={5.5} />
        <line className="kk-art-fine" x1="166" y1="98" x2="166" y2="130" />
        <line className="kk-art-fine" x1="184" y1="64" x2="184" y2="82" />
      </g>
      <g className="kk-art-late">
        <Label x={62} y={41.5} text="Print" />
        <Label x={34} y={109.5} text="$ kiekje capture" start />
        <Lead x={210} y={60} tx={214} ty={44} text="one instance" end />
        <Label x={175} y={142} text="d-bus" />
        <Label x={120} y={128} text="second press ignored" end />
        <circle className="kk-art-fill kk-x-act kk-t-bead" cx="84" cy="38" r="2.4" />
        <circle className="kk-art-fill kk-x-act kk-t-again" cx="92" cy="72" r="2.4" />
        <line className="kk-art-accent kk-x-act kk-t-gate" x1="140" y1="60" x2="140" y2="84" />
        <rect
          className="kk-art-accent kk-x-act kk-t-flash"
          x="150"
          y="60"
          width="32"
          height="26"
          rx="3"
        />
        <On name="print" go="press">
          <rect className="kk-art-accent" x="40" y="26" width="44" height="24" rx="3" />
        </On>
        <On name="print" go="bead" path={PRINT_PATH}>
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="tray">
          <rect className="kk-art-accent" x="30" y="66" width="62" height="13" rx="2" />
        </On>
        <On name="tray" go="bead" path={TRAY_PATH}>
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="cli">
          <rect className="kk-art-accent" x="30" y="96" width="70" height="18" rx="2" />
        </On>
        <On name="cli" go="bead" path={CLI_PATH}>
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="print tray cli" go="flash" wait={820}>
          <rect className="kk-art-accent" x="150" y="60" width="32" height="26" rx="3" />
        </On>
        <On name="print" go="flash" wait={1500}>
          <line className="kk-art-accent" x1="140" y1="60" x2="140" y2="84" />
        </On>
        <On name="print">
          <Label x={120} y={16} text="a global shortcut, on every desktop" />
        </On>
        <On name="tray">
          <Label x={120} y={16} text="the tray menu, with a delay per mode" />
        </On>
        <On name="cli">
          <Label x={120} y={16} text="from a terminal or a script" />
        </On>
        <Hot name="print" x={40} y={26} w={44} h={24} />
        <Hot name="tray" x={30} y={66} w={62} h={13} />
        <Hot name="cli" x={30} y={96} w={70} h={18} />
      </g>
    </>
  );
}

function FreezeScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <line className="kk-art-fine" x1="20" y1="126" x2="220" y2="126" />
        <Shadow x={92} y={126} rx={54} ry={3} />
        <Shadow x={186} y={126} rx={30} ry={3} />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <Screen x={34} y={52} w={116} h={66} />
        <Win x={46} y={62} w={56} h={38} />
        <rect className="kk-art-face" x="92" y="72" width="34" height="22" rx="2" />
        <line className="kk-art-fine" x1="97" y1="78" x2="121" y2="78" />
        <line className="kk-art-fine" x1="97" y1="83" x2="115" y2="83" />
        <line className="kk-art-fine" x1="97" y1="88" x2="119" y2="88" />
        <rect className="kk-art-face kk-art-fine" x="108" y="100" width="32" height="8" rx="2" />
        <rect className="kk-art-fine" x="38" y="108" width="108" height="6" rx="1" />
        <circle className="kk-art-fine" cx="44" cy="111" r="1" />
        <circle className="kk-art-fine" cx="50" cy="111" r="1" />
        <circle className="kk-art-fine" cx="56" cy="111" r="1" />
        <Cursor x={72} y={84} />
        <Screen x={158} y={64} w={56} h={54} />
        <rect className="kk-art-fine" x="166" y="74" width="40" height="30" />
        <line className="kk-art-fine" x1="171" y1="82" x2="199" y2="82" />
        <line className="kk-art-fine" x1="171" y1="88" x2="191" y2="88" />
        <line className="kk-art-fine" x1="171" y1="94" x2="195" y2="94" />
      </g>
      <g className="kk-art-layer" data-depth="1.2">
        <g className="kk-z-lift">
          <rect className="kk-art-dash" x="42" y="30" width="178" height="74" />
          <path
            className="kk-art-lit"
            d="M42 40 V30 H52 M210 30 H220 V40 M220 94 V104 H210 M52 104 H42 V94"
          />
        </g>
      </g>
      <g className="kk-art-late">
        <Lead x={120} y={30} tx={118} ty={22} text="14:32:18.004, raw frame" />
        <Label x={124} y={107} text="tooltip" />
        <Label x={109} y={89.5} text="menu" start />
        <Label x={120} y={140} text="every monitor, menus and tooltips as they were" />
        <rect
          className="kk-art-accent kk-x-act kk-z-shutter"
          x="38"
          y="56"
          width="108"
          height="58"
        />
        <rect
          className="kk-art-accent kk-x-act kk-z-shutter"
          x="162"
          y="68"
          width="48"
          height="46"
        />
        <On name="screen1" go="flash">
          <rect className="kk-art-accent" x="38" y="56" width="108" height="58" />
        </On>
        <On name="screen1">
          <Label x={24} y={22} text="monitor 1, 2560 x 1440" start />
        </On>
        <On name="screen2" go="flash">
          <rect className="kk-art-accent" x="162" y="68" width="48" height="46" />
        </On>
        <On name="screen2">
          <Label x={24} y={22} text="monitor 2, 1920 x 1080" start />
        </On>
        <On name="menu">
          <rect className="kk-art-accent" x="92" y="72" width="34" height="22" rx="2" />
          <rect className="kk-art-accent" x="108" y="100" width="32" height="8" rx="2" />
          <Label x={24} y={22} text="open menus stay open" start />
        </On>
        <Hot name="screen2" x={158} y={64} w={56} h={54} />
        <Hot name="screen1" x={34} y={52} w={116} h={66} />
        <Hot name="menu" x={92} y={72} w={48} h={36} />
      </g>
    </>
  );
}

function within(point: DOMPoint) {
  return (
    point.x >= DESK.x &&
    point.x <= DESK.x + DESK.w &&
    point.y >= DESK.y &&
    point.y <= DESK.y + DESK.h
  );
}

function LiveSelection({ at }: { at: Point }) {
  const x0 = Math.min(ANCHOR.x, at.x);
  const y0 = Math.min(ANCHOR.y, at.y);
  const w = round(Math.abs(at.x - ANCHOR.x));
  const h = round(Math.abs(at.y - ANCHOR.y));
  const lx = Math.min(at.x + 26, 216);
  const ly = Math.min(Math.max(at.y + 18, 40), 118);
  const left = lx > 180;
  return (
    <>
      <line
        className="kk-art-dash kk-art-fine"
        x1={DESK.x}
        y1={at.y}
        x2={DESK.x + DESK.w}
        y2={at.y}
      />
      <line
        className="kk-art-dash kk-art-fine"
        x1={at.x}
        y1={DESK.y}
        x2={at.x}
        y2={DESK.y + DESK.h}
      />
      <rect className="kk-art-lit" x={x0} y={y0} width={w} height={h} />
      <Handles x={x0} y={y0} w={w} h={h} />
      <Dim x1={x0} y1={y0 - 8} x2={x0 + w} y2={y0 - 8} text={String(Math.round(w * 8))} />
      <Dim x1={x0 - 8} y1={y0} x2={x0 - 8} y2={y0 + h} text={String(Math.round(h * 8))} />
      <Loupe x={lx} y={ly} r={11} />
      <Label x={left ? lx - 17 : lx + 17} y={ly + 2.4} text="#fe5101" end={left} start={!left} />
    </>
  );
}

function SelectScene() {
  const [at, setAt] = useState<Point | null>(null);
  const live = useFollow((point) => {
    setAt(point && within(point) ? { x: round(point.x), y: round(point.y) } : null);
  });

  return (
    <>
      <g className="kk-art-layer" data-depth="0.6">
        <rect className="kk-art-dash" x="30" y="24" width="180" height="100" />
        <Win x={42} y={36} w={62} h={42} />
        <Win x={128} y={62} w={70} h={52} />
        <rect className="kk-art-face kk-art-fine" x="48" y="110" width="92" height="9" rx="4.5" />
      </g>
      <g className="kk-art-layer" data-depth="1.2">
        <g className="kk-s-grow kk-x-loop">
          <rect x="80" y="54" width="72" height="44" />
          <line className="kk-art-fine" x1="90" y1="66" x2="140" y2="66" />
          <line className="kk-art-fine" x1="90" y1="74" x2="128" y2="74" />
          <line className="kk-art-fine" x1="90" y1="82" x2="144" y2="82" />
        </g>
        <g className="kk-x-loop">
          <Loupe x={172} y={110} r={11} />
        </g>
      </g>
      <g className="kk-art-late">
        <g className="kk-s-pop kk-x-loop">
          <Handles x={80} y={54} w={72} h={44} />
          <Dim x1={80} y1={46} x2={152} y2={46} text="576" />
          <Dim x1={72} y1={54} x2={72} y2={98} text="352" />
          <Lead x={183} y={110} tx={206} ty={134} text="#fe5101" end />
        </g>
        <Label x={94} y={116.3} text="shot  video  gif  text" />
        <g className="kk-x-act kk-s-cursor">
          <Cursor x={0} y={0} />
        </g>
        <Label x={120} y={142} text="f monitor, w window, enter keeps it" />
        <g ref={live}>
          <On name="select">{at && <LiveSelection at={at} />}</On>
        </g>
        <On name="select">
          <Label x={120} y={16} text="drag from the anchor, sizes are real pixels" />
        </On>
        {MODES.map(([name, x, w, caption]) => (
          <On key={name} name={name}>
            <rect className="kk-art-accent" x={x} y={110.5} width={w} height={8} rx="4" />
            <Label x={120} y={16} text={`g cycles the mode: ${caption}`} />
          </On>
        ))}
        <Hot name="select" x={DESK.x} y={DESK.y} w={DESK.w} h={DESK.h} />
        {MODES.map(([name, x, w]) => (
          <Hot key={name} name={name} x={x - 1} y={109} w={w + 2} h={11} />
        ))}
      </g>
    </>
  );
}

function KeepScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={120} y={104} rx={86} ry={4} />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face" x="106" y="14" width="28" height="18" rx="3" />
        <Aperture x={120} y={23} r={4.2} />
        <path className="kk-art-dash kk-art-fine" d="M120 32 V40 H59 V50" />
        <path className="kk-art-dash kk-art-fine" d="M120 40 V50" />
        <path className="kk-art-dash kk-art-fine" d="M120 40 H176 V54" />
        <Clip x={42} y={52} w={34} h={46} />
        <Doc x={102} y={50} w={36} h={48} />
        <rect className="kk-art-fine" x="106" y="55" width="15" height="7" rx="1.5" />
        <Tiles x={160} y={60} />
        <rect className="kk-art-fine" x="160" y="82" width="31" height="6" rx="1" />
      </g>
      <g className="kk-art-late">
        <Label x={141} y={27.5} text="encoded once" start />
        <Label x={113.5} y={60.8} text="png" />
        <Label x={120} y={118} text="region-2026-11-08.png" />
        <Label x={120} y={138} text="saved without overwriting anything" />
        <circle className="kk-art-fill kk-x-act kk-k-to kk-k-to-clip" cx="120" cy="32" r="2.4" />
        <circle className="kk-art-fill kk-x-act kk-k-to kk-k-to-file" cx="120" cy="32" r="2.4" />
        <circle className="kk-art-fill kk-x-act kk-k-to kk-k-to-gal" cx="120" cy="32" r="2.4" />
        <rect
          className="kk-art-accent kk-x-act kk-k-lit"
          x="42"
          y="52"
          width="34"
          height="46"
          rx="3"
        />
        <path
          className="kk-art-accent kk-x-act kk-k-lit kk-k-lit-file"
          d="M102 50 H127.2 L138 60.8 V98 H102 Z"
        />
        <rect
          className="kk-art-accent kk-x-act kk-k-lit kk-k-lit-gal"
          x="158"
          y="58"
          width="35"
          height="24"
        />
        <On name="clip" go="bead" path="M120 32 V40 H59 V50">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="clip" go="flash" wait={760}>
          <rect className="kk-art-accent" x="42" y="52" width="34" height="46" rx="3" />
        </On>
        <On name="clip">
          <Label x={120} y={10} text="clipboard, paste anywhere" />
        </On>
        <On name="file" go="bead" path="M120 32 V50">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="file" go="flash" wait={760}>
          <path className="kk-art-accent" d="M102 50 H127.2 L138 60.8 V98 H102 Z" />
        </On>
        <On name="file">
          <Label x={120} y={10} text="file, a new name each time" />
        </On>
        <On name="gal" go="bead" path="M120 32 V40 H176 V54">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="gal" go="flash" wait={760}>
          <rect className="kk-art-accent" x="158" y="58" width="35" height="24" />
        </On>
        <On name="gal">
          <Label x={120} y={10} text="gallery, indexed and searchable" />
        </On>
        <Hot name="clip" x={42} y={48} w={34} h={50} />
        <Hot name="file" x={102} y={50} w={36} h={48} />
        <Hot name="gal" x={158} y={58} w={36} h={32} />
      </g>
    </>
  );
}

const SCENES: Record<StepId, () => React.JSX.Element> = {
  trigger: TriggerScene,
  freeze: FreezeScene,
  select: SelectScene,
  keep: KeepScene,
};

export function HowArt({ step, delay }: Props) {
  const Scene = SCENES[step];
  return (
    <Art width={240} height={150} className="kk-art-how" delay={delay} ink={false} float={false}>
      {(id) => (
        <>
          <Backdrop id={id} w={240} h={150} glow={[120, 76, 104, 62]} />
          <Scene />
        </>
      )}
    </Art>
  );
}

import {
  Art,
  Backdrop,
  Cursor,
  Dim,
  Handles,
  Hot,
  Label,
  Loupe,
  On,
  Screen,
  Shadow,
  Win,
} from "./art";

export type FeatureScene = "capture" | "editor" | "gallery";

type Props = {
  name: FeatureScene;
  delay: number;
};

const THUMBS: [number, number][] = [
  [84, 70],
  [126, 70],
  [168, 70],
  [84, 102],
  [126, 102],
  [168, 102],
];
const TOOLS: [string, number, string][] = [
  ["box", 48, "r, box"],
  ["ellipse", 58, "e, ellipse"],
  ["arrow", 68, "a, arrow"],
  ["line", 78, "l, line"],
  ["pen", 88, "p, pen"],
  ["marker", 98, "m, marker"],
  ["number", 108, "n, numbered step"],
  ["text", 118, "t, text"],
  ["blur", 128, "x, pixelate"],
];
const COLOURS = [150, 157, 164, 171, 178, 185, 192];
const SIDEBAR = ["all", "region", "window", "recording"];
const CHIPS: [string, number, number][] = [
  ["any", 84, 22],
  ["png", 110, 22],
  ["edited", 136, 30],
];
const MODES: [string, number, number, string][] = [
  ["shot", 60, 19, "screenshot"],
  ["video", 85, 23, "recording"],
  ["gif", 113, 15, "gif"],
  ["text", 133, 19, "text, read on your machine"],
];
const COUNT = ["5", "4", "3", "2", "1"];

function CaptureScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <line className="kk-art-fine" x1="20" y1="134" x2="220" y2="134" />
        <Shadow x={106} y={134} rx={72} ry={3} />
      </g>
      <g className="kk-art-layer" data-depth="0.8">
        <Screen x={30} y={28} w={152} h={98} />
        <Win x={44} y={42} w={62} h={42} />
        <Win x={92} y={56} w={72} h={48} />
        <rect className="kk-art-face" x="160" y="30" width="52" height="30" rx="3" />
        <line className="kk-art-fine" x1="166" y1="38" x2="206" y2="38" />
        <line className="kk-art-fine" x1="166" y1="46" x2="196" y2="46" />
        <line className="kk-art-fine" x1="166" y1="54" x2="202" y2="54" />
        <rect className="kk-art-face" x="186" y="76" width="32" height="40" rx="2" />
        <rect className="kk-art-fine" x="190" y="80" width="24" height="32" />
        <line className="kk-art-fine" x1="194" y1="88" x2="210" y2="88" />
        <line className="kk-art-fine" x1="194" y1="94" x2="206" y2="94" />
      </g>
      <g className="kk-art-layer" data-depth="1.1">
        <rect x="102" y="70" width="52" height="30" />
        <rect className="kk-art-face kk-art-fine" x="56" y="108" width="100" height="11" rx="5.5" />
        <Loupe x={176} y={116} r={9} />
        <g className="kk-art-late">
          <Handles x={102} y={70} w={52} h={30} />
          <Dim x1={102} y1={64} x2={154} y2={64} text="640" />
          <rect
            className="kk-art-accent kk-f-mode kk-x-loop"
            x="58"
            y="110"
            width="22"
            height="7"
            rx="3.5"
          />
          <Label x={106} y={116.2} text="shot  video  gif  text" />
          <Label x={186} y={26} text="tray, a delay per mode" />
          <Label x={202} y={124} text="2nd" />
          <Label x={106} y={146} text="every monitor, one frame" />
          {MODES.map(([name, x, w, caption]) => (
            <On key={name} name={name}>
              <rect className="kk-art-accent" x={x} y={110} width={w} height={8} rx="4" />
              <Label x={120} y={14} text={`mode: ${caption}`} />
            </On>
          ))}
          <On name="win1" go="flash">
            <rect className="kk-art-accent" x="44" y="42" width="62" height="42" rx="2" />
          </On>
          <On name="win2" go="flash">
            <rect className="kk-art-accent" x="92" y="56" width="72" height="48" rx="2" />
          </On>
          <On name="win1 win2">
            <Label x={120} y={14} text="w cycles windows, enter takes this one" />
          </On>
          <On name="mon2" go="flash">
            <rect className="kk-art-accent" x="186" y="76" width="32" height="40" rx="2" />
          </On>
          <On name="mon2">
            <Label x={120} y={14} text="the second monitor, from the same frame" />
          </On>
          <On name="tray">
            {COUNT.map((digit, index) => (
              <text
                key={digit}
                className="kk-art-label kk-art-label-lit kk-go-slot"
                style={{ "--kk-i": index } as React.CSSProperties}
                x="208"
                y="48.6"
                textAnchor="end"
              >
                {digit}
              </text>
            ))}
            <Label x={120} y={14} text="delay 5 s, then one frame" />
          </On>
          <On name="tray" go="flash" wait={2500}>
            <rect className="kk-art-accent" x="102" y="70" width="52" height="30" />
          </On>
          <Hot name="win1" x={44} y={42} w={62} h={42} />
          <Hot name="win2" x={92} y={56} w={72} h={48} />
          <Hot name="mon2" x={186} y={76} w={32} h={40} />
          <Hot name="tray" x={160} y={30} w={52} h={30} />
          {MODES.map(([name, x, w]) => (
            <Hot key={name} name={name} x={x - 1} y={108} w={w + 2} h={11} />
          ))}
        </g>
      </g>
    </>
  );
}

function ToolShape({ name }: { name: string }) {
  switch (name) {
    case "box":
      return <rect className="kk-art-accent" pathLength={1} x="62" y="66" width="44" height="24" />;
    case "ellipse":
      return <ellipse className="kk-art-accent" pathLength={1} cx="84" cy="78" rx="22" ry="12" />;
    case "arrow":
      return (
        <path className="kk-art-accent" pathLength={1} d="M64 90 L104 66 M94 66 L104 66 L102 76" />
      );
    case "line":
      return <line className="kk-art-accent" pathLength={1} x1="62" y1="88" x2="106" y2="68" />;
    case "pen":
      return (
        <path
          className="kk-art-accent"
          pathLength={1}
          d="M62 84 C70 68 78 96 86 78 S100 66 106 84"
        />
      );
    case "marker":
      return (
        <line
          className="kk-art-accent kk-y-thick"
          pathLength={1}
          x1="64"
          y1="78"
          x2="104"
          y2="78"
        />
      );
    default:
      return null;
  }
}

function EditorScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.8">
        <rect className="kk-art-face" x="30" y="26" width="180" height="108" rx="3" />
        <rect className="kk-art-fine" x="40" y="34" width="98" height="12" rx="2" />
        {TOOLS.map(([name, x]) => (
          <circle key={name} className="kk-art-fine" cx={x} cy="40" r="1.4" />
        ))}
        {COLOURS.map((x) => (
          <circle key={x} className="kk-art-fine" cx={x} cy="40" r="2.2" />
        ))}
        <rect className="kk-art-fine" x="40" y="118" width="44" height="9" rx="2" />
        <rect className="kk-art-fine" x="88" y="118" width="44" height="9" rx="2" />
        <line className="kk-art-fine" x1="56" y1="52" x2="200" y2="52" />
        <line className="kk-art-fine" x1="56" y1="104" x2="120" y2="104" />
      </g>
      <g className="kk-art-layer" data-depth="1.1">
        <rect className="kk-art-lit" x="56" y="60" width="56" height="36" />
        <path className="kk-art-lit" d="M64 112 Q110 118 156 108" />
        <path className="kk-art-lit" d="M148 104 L156 108 L150 114" />
        <circle className="kk-art-face kk-art-lit" cx="172" cy="68" r="6.5" />
        <rect className="kk-art-fine kk-art-hatch" x="124" y="72" width="60" height="12" />
        <rect className="kk-art-dash kk-art-fine" x="140" y="88" width="44" height="12" />
        <g className="kk-art-late">
          <circle className="kk-art-fill" cx="178" cy="40" r="2.2" />
          <Label x={62} y={124.8} text="copy" />
          <Label x={110} y={124.8} text="save" />
          <Label x={200} y={58} text="3 px, 100%" end />
          <Label x={162} y={97.3} text="label" lit />
          <text className="kk-art-label kk-art-label-lit" x="172" y="70.3" textAnchor="middle">
            1
          </text>
          <g className="kk-f-pop">
            <circle className="kk-art-face kk-art-accent" cx="48" cy="106" r="6.5" />
            <text className="kk-art-label kk-art-label-lit" x="48" y="108.3" textAnchor="middle">
              2
            </text>
          </g>
          <path className="kk-art-accent kk-x-act kk-f-stroke" d="M64 112 Q110 118 156 108" />
          <Label x={120} y={146} text="shapes stay editable until you save" />
          {TOOLS.map(([name, x, caption]) => (
            <On key={name} name={name}>
              <circle className="kk-art-accent" cx={x} cy="40" r="3.6" />
              <Label x={120} y={20} text={caption} />
            </On>
          ))}
          {TOOLS.slice(0, 6).map(([name]) => (
            <On key={name} name={name} go="draw">
              <ToolShape name={name} />
            </On>
          ))}
          <On name="number" go="pop">
            <circle className="kk-art-face kk-art-accent" cx="84" cy="78" r="6.5" />
            <text className="kk-art-label kk-art-label-lit" x="84" y="80.3" textAnchor="middle">
              3
            </text>
          </On>
          <On name="text">
            <Label x={82} y={80.3} text="label" lit />
            <line className="kk-art-accent kk-go-caret" x1="95" y1="74" x2="95" y2="82" />
          </On>
          <On name="blur" go="grow">
            <rect className="kk-art-accent kk-art-hatch" x="62" y="74" width="44" height="8" />
          </On>
          {COLOURS.map((x, index) => (
            <On key={x} name={`c${index}`}>
              <circle className="kk-art-accent" cx={x} cy="40" r="4" />
              <Label x={120} y={20} text={`colour ${index + 1}, press ${index + 1}`} />
            </On>
          ))}
          <On name="copy">
            <rect className="kk-art-accent" x="40" y="118" width="44" height="9" rx="2" />
          </On>
          <On name="copy" go="pop" wait={160}>
            <rect className="kk-art-face kk-art-lit" x="150" y="118" width="52" height="9" rx="2" />
            <Label x={176} y={124.6} text="copied" />
          </On>
          <On name="save">
            <rect className="kk-art-accent" x="88" y="118" width="44" height="9" rx="2" />
          </On>
          <On name="save" go="pop" wait={160}>
            <rect className="kk-art-face kk-art-lit" x="150" y="118" width="52" height="9" rx="2" />
            <Label x={176} y={124.6} text="saved" />
          </On>
          {TOOLS.map(([name, x]) => (
            <Hot key={name} name={name} x={x - 5} y={33} w={10} h={14} />
          ))}
          {COLOURS.map((x, index) => (
            <Hot key={x} name={`c${index}`} x={x - 3.5} y={33} w={7} h={14} />
          ))}
          <Hot name="copy" x={40} y={116} w={44} h={13} />
          <Hot name="save" x={88} y={116} w={44} h={13} />
        </g>
      </g>
    </>
  );
}

function GalleryScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.8">
        <rect className="kk-art-face" x="30" y="24" width="180" height="112" rx="3" />
        <line className="kk-art-fine" x1="76" y1="24" x2="76" y2="136" />
        <rect className="kk-art-fine" x="84" y="32" width="80" height="10" rx="2" />
        <rect className="kk-art-fine" x="172" y="32" width="14" height="10" rx="2" />
        <rect className="kk-art-fine" x="190" y="32" width="14" height="10" rx="2" />
        {CHIPS.map(([name, x, w]) => (
          <rect key={name} className="kk-art-fine" x={x} y="50" width={w} height="8" rx="4" />
        ))}
        <line className="kk-art-fine" x1="30" y1="124" x2="76" y2="124" />
        <line className="kk-art-fine" x1="206" y1="68" x2="206" y2="126" />
        <rect className="kk-art-fine" x="205" y="70" width="2" height="22" rx="1" />
      </g>
      <g className="kk-art-layer" data-depth="1.1">
        {THUMBS.map(([x, y], index) => (
          <g key={`${x}-${y}`}>
            <rect
              className={index === 4 ? "kk-art-dash kk-art-fine" : "kk-art-face kk-art-fine"}
              x={x}
              y={y}
              width="36"
              height="22"
            />
            {index !== 4 && (
              <path
                className="kk-art-fine"
                d={`M${x + 4} ${y + 18} L${x + 12} ${y + 9} L${x + 18} ${y + 15} L${x + 24} ${y + 7} L${x + 32} ${y + 18}`}
              />
            )}
            {index === 2 && <circle className="kk-art-fine" cx={x + 30} cy={y + 6} r="2.4" />}
          </g>
        ))}
        <g className="kk-art-late">
          {SIDEBAR.map((item, index) => (
            <Label key={item} x={36} y={40 + index * 11} text={item} start />
          ))}
          <Label x={36} y={132.3} text="settings" start />
          <Label x={88} y={39.3} text="search captures" start />
          {CHIPS.map(([name, x, w]) => (
            <Label key={name} x={x + w / 2} y={56.2} text={name} />
          ))}
          <rect
            className="kk-art-accent kk-f-pick kk-x-loop"
            x="124"
            y="68"
            width="40"
            height="26"
          />
          <Label x={144} y={116.3} text="missing" />
          <g className="kk-x-act kk-f-toast">
            <rect className="kk-art-face kk-art-lit" x="150" y="125" width="52" height="9" rx="2" />
            <Label x={176} y={131.6} text="copied" />
          </g>
          <g className="kk-x-act kk-f-cursor">
            <Cursor x={0} y={0} />
          </g>
          <Label x={120} y={150} text="search, filter, copy, pin, trash" />
          {SIDEBAR.map((item, index) => (
            <On key={item} name={`side${index}`}>
              <rect
                className="kk-art-accent"
                x="33"
                y={33 + index * 11}
                width="40"
                height="10"
                rx="2"
              />
              <Label
                x={120}
                y={16}
                text={`show ${item === "all" ? "everything" : `${item} captures`}`}
              />
            </On>
          ))}
          <On name="settings">
            <rect className="kk-art-accent" x="33" y="125" width="40" height="10" rx="2" />
            <Label x={120} y={16} text="shortcuts, folders, formats, updates" />
          </On>
          <On name="search">
            <rect
              className="kk-art-face"
              style={{ stroke: "none" }}
              x="85"
              y="33"
              width="78"
              height="8"
            />
            <Label x={88} y={39.3} text="last week" start lit />
            <line className="kk-art-accent kk-go-caret" x1="126" y1="34" x2="126" y2="40" />
            <Label x={120} y={16} text="search by name, date or kind" />
          </On>
          {CHIPS.map(([name, x, w]) => (
            <On key={name} name={`chip-${name}`}>
              <rect className="kk-art-accent" x={x} y="50" width={w} height="8" rx="4" />
              <Label x={120} y={16} text={`filter: ${name}`} />
            </On>
          ))}
          {THUMBS.map(([x, y], index) => (
            <On key={`${x}-${y}`} name={`t${index}`} go="flash">
              <rect className="kk-art-accent" x={x - 2} y={y - 2} width="40" height="26" />
            </On>
          ))}
          <On name="t0 t1 t2 t3 t5" go="pop" wait={300}>
            <rect className="kk-art-face kk-art-lit" x="150" y="125" width="52" height="9" rx="2" />
            <Label x={176} y={131.6} text="copied" />
          </On>
          <On name="t0 t1 t2 t3 t5">
            <Label x={120} y={16} text="click copies, right click pins or trashes" />
          </On>
          <On name="t4" go="pop" wait={300}>
            <rect className="kk-art-face kk-art-lit" x="106" y="125" width="98" height="9" rx="2" />
            <Label x={155} y={131.6} text="moved, thumbnail kept" />
          </On>
          <On name="t4">
            <Label x={120} y={16} text="the index survives a moved file" />
          </On>
          {SIDEBAR.map((item, index) => (
            <Hot key={item} name={`side${index}`} x={32} y={33 + index * 11} w={42} h={10} />
          ))}
          <Hot name="settings" x={32} y={125} w={42} h={10} />
          <Hot name="search" x={84} y={32} w={80} h={10} />
          {CHIPS.map(([name, x, w]) => (
            <Hot key={name} name={`chip-${name}`} x={x} y={49} w={w} h={10} />
          ))}
          {THUMBS.map(([x, y], index) => (
            <Hot key={`${x}-${y}`} name={`t${index}`} x={x} y={y} w={36} h={22} />
          ))}
        </g>
      </g>
    </>
  );
}

const SCENES: Record<FeatureScene, () => React.JSX.Element> = {
  capture: CaptureScene,
  editor: EditorScene,
  gallery: GalleryScene,
};

export function FeatureArt({ name, delay }: Props) {
  const Scene = SCENES[name];
  return (
    <Art width={240} height={160} className="kk-art-feature" delay={delay} ink={false}>
      {(id) => (
        <>
          <Backdrop id={id} w={240} h={160} glow={[120, 84, 104, 66]} />
          <Scene />
        </>
      )}
    </Art>
  );
}

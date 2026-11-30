import { Aperture, Art, Backdrop, Hot, Label, Lead, On, Screen, Shadow } from "./art";

export type DesktopScene = "kwin" | "copy" | "portal" | "probe";

type Props = {
  scene: DesktopScene;
  delay: number;
};

const BUS_TICKS = [96, 108, 120, 132, 144];
const PROBE_ROWS: [string, number, string][] = [
  ["kwin screenshot2", 56, "plasma 6, over d-bus"],
  ["ext-image-copy-capture", 78, "hyprland, sway and other wlroots compositors"],
  ["screenshot portal", 100, "gnome, and every flatpak"],
];

function Frame({ x, y }: { x: number; y: number }) {
  return (
    <>
      <rect className="kk-art-face kk-art-lit" x={x} y={y} width="22" height="14" rx="1.5" />
      <line className="kk-art-fine" x1={x + 4} y1={y + 5} x2={x + 16} y2={y + 5} />
      <line className="kk-art-fine" x1={x + 4} y1={y + 9} x2={x + 12} y2={y + 9} />
    </>
  );
}

function KwinScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={58} y={90} rx={34} ry={3} />
        <Shadow x={180} y={126} rx={36} ry={3} />
        <line className="kk-art-fine" x1="86" y1="56" x2="150" y2="56" />
        {BUS_TICKS.map((x) => (
          <line key={x} className="kk-art-fine" x1={x} y1="54" x2={x} y2="58" />
        ))}
        <path className="kk-art-dash kk-art-fine" d="M180 72 V92" />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face" x="30" y="36" width="56" height="50" rx="3" />
        <line className="kk-art-fine" x1="30" y1="46" x2="86" y2="46" />
        <circle className="kk-art-fine" cx="36" cy="41" r="1.2" />
        <circle className="kk-art-fine" cx="41" cy="41" r="1.2" />
        <rect className="kk-art-face" x="150" y="40" width="60" height="32" rx="3" />
        <rect className="kk-art-face" x="150" y="92" width="60" height="28" rx="3" />
        <Aperture x={166} y={106} r={5.5} />
      </g>
      <g className="kk-art-late">
        <Label x={36} y={56.5} text="your session" start />
        <Label x={36} y={68} text="wayland" start />
        <Label x={36} y={78} text="plasma 6" start />
        <Label x={118} y={50} text="d-bus" />
        <Label x={180} y={53.5} text="kwin" />
        <Label x={180} y={64} text="screenshot2" />
        <Label x={190} y={108.5} text="kiekje" />
        <Lead x={210} y={44} tx={214} ty={28} text="org.kde.KWin.ScreenShot2" end />
        <Label x={120} y={142} text="the raw frame of every screen, no dialog" />
        <circle className="kk-art-fill kk-x-act kk-w-req" cx="86" cy="56" r="2.4" />
        <rect
          className="kk-art-accent kk-x-act kk-w-flash"
          x="150"
          y="40"
          width="60"
          height="32"
          rx="3"
        />
        <g className="kk-x-act kk-w-frame">
          <Frame x={169} y={74} />
        </g>
        <rect
          className="kk-art-accent kk-x-act kk-w-got"
          x="150"
          y="92"
          width="60"
          height="28"
          rx="3"
        />
        <On name="session">
          <rect className="kk-art-accent" x="30" y="36" width="56" height="50" rx="3" />
          <Label x={120} y={16} text="plasma 6.7.5, lab tested in a vm" />
        </On>
        <On name="kwin">
          <rect className="kk-art-accent" x="150" y="40" width="60" height="32" rx="3" />
          <Label x={120} y={16} text="kwin answers over d-bus, no portal" />
        </On>
        <On name="kwin" go="bead" path="M86 56 H150">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="app">
          <rect className="kk-art-accent" x="150" y="92" width="60" height="28" rx="3" />
          <Label x={120} y={16} text="the overlay opens on that frame" />
        </On>
        <Hot name="session" x={30} y={36} w={56} h={50} />
        <Hot name="kwin" x={150} y={40} w={60} h={32} />
        <Hot name="app" x={150} y={92} w={60} h={28} />
      </g>
    </>
  );
}

function CopyScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={60} y={98} rx={36} ry={3} />
        <path className="kk-art-dash kk-art-fine" d="M92 60 H112" />
        <path className="kk-art-dash kk-art-fine" d="M190 53 C198 53 198 58 200 58" />
        <path className="kk-art-dash kk-art-fine" d="M92 72 C102 72 102 89 112 89" />
        <path className="kk-art-dash kk-art-fine" d="M190 89 C198 89 198 62 200 62" />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face" x="28" y="36" width="64" height="58" rx="3" />
        <line className="kk-art-fine" x1="28" y1="46" x2="92" y2="46" />
        <circle className="kk-art-fine" cx="34" cy="41" r="1.2" />
        <circle className="kk-art-fine" cx="39" cy="41" r="1.2" />
        <Screen x={38} y={54} w={44} h={26} />
        <rect className="kk-art-face kk-art-lit" x="112" y="42" width="78" height="24" rx="12" />
        <rect className="kk-art-face kk-art-dash" x="112" y="80" width="78" height="18" rx="9" />
        <rect className="kk-art-face" x="200" y="48" width="30" height="24" rx="3" />
        <Aperture x={215} y={60} r={5} />
      </g>
      <g className="kk-art-late">
        <Label x={60} y={107} text="hyprland, sway" />
        <Label x={151} y={52.5} text="ext-image-" />
        <Label x={151} y={61.5} text="copy-capture-v1" />
        <Label x={151} y={91.6} text="wlr-screencopy" />
        <Label x={151} y={113} text="fallback" />
        <Label x={215} y={82} text="kiekje" />
        <Label x={120} y={142} text="the compositor copies every output" />
        <circle className="kk-art-fill kk-x-act kk-c-a" cx="92" cy="60" r="2.4" />
        <rect
          className="kk-art-accent kk-x-act kk-c-flash"
          x="112"
          y="42"
          width="78"
          height="24"
          rx="12"
        />
        <path className="kk-art-accent kk-x-act kk-c-x" d="M181 46 L187 52 M187 46 L181 52" />
        <circle className="kk-art-fill kk-x-act kk-c-b" cx="92" cy="72" r="2.4" />
        <rect
          className="kk-art-accent kk-x-act kk-c-fb"
          x="112"
          y="80"
          width="78"
          height="18"
          rx="9"
        />
        <rect
          className="kk-art-accent kk-x-act kk-c-got"
          x="200"
          y="48"
          width="30"
          height="24"
          rx="3"
        />
        <On name="comp">
          <rect className="kk-art-accent" x="28" y="36" width="64" height="58" rx="3" />
          <Label x={120} y={16} text="hyprland 0.56, sway 1.9 and 1.12" />
        </On>
        <On name="ext">
          <rect className="kk-art-accent" x="112" y="42" width="78" height="24" rx="12" />
          <Label x={120} y={16} text="the wayland protocol, no d-bus in between" />
        </On>
        <On name="ext" go="bead" path="M92 60 H112">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <On name="fb">
          <rect
            className="kk-art-accent kk-art-dash"
            x="112"
            y="80"
            width="78"
            height="18"
            rx="9"
          />
          <Label x={120} y={16} text="older compositors, same picture" />
        </On>
        <On name="fb" go="bead" path="M92 72 C102 72 102 89 112 89">
          <circle className="kk-art-fill" r="2.4" />
        </On>
        <Hot name="comp" x={28} y={36} w={64} h={58} />
        <Hot name="ext" x={112} y={42} w={78} h={24} />
        <Hot name="fb" x={112} y={80} w={78} h={18} />
      </g>
    </>
  );
}

function PortalScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={61} y={96} rx={38} ry={3} />
        <Shadow x={140} y={90} rx={32} ry={3} />
        <Shadow x={210} y={90} rx={22} ry={3} />
        <rect className="kk-art-dash kk-art-fine" x="26" y="36" width="70" height="56" rx="4" />
        <path className="kk-art-dash kk-art-fine" d="M86 64 H110" />
        <path className="kk-art-dash kk-art-fine" d="M170 64 H190" />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face" x="36" y="50" width="50" height="28" rx="3" />
        <Aperture x={46} y={64} r={5} />
        <rect className="kk-art-face" x="110" y="44" width="60" height="40" rx="3" />
        <rect className="kk-art-face" x="190" y="44" width="40" height="40" rx="3" />
        <Screen x={197} y={52} w={26} h={18} />
      </g>
      <g className="kk-art-late">
        <Label x={32} y={46} text="flatpak" start />
        <Label x={70} y={66.3} text="kiekje" />
        <Label x={140} y={58} text="xdg-desktop" />
        <Label x={140} y={67} text="portal" />
        <Label x={140} y={78} text="screenshot v2" />
        <Label x={210} y={94} text="gnome" />
        <Lead x={170} y={48} tx={166} ty={28} text="screencast v5 for video" end />
        <Label x={120} y={142} text="the only way out of a sandbox" />
        <circle className="kk-art-fill kk-x-act kk-p-ask" cx="86" cy="64" r="2.4" />
        <g className="kk-x-act kk-p-dialog">
          <rect
            className="kk-art-face kk-art-accent"
            x="122"
            y="100"
            width="36"
            height="16"
            rx="2"
          />
          <Label x={140} y={108.4} text="share?" />
          <path className="kk-art-accent" d="M147 112 L149 114 L153 109" />
        </g>
        <circle className="kk-art-fill kk-x-act kk-p-go" cx="170" cy="64" r="2.4" />
        <rect
          className="kk-art-accent kk-x-act kk-p-shot"
          x="190"
          y="44"
          width="40"
          height="40"
          rx="3"
        />
        <g className="kk-x-act kk-p-frame">
          <Frame x={199} y={57} />
        </g>
        <rect
          className="kk-art-accent kk-x-act kk-p-got"
          x="36"
          y="50"
          width="50"
          height="28"
          rx="3"
        />
        <On name="box">
          <rect className="kk-art-accent kk-art-dash" x="26" y="36" width="70" height="56" rx="4" />
          <Label x={120} y={16} text="no direct access to the screen" />
        </On>
        <On name="portal">
          <rect className="kk-art-accent" x="110" y="44" width="60" height="40" rx="3" />
          <Label x={120} y={16} text="screenshot, screencast, globalshortcuts" />
        </On>
        <On name="portal" go="pop" wait={200}>
          <rect
            className="kk-art-face kk-art-accent"
            x="122"
            y="100"
            width="36"
            height="16"
            rx="2"
          />
          <Label x={140} y={108.4} text="share?" />
          <path className="kk-art-accent" d="M147 112 L149 114 L153 109" />
        </On>
        <On name="shell">
          <rect className="kk-art-accent" x="190" y="44" width="40" height="40" rx="3" />
          <Label x={120} y={16} text="gnome 50, no window capture yet" />
        </On>
        <Hot name="box" x={26} y={36} w={70} h={56} />
        <Hot name="portal" x={110} y={44} w={60} h={40} />
        <Hot name="shell" x={190} y={44} w={40} h={40} />
      </g>
    </>
  );
}

function ProbeScene() {
  return (
    <>
      <g className="kk-art-layer" data-depth="0.5">
        <Shadow x={120} y={132} rx={88} ry={3} />
      </g>
      <g className="kk-art-layer" data-depth="0.9">
        <rect className="kk-art-face" x="30" y="26" width="180" height="104" rx="3" />
        <line className="kk-art-fine" x1="30" y1="38" x2="210" y2="38" />
        <circle className="kk-art-fine" cx="36" cy="32" r="1.2" />
        <circle className="kk-art-fine" cx="41" cy="32" r="1.2" />
        {PROBE_ROWS.map(([name, y]) => (
          <rect
            key={name}
            className="kk-art-face kk-art-fine"
            x="52"
            y={y - 8}
            width="112"
            height="16"
            rx="8"
          />
        ))}
        <line className="kk-art-fine" x1="40" y1="48" x2="40" y2="108" />
        <line className="kk-art-fine" x1="38" y1="108" x2="42" y2="108" />
        {PROBE_ROWS.map(([name, y]) => (
          <circle key={name} className="kk-art-fine" cx="184" cy={y} r="5.5" />
        ))}
      </g>
      <g className="kk-art-late">
        <Label x={48} y={34.3} text="$ kiekje doctor" start />
        {PROBE_ROWS.map(([name, y]) => (
          <Label key={name} x={108} y={y + 2.4} text={name} />
        ))}
        <Label x={120} y={121.5} text="probed in this order" />
        <Label x={120} y={142} text="the first one that works is used" />
        <circle className="kk-art-fill kk-x-act kk-q-bead" cx="40" cy="48" r="2.4" />
        <path className="kk-art-accent kk-x-act kk-q-s1" d="M180.5 56 L183 58.5 L187.5 53.5" />
        <path className="kk-art-accent kk-x-act kk-q-s2" d="M181 75 L187 81 M187 75 L181 81" />
        <path className="kk-art-accent kk-x-act kk-q-s3" d="M180.5 100 L183 102.5 L187.5 97.5" />
        <rect
          className="kk-art-accent kk-x-act kk-q-pick"
          x="52"
          y="48"
          width="112"
          height="16"
          rx="8"
        />
        <g className="kk-x-act kk-q-pick">
          <Label x={120} y={121.5} text="used" lit />
        </g>
        {PROBE_ROWS.map(([name, y, caption], index) => (
          <On key={name} name={`row${index}`}>
            <rect className="kk-art-accent" x="52" y={y - 8} width="112" height="16" rx="8" />
            <Label x={120} y={16} text={caption} />
          </On>
        ))}
        <On name="prompt">
          <rect className="kk-art-accent" x="30" y="26" width="180" height="104" rx="3" />
          <Label x={120} y={16} text="prints the session, the backend and the portals" />
        </On>
        {PROBE_ROWS.map(([name, y], index) => (
          <Hot key={name} name={`row${index}`} x={52} y={y - 8} w={112} h={16} />
        ))}
        <Hot name="prompt" x={30} y={26} w={180} h={12} />
      </g>
    </>
  );
}

const SCENES: Record<DesktopScene, () => React.JSX.Element> = {
  kwin: KwinScene,
  copy: CopyScene,
  portal: PortalScene,
  probe: ProbeScene,
};

export function DesktopArt({ scene, delay }: Props) {
  const Scene = SCENES[scene];
  return (
    <Art
      width={240}
      height={150}
      className="kk-art-desktop"
      delay={delay}
      ink={false}
      float={false}
    >
      {(id) => (
        <>
          <Backdrop id={id} w={240} h={150} glow={[120, 76, 104, 62]} />
          <Scene />
        </>
      )}
    </Art>
  );
}

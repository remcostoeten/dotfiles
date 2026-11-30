import { Art, Backdrop, Clip, Doc, Handles, Label, Loupe, Screen, Tiles } from "./art";

const TRACK_Y = 176;
const STATIONS = [154, 390, 620, 850];

function Aperture({ x, y, r }: { x: number; y: number; r: number }) {
  return (
    <>
      <circle cx={x} cy={y} r={r} />
      <circle className="kk-art-fine" cx={x} cy={y} r={r * 0.38} />
    </>
  );
}

function Flash({ x, w }: { x: number; w: number }) {
  return (
    <rect
      className="kk-art-accent kk-x-act kk-w-flash"
      x={x - w / 2}
      y={TRACK_Y - 5}
      width={w}
      height="10"
      rx="5"
    />
  );
}

export function HowArt() {
  return (
    <Art width={960} height={240} className="kk-art-how">
      {(id) => (
        <>
          <Backdrop id={id} w={960} h={240} glow={[480, 120, 400, 100]} />
          <g className="kk-art-layer" data-depth="0.5">
            <line className="kk-art-dash kk-art-fine" x1="40" y1={TRACK_Y} x2="920" y2={TRACK_Y} />
            {STATIONS.map((x) => (
              <circle key={x} className="kk-art-face" cx={x} cy={TRACK_Y} r="4" />
            ))}
          </g>

          <g className="kk-art-layer" data-depth="0.9">
            <rect className="kk-art-face" x="62" y="44" width="44" height="24" rx="3" />
            <rect className="kk-art-fine" x="65" y="47" width="38" height="16" rx="2" />
            <rect className="kk-art-face" x="56" y="84" width="60" height="13" rx="2" />
            <circle className="kk-art-fine" cx="66" cy="90.5" r="1.3" />
            <circle className="kk-art-fine" cx="73" cy="90.5" r="1.3" />
            <Aperture x={104} y={90.5} r={3.6} />
            <rect className="kk-art-face" x="56" y="112" width="70" height="18" rx="2" />
            <path className="kk-art-dash kk-art-fine" d="M106 56 C128 56 128 100 140 100" />
            <path className="kk-art-dash kk-art-fine" d="M116 90 C128 90 128 100 140 100" />
            <path className="kk-art-dash kk-art-fine" d="M126 121 C134 121 134 104 140 104" />
            <rect className="kk-art-face" x="140" y="90" width="28" height="22" rx="3" />
            <Aperture x={154} y={101} r={5} />
            <line className="kk-art-fine" x1="154" y1="112" x2="154" y2={TRACK_Y - 4} />
          </g>

          <g className="kk-art-layer" data-depth="0.9">
            <Screen x={338} y={62} w={104} h={68} />
            <line className="kk-art-fine" x1="390" y1="137" x2="390" y2={TRACK_Y - 4} />
          </g>
          <g className="kk-art-layer" data-depth="1.2">
            <rect className="kk-art-dash" x="352" y="40" width="104" height="68" />
            <path
              className="kk-art-lit"
              d="M352 50 V40 H362 M446 40 H456 V50 M456 98 V108 H446 M362 108 H352 V98"
            />
          </g>

          <g className="kk-art-layer" data-depth="0.9">
            <rect className="kk-art-dash" x="560" y="48" width="120" height="78" />
            <line className="kk-art-fine" x1="620" y1="126" x2="620" y2={TRACK_Y - 4} />
          </g>
          <g className="kk-art-layer" data-depth="1.2">
            <rect x="586" y="68" width="60" height="38" />
            <Loupe x={664} y={112} r={9} />
          </g>

          <g className="kk-art-layer" data-depth="1">
            <Clip x={786} y={62} w={32} h={42} />
            <Doc x={834} y={60} w={32} h={44} />
            <Tiles x={882} y={68} />
            <path className="kk-art-dash kk-art-fine" d="M802 104 V140 H850 V 172" />
            <path className="kk-art-dash kk-art-fine" d="M850 104 V140" />
            <path className="kk-art-dash kk-art-fine" d="M898 92 V140 H850" />
          </g>

          <g className="kk-art-layer" data-depth="0.9">
            <g className="kk-art-late">
              <Label x={84} y={59.5} text="Print" />
              <Label x={60} y={125.5} text="$ kiekje capture" start />
              <Label x={154} y={128} text="one action" />
              <Label x={404} y={34} text="14:32:18.004" />
              <Label x={616} y={62} text="640 x 300" />
              <Label x={850} y={160} text="copied, saved, listed" />
              <Handles x={586} y={68} w={60} h={38} />
              <rect
                className="kk-art-accent kk-x-act kk-w-shutter"
                x="342"
                y="66"
                width="96"
                height="60"
              />
              <circle
                className="kk-art-fill kk-x-act kk-w-bead"
                cx={STATIONS[0]}
                cy={TRACK_Y}
                r="3"
              />
              {STATIONS.map((x, index) => (
                <g key={x} style={{ "--kk-i": String(index) } as React.CSSProperties}>
                  <Flash x={x} w={22} />
                </g>
              ))}
            </g>
          </g>
        </>
      )}
    </Art>
  );
}

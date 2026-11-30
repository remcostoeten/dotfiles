import { Art, Backdrop, Cloud, Doc, Label, Screen } from "./art";

const PACKETS: [number, number][] = [
  [-30, 0],
  [0, 900],
  [30, 1800],
];

function Mark({ x, y, n }: { x: number; y: number; n: number }) {
  return (
    <>
      <circle className="kk-art-face kk-art-lit" cx={x} cy={y} r="6.5" />
      <text className="kk-art-label kk-art-label-lit" x={x} y={y + 2.3} textAnchor="middle">
        {n}
      </text>
    </>
  );
}

function Gate({ y }: { y: number }) {
  return (
    <>
      <rect className="kk-art-face" x="452" y={y - 7} width="28" height="14" rx="7" />
      <circle className="kk-art-fine" cx="459" cy={y} r="4.5" />
    </>
  );
}

export function PrivacyArt() {
  return (
    <Art width={720} height={260} className="kk-art-privacy">
      {(id) => (
        <>
          <Backdrop id={id} w={720} h={260} glow={[240, 130, 230, 110]} />
          <g className="kk-art-layer" data-depth="0.5">
            <rect className="kk-art-dash" x="30" y="24" width="440" height="212" rx="4" />
            <path className="kk-art-dash kk-art-fine" d="M480 70 C512 70 518 56 548 56" />
            <path className="kk-art-dash kk-art-fine" d="M480 170 C512 170 518 176 548 176" />
          </g>
          <g className="kk-art-layer" data-depth="0.9">
            <Screen x={70} y={78} w={130} h={84} />
            <rect className="kk-art-fine" x="84" y="92" width="60" height="38" />
            <line className="kk-art-fine" x1="92" y1="102" x2="134" y2="102" />
            <line className="kk-art-fine" x1="92" y1="110" x2="126" y2="110" />
            <line className="kk-art-fine" x1="92" y1="118" x2="130" y2="118" />
            <path className="kk-art-dash kk-art-fine" d="M200 110 C222 110 222 76 244 76" />
            <path className="kk-art-dash kk-art-fine" d="M200 120 C230 120 230 152 258 152" />
          </g>
          <g className="kk-art-layer" data-depth="1.1">
            <rect className="kk-art-face" x="244" y="56" width="120" height="40" rx="3" />
            <Doc x={258} y={132} w={32} h={44} />
            <Doc x={300} y={132} w={32} h={44} />
            <Gate y={70} />
            <Gate y={170} />
          </g>
          <g className="kk-art-layer" data-depth="1.2">
            <Cloud x={548} y={36} />
            <rect className="kk-art-face" x="548" y="156" width="120" height="40" rx="3" />
            <line className="kk-art-fine" x1="556" y1="168" x2="580" y2="168" />
            <line className="kk-art-fine" x1="556" y1="176" x2="572" y2="176" />
            <line className="kk-art-fine" x1="556" y1="184" x2="576" y2="184" />
          </g>
          <g className="kk-art-layer" data-depth="1">
            <g className="kk-art-late">
              <Label x={40} y={228} text="this machine" start />
              <Label x={304} y={72} text="tesseract" />
              <Label x={304} y={84} text="eng, nld, local" />
              <Label x={295} y={192} text="~/Pictures/Kiekje" />
              <Label x={566} y={78} text="api.github.com" start />
              <Label x={566} y={90} text="off, at most once a day" start />
              <Label x={566} y={212} text="litterbox.catbox.moe" start />
              <Label x={566} y={224} text="off, only the file you pick" start />
              <Label x={208} y={44.3} text="0 requests sent" start />
              <Mark x={196} y={42} n={1} />
              <Mark x={492} y={50} n={2} />
              <Mark x={492} y={192} n={3} />
              <Mark x={380} y={76} n={4} />
              {PACKETS.map(([dx, delay]) => (
                <g
                  key={dx}
                  style={{ "--kk-dx": `${dx}px`, "--kk-wait": `${delay}ms` } as React.CSSProperties}
                >
                  <circle className="kk-art-fill kk-x-act kk-p-packet" cx="135" cy="92" r="2.4" />
                  <circle className="kk-art-accent kk-x-act kk-p-ripple" cx="135" cy="26" r="6" />
                </g>
              ))}
              <circle className="kk-art-fill kk-x-act kk-p-read" cx="200" cy="110" r="2.4" />
            </g>
          </g>
        </>
      )}
    </Art>
  );
}

import * as React from "react";
import { cn } from "@/lib/utils";

/**
 * Ling vector illustration set.
 * Flat corporate vector art, drawn inline as SVG (0 network requests, ~1–3 KB each),
 * animated with CSS only (float / draw / pop / blink) and muted by prefers-reduced-motion.
 */

const C = {
  ink: "#0b1736",
  ink2: "#344260",
  line: "#e4e9f2",
  lineStrong: "#cdd5e3",
  canvas: "#f4f6fb",
  white: "#ffffff",
  b50: "#eef3ff",
  b100: "#dde7ff",
  b200: "#bcd0ff",
  b300: "#8fb0ff",
  b500: "#3366ff",
  b600: "#2152eb",
  b700: "#1a41c4",
  b900: "#13286f",
  t100: "#c5f2e8",
  t400: "#2dd4bf",
  t500: "#14b8a6",
  i100: "#e3deff",
  i500: "#7559f5",
  w100: "#ffebc2",
  w400: "#fbbf24",
  w500: "#f59e0b",
  r300: "#fda4af",
};

type IllustrationProps = { className?: string; title?: string };

/** Origin helper so CSS transforms rotate/scale around each shape's own center. */
const box: React.CSSProperties = { transformBox: "fill-box", transformOrigin: "center" };
const delay = (ms: number): React.CSSProperties => ({ ...box, animationDelay: `${ms}ms` });

function Svg({
  className,
  title,
  viewBox,
  children,
}: IllustrationProps & { viewBox: string; children: React.ReactNode }) {
  return (
    <svg
      viewBox={viewBox}
      xmlns="http://www.w3.org/2000/svg"
      role={title ? "img" : undefined}
      aria-hidden={title ? undefined : true}
      className={cn("select-none", className)}
    >
      {title ? <title>{title}</title> : null}
      {children}
    </svg>
  );
}

function Sparkle({ x, y, s = 1, fill = C.w400, d = 0 }: { x: number; y: number; s?: number; fill?: string; d?: number }) {
  return (
    <path
      d="M0 -8 C1 -2 2 -1 8 0 C2 1 1 2 0 8 C-1 2 -2 1 -8 0 C-2 -1 -1 -2 0 -8 Z"
      transform={`translate(${x} ${y}) scale(${s})`}
      fill={fill}
      className="animate-blink"
      style={delay(d)}
    />
  );
}

/** Soft card with an offset "vector shadow" rect beneath it. */
function VCard({ x, y, w, h, r = 12, children }: { x: number; y: number; w: number; h: number; r?: number; children?: React.ReactNode }) {
  return (
    <g>
      <rect x={x + 3} y={y + 6} width={w} height={h} rx={r} fill={C.b900} opacity="0.1" />
      <rect x={x} y={y} width={w} height={h} rx={r} fill={C.white} stroke={C.line} />
      {children}
    </g>
  );
}

/* ------------------------------------------------------------------ */
/* Hero: phone storefront with floating analytics + payment cards      */
/* ------------------------------------------------------------------ */
export function HeroStoreIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 340 280" className={className} title={title}>
      {/* backdrop */}
      <circle cx="176" cy="146" r="112" fill={C.b100} opacity="0.55" />
      <circle cx="176" cy="146" r="128" fill="none" stroke={C.b200} strokeDasharray="3 9" className="animate-spin-slow" style={box} />
      <ellipse cx="176" cy="262" rx="92" ry="9" fill={C.b900} opacity="0.1" />

      {/* phone */}
      <g className="animate-float-slow" style={box}>
        <rect x="116" y="28" width="122" height="226" rx="22" fill={C.ink} />
        <rect x="123" y="36" width="108" height="210" rx="16" fill={C.white} />
        <rect x="123" y="36" width="108" height="46" rx="16" fill={C.b600} />
        <rect x="123" y="66" width="108" height="16" fill={C.b600} />
        <rect x="160" y="40" width="34" height="5" rx="2.5" fill={C.ink} opacity="0.9" />
        <circle cx="140" cy="62" r="9" fill={C.white} opacity="0.95" />
        <rect x="154" y="56" width="46" height="5" rx="2.5" fill={C.white} />
        <rect x="154" y="65" width="30" height="4" rx="2" fill={C.b200} />
        {/* product rows */}
        {[92, 130, 168].map((y, i) => (
          <g key={y} className="animate-fade-up" style={delay(200 + i * 160)}>
            <rect x="131" y={y} width="92" height="30" rx="8" fill={C.canvas} stroke={C.line} />
            <rect x="136" y={y + 5} width="20" height="20" rx="6" fill={[C.b100, C.i100, C.w100][i]} />
            <rect x="161" y={y + 8} width="44" height="4.5" rx="2.25" fill={C.ink2} />
            <rect x="161" y={y + 17} width="28" height="4" rx="2" fill={C.lineStrong} />
            <rect x="207" y={y + 15} width="10" height="7" rx="3.5" fill={[C.b600, C.i500, C.w500][i]} />
          </g>
        ))}
        <rect x="131" y="210" width="92" height="22" rx="11" fill={C.b600} />
        <rect x="160" y="219" width="34" height="4.5" rx="2.25" fill={C.white} />
      </g>

      {/* analytics card */}
      <g className="animate-float" style={delay(400)}>
        <VCard x={22} y={70} w={104} h={74}>
          <rect x="34" y="82" width="38" height="5" rx="2.5" fill={C.ink2} />
          <rect x="34" y="92" width="24" height="4" rx="2" fill={C.lineStrong} />
          <path d="M34 132 L52 118 L66 124 L84 104 L100 110 L114 92" fill="none" stroke={C.t500} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" strokeDasharray="120" className="animate-draw" style={{ ["--dash" as string]: 120 }} />
          <circle cx="114" cy="92" r="4" fill={C.t500} />
          <circle cx="114" cy="92" r="4" fill={C.t500} className="animate-pulse-ring" style={box} />
        </VCard>
      </g>

      {/* payment success card */}
      <g className="animate-float" style={delay(1200)}>
        <VCard x={214} y={168} w={108} h={56}>
          <circle cx="238" cy="196" r="13" fill={C.t100} />
          <path d="M232 196 l4.5 4.5 l8 -9" fill="none" stroke={C.t500} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
          <rect x="258" y="186" width="50" height="5" rx="2.5" fill={C.ink2} />
          <rect x="258" y="196" width="34" height="4" rx="2" fill={C.lineStrong} />
          <rect x="258" y="205" width="22" height="4" rx="2" fill={C.b300} />
        </VCard>
      </g>

      {/* shopping bag */}
      <g className="animate-float" style={delay(800)}>
        <path d="M262 52 h40 l-4 46 h-32 z" fill={C.w400} />
        <path d="M262 52 h40 l-2 10 h-36 z" fill={C.w500} />
        <path d="M273 58 v-8 a9 9 0 0 1 18 0 v8" fill="none" stroke={C.ink} strokeWidth="3" strokeLinecap="round" />
        <circle cx="282" cy="76" r="6" fill={C.white} opacity="0.8" />
      </g>

      {/* coins */}
      <g className="animate-float" style={delay(1600)}>
        <ellipse cx="60" cy="214" rx="16" ry="6" fill={C.w500} />
        <rect x="44" y="200" width="32" height="14" fill={C.w400} />
        <ellipse cx="60" cy="200" rx="16" ry="6" fill={C.w100} stroke={C.w500} strokeWidth="2" />
        <ellipse cx="88" cy="226" rx="12" ry="4.5" fill={C.w500} />
        <rect x="76" y="216" width="24" height="10" fill={C.w400} />
        <ellipse cx="88" cy="216" rx="12" ry="4.5" fill={C.w100} stroke={C.w500} strokeWidth="2" />
      </g>

      <Sparkle x={96} y={44} s={1.1} fill={C.i500} d={0} />
      <Sparkle x={250} y={128} s={0.8} fill={C.t400} d={900} />
      <Sparkle x={30} y={166} s={0.7} fill={C.w400} d={1700} />
      <Sparkle x={318} y={110} s={0.6} fill={C.b500} d={2300} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Empty state: open parcel box                                         */
/* ------------------------------------------------------------------ */
export function EmptyBoxIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 220 170" className={className} title={title}>
      <circle cx="110" cy="88" r="70" fill={C.b50} />
      <ellipse cx="110" cy="150" rx="64" ry="7" fill={C.b900} opacity="0.08" />
      <g className="animate-float-slow" style={box}>
        <path d="M58 82 L110 64 L162 82 L110 100 Z" fill={C.b200} />
        <path d="M58 82 L110 100 V146 L58 128 Z" fill={C.b500} />
        <path d="M162 82 L110 100 V146 L162 128 Z" fill={C.b600} />
        <path d="M58 82 L42 64 L94 46 L110 64 Z" fill={C.b300} />
        <path d="M162 82 L178 64 L126 46 L110 64 Z" fill={C.b300} />
        <path d="M120 112 l26 -9 v8 l-26 9 z" fill={C.white} opacity="0.55" />
      </g>
      <g className="animate-float" style={delay(500)}>
        <circle cx="110" cy="36" r="9" fill={C.w400} />
        <path d="M106 36 l3 3 l6 -6" fill="none" stroke={C.white} strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round" />
      </g>
      <Sparkle x={48} y={44} fill={C.i500} d={300} />
      <Sparkle x={176} y={36} s={0.8} fill={C.t400} d={1300} />
      <Sparkle x={186} y={112} s={0.6} fill={C.w400} d={2100} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Success: check badge with confetti                                  */
/* ------------------------------------------------------------------ */
export function SuccessIllustration({ className, title }: IllustrationProps) {
  const confetti: Array<[number, number, string, number]> = [
    [44, 48, C.w400, 0], [176, 40, C.i500, 120], [30, 112, C.t400, 240], [190, 118, C.b500, 360],
    [70, 22, C.r300, 480], [150, 148, C.w500, 600], [60, 150, C.i500, 720], [196, 76, C.t500, 840],
  ];
  return (
    <Svg viewBox="0 0 220 170" className={className} title={title}>
      <circle cx="110" cy="86" r="66" fill={C.t100} opacity="0.6" />
      <circle cx="110" cy="86" r="46" fill={C.t400} opacity="0.25" className="animate-pulse-ring" style={box} />
      <g className="animate-pop" style={box}>
        <circle cx="110" cy="86" r="42" fill={C.t500} />
        <circle cx="110" cy="86" r="42" fill="none" stroke={C.white} strokeOpacity="0.35" strokeWidth="6" />
        <path d="M92 87 l12 12 l24 -26" fill="none" stroke={C.white} strokeWidth="8" strokeLinecap="round" strokeLinejoin="round" strokeDasharray="70" className="animate-draw" style={{ ["--dash" as string]: 70, animationDelay: "250ms" }} />
      </g>
      {confetti.map(([x, y, f, d], i) =>
        i % 2 ? (
          <rect key={i} x={x} y={y} width="8" height="8" rx="2" fill={f} className="animate-pop" style={delay(d)} transform={`rotate(${i * 25} ${x + 4} ${y + 4})`} />
        ) : (
          <circle key={i} cx={x} cy={y} r="4.5" fill={f} className="animate-pop" style={delay(d)} />
        )
      )}
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Secure access: shield, lock, user card                              */
/* ------------------------------------------------------------------ */
export function SecureAccessIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 260 200" className={className} title={title}>
      <circle cx="130" cy="100" r="82" fill={C.b100} opacity="0.6" />
      <ellipse cx="130" cy="186" rx="70" ry="7" fill={C.b900} opacity="0.1" />
      <g className="animate-float" style={delay(600)}>
        <VCard x={20} y={56} w={92} h={60}>
          <circle cx="42" cy="78" r="10" fill={C.i100} />
          <circle cx="42" cy="75" r="4" fill={C.i500} />
          <path d="M35 85 a7 6 0 0 1 14 0" fill={C.i500} />
          <rect x="58" y="72" width="40" height="5" rx="2.5" fill={C.ink2} />
          <rect x="58" y="82" width="28" height="4" rx="2" fill={C.lineStrong} />
          <rect x="32" y="98" width="68" height="8" rx="4" fill={C.canvas} stroke={C.line} />
          <circle cx="40" cy="102" r="1.6" fill={C.ink2} />
          <circle cx="46" cy="102" r="1.6" fill={C.ink2} />
          <circle cx="52" cy="102" r="1.6" fill={C.ink2} />
          <circle cx="58" cy="102" r="1.6" fill={C.ink2} />
        </VCard>
      </g>
      <g className="animate-float-slow" style={box}>
        <path d="M130 28 L182 46 V92 C182 128 158 154 130 166 C102 154 78 128 78 92 V46 Z" fill={C.b600} />
        <path d="M130 28 L182 46 V92 C182 128 158 154 130 166 Z" fill={C.b700} />
        <path d="M130 44 L168 57 V92 C168 118 151 138 130 148 C109 138 92 118 92 92 V57 Z" fill={C.white} opacity="0.12" />
        <rect x="110" y="88" width="40" height="32" rx="7" fill={C.white} />
        <path d="M118 88 v-8 a12 12 0 0 1 24 0 v8" fill="none" stroke={C.white} strokeWidth="5" strokeLinecap="round" />
        <circle cx="130" cy="101" r="4.5" fill={C.b600} />
        <rect x="128" y="103" width="4" height="9" rx="2" fill={C.b600} />
      </g>
      <g className="animate-float" style={delay(1400)}>
        <VCard x={176} y={112} w={70} h={44}>
          <circle cx="194" cy="134" r="10" fill={C.t100} />
          <path d="M189 134 l3.5 3.5 l6.5 -7" fill="none" stroke={C.t500} strokeWidth="2.6" strokeLinecap="round" strokeLinejoin="round" />
          <rect x="210" y="128" width="26" height="4.5" rx="2.25" fill={C.ink2} />
          <rect x="210" y="137" width="18" height="4" rx="2" fill={C.lineStrong} />
        </VCard>
      </g>
      <Sparkle x={206} y={40} fill={C.w400} d={200} />
      <Sparkle x={54} y={150} s={0.8} fill={C.t400} d={1200} />
      <Sparkle x={232} y={84} s={0.6} fill={C.i500} d={2000} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Library: tablet reader + book stack                                 */
/* ------------------------------------------------------------------ */
export function LibraryIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 240 180" className={className} title={title}>
      <circle cx="120" cy="92" r="72" fill={C.i100} opacity="0.55" />
      <ellipse cx="120" cy="166" rx="78" ry="7" fill={C.b900} opacity="0.1" />
      {/* books */}
      <g>
        <rect x="30" y="140" width="84" height="18" rx="4" fill={C.b600} />
        <rect x="34" y="144" width="72" height="3" rx="1.5" fill={C.white} opacity="0.5" />
        <rect x="38" y="122" width="76" height="18" rx="4" fill={C.t500} />
        <rect x="42" y="126" width="62" height="3" rx="1.5" fill={C.white} opacity="0.5" />
        <rect x="26" y="104" width="80" height="18" rx="4" fill={C.w400} />
        <rect x="30" y="108" width="66" height="3" rx="1.5" fill={C.white} opacity="0.6" />
      </g>
      {/* tablet */}
      <g className="animate-float-slow" style={box}>
        <rect x="112" y="34" width="96" height="128" rx="14" fill={C.ink} transform="rotate(6 160 98)" />
        <g transform="rotate(6 160 98)">
          <rect x="119" y="42" width="82" height="112" rx="9" fill={C.white} />
          <rect x="128" y="54" width="50" height="6" rx="3" fill={C.ink2} />
          {[68, 77, 86, 95, 104, 113].map((y, i) => (
            <rect key={y} x="128" y={y} width={i % 3 === 2 ? 42 : 64} height="4" rx="2" fill={C.lineStrong} />
          ))}
          <rect x="128" y="126" width="64" height="5" rx="2.5" fill={C.canvas} />
          <rect x="128" y="126" width="40" height="5" rx="2.5" fill={C.i500} />
        </g>
      </g>
      {/* bookmark ribbon */}
      <g className="animate-float" style={delay(700)}>
        <path d="M200 20 h20 v34 l-10 -7 l-10 7 z" fill={C.i500} />
      </g>
      <Sparkle x={60} y={70} fill={C.i500} d={100} />
      <Sparkle x={222} y={120} s={0.7} fill={C.w400} d={1100} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Payment: card + QR + shield                                         */
/* ------------------------------------------------------------------ */
export function PaymentIllustration({ className, title }: IllustrationProps) {
  const qr = [
    [0, 0], [1, 0], [2, 0], [0, 1], [2, 1], [0, 2], [1, 2], [2, 2],
    [4, 0], [5, 1], [4, 2], [3, 3], [5, 3], [4, 4], [0, 4], [1, 5], [2, 4], [5, 5], [3, 5],
  ];
  return (
    <Svg viewBox="0 0 240 170" className={className} title={title}>
      <circle cx="120" cy="86" r="70" fill={C.b100} opacity="0.55" />
      <ellipse cx="120" cy="158" rx="70" ry="6" fill={C.b900} opacity="0.1" />
      <g className="animate-float-slow" style={box}>
        <rect x="40" y="50" width="120" height="78" rx="12" fill={C.b700} transform="rotate(-8 100 89)" />
        <g transform="rotate(-8 100 89)">
          <rect x="40" y="68" width="120" height="14" fill={C.ink} opacity="0.5" />
          <rect x="52" y="94" width="22" height="16" rx="3" fill={C.w400} />
          <rect x="84" y="98" width="56" height="5" rx="2.5" fill={C.white} opacity="0.7" />
          <rect x="84" y="108" width="34" height="4" rx="2" fill={C.white} opacity="0.4" />
        </g>
      </g>
      <g className="animate-float" style={delay(500)}>
        <VCard x={140} y={40} w={70} h={70}>
          {qr.map(([cx, cy], i) => (
            <rect key={i} x={150 + cx * 8.4} y={50 + cy * 8.4} width="7" height="7" rx="1.5" fill={C.ink} />
          ))}
        </VCard>
      </g>
      <g className="animate-pop" style={delay(300)}>
        <path d="M188 112 l18 6 v14 c0 11 -8 19 -18 23 c-10 -4 -18 -12 -18 -23 v-14 z" fill={C.t500} />
        <path d="M181 133 l5 5 l9 -10" fill="none" stroke={C.white} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
      </g>
      <Sparkle x={34} y={40} fill={C.w400} d={0} />
      <Sparkle x={224} y={30} s={0.7} fill={C.i500} d={1200} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Growth: bar chart + arrow (affiliate, analytics)                    */
/* ------------------------------------------------------------------ */
export function GrowthIllustration({ className, title }: IllustrationProps) {
  const bars: Array<[number, number, string]> = [[46, 40, C.b200], [76, 62, C.b300], [106, 84, C.b500], [136, 108, C.b600]];
  return (
    <Svg viewBox="0 0 220 170" className={className} title={title}>
      <circle cx="110" cy="86" r="70" fill={C.t100} opacity="0.5" />
      <rect x="36" y="146" width="148" height="4" rx="2" fill={C.lineStrong} />
      {bars.map(([x, h, f], i) => (
        <rect key={x} x={x} y={146 - h} width="22" height={h} rx="5" fill={f} className="animate-fade-up" style={delay(i * 140)} />
      ))}
      <path d="M40 112 L80 86 L110 96 L168 44" fill="none" stroke={C.t500} strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" strokeDasharray="170" className="animate-draw" style={{ ["--dash" as string]: 170, animationDelay: "500ms" }} />
      <path d="M152 42 L170 42 L170 60" fill="none" stroke={C.t500} strokeWidth="4" strokeLinecap="round" strokeLinejoin="round" />
      <g className="animate-float" style={delay(800)}>
        <circle cx="184" cy="96" r="16" fill={C.w400} />
        <text x="184" y="101" textAnchor="middle" fontSize="15" fontWeight="800" fill={C.white} fontFamily="inherit">%</text>
      </g>
      <Sparkle x={40} y={44} fill={C.i500} d={300} />
      <Sparkle x={196} y={140} s={0.7} fill={C.b500} d={1500} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Calendar: booking & events                                          */
/* ------------------------------------------------------------------ */
export function CalendarIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 220 170" className={className} title={title}>
      <circle cx="110" cy="86" r="70" fill={C.w100} opacity="0.6" />
      <ellipse cx="110" cy="156" rx="64" ry="6" fill={C.b900} opacity="0.1" />
      <g className="animate-float-slow" style={box}>
        <rect x="52" y="40" width="116" height="106" rx="14" fill={C.white} stroke={C.line} />
        <rect x="52" y="40" width="116" height="30" rx="14" fill={C.b600} />
        <rect x="52" y="56" width="116" height="14" fill={C.b600} />
        <rect x="74" y="32" width="6" height="18" rx="3" fill={C.ink} />
        <rect x="140" y="32" width="6" height="18" rx="3" fill={C.ink} />
        {Array.from({ length: 12 }).map((_, i) => {
          const col = i % 4;
          const row = Math.floor(i / 4);
          const on = i === 6;
          return (
            <rect key={i} x={64 + col * 25} y={80 + row * 20} width="17" height="13" rx="4" fill={on ? C.w400 : C.canvas} stroke={on ? "none" : C.line} />
          );
        })}
      </g>
      <g className="animate-float" style={delay(600)}>
        <circle cx="170" cy="128" r="20" fill={C.t500} />
        <circle cx="170" cy="128" r="14" fill="none" stroke={C.white} strokeWidth="3" />
        <path d="M170 120 v8 l5 4" fill="none" stroke={C.white} strokeWidth="3" strokeLinecap="round" />
      </g>
      <Sparkle x={40} y={60} fill={C.i500} d={200} />
      <Sparkle x={186} y={50} s={0.7} fill={C.t400} d={1400} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Course: play board + cap                                            */
/* ------------------------------------------------------------------ */
export function CourseIllustration({ className, title }: IllustrationProps) {
  return (
    <Svg viewBox="0 0 220 170" className={className} title={title}>
      <circle cx="110" cy="86" r="70" fill={C.i100} opacity="0.6" />
      <ellipse cx="110" cy="156" rx="64" ry="6" fill={C.b900} opacity="0.1" />
      <g className="animate-float-slow" style={box}>
        <rect x="38" y="44" width="132" height="88" rx="12" fill={C.ink} />
        <rect x="44" y="50" width="120" height="70" rx="8" fill={C.b700} />
        <circle cx="104" cy="85" r="18" fill={C.white} opacity="0.95" />
        <path d="M99 76 l14 9 l-14 9 z" fill={C.b600} />
        <rect x="52" y="124" width="104" height="4" rx="2" fill={C.ink2} />
        <rect x="52" y="124" width="60" height="4" rx="2" fill={C.t400} />
        <rect x="96" y="132" width="16" height="14" fill={C.ink2} />
        <rect x="80" y="144" width="48" height="5" rx="2.5" fill={C.ink} />
      </g>
      <g className="animate-float" style={delay(700)}>
        <path d="M150 34 l30 -12 l30 12 l-30 12 z" fill={C.i500} />
        <path d="M162 39 v12 c0 5 36 5 36 0 v-12 l-18 7 z" fill={C.i500} opacity="0.85" />
        <path d="M206 36 v16" stroke={C.w400} strokeWidth="3" strokeLinecap="round" />
        <circle cx="206" cy="54" r="3.5" fill={C.w400} />
      </g>
      <Sparkle x={30} y={36} fill={C.w400} d={300} />
      <Sparkle x={190} y={120} s={0.7} fill={C.t400} d={1500} />
    </Svg>
  );
}

/* ------------------------------------------------------------------ */
/* Decorative vector backdrop for brand-colored heroes                 */
/* ------------------------------------------------------------------ */
export function VectorBackdrop({ className }: { className?: string }) {
  return (
    <svg viewBox="0 0 400 240" preserveAspectRatio="xMidYMid slice" aria-hidden className={cn("pointer-events-none", className)}>
      <circle cx="360" cy="20" r="90" fill="#ffffff" opacity="0.07" />
      <circle cx="360" cy="20" r="130" fill="none" stroke="#ffffff" strokeOpacity="0.12" strokeDasharray="2 8" className="animate-spin-slow" style={box} />
      <circle cx="30" cy="230" r="70" fill="#ffffff" opacity="0.06" />
      <path d="M0 180 C 80 150, 140 210, 220 180 S 340 150, 400 170" fill="none" stroke="#ffffff" strokeOpacity="0.15" strokeWidth="2" />
      <path d="M0 200 C 90 170, 150 230, 230 200 S 350 170, 400 190" fill="none" stroke="#ffffff" strokeOpacity="0.08" strokeWidth="2" />
    </svg>
  );
}

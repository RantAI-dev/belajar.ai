import { fill, stroke } from "./face";

export const MASCOT_ACCESSORIES = ["default", "glasses", "scarf", "headphones", "crown"] as const;
export type MascotAccessory = (typeof MASCOT_ACCESSORIES)[number];

/** Normalises a server accessory string into a known accessory id. */
export const asMascotAccessory = (value: string | undefined): MascotAccessory => {
  switch (value) {
    case "glasses":
    case "scarf":
    case "headphones":
    case "crown":
      return value;
    default:
      return "default";
  }
};

/**
 * Optional accessories drawn on top of the mascot body in its 200×200 viewBox.
 * Every colour comes from a theme token so light and dark themes stay consistent.
 */
export function MascotAccessoryLayer({ accessory }: { readonly accessory: MascotAccessory }) {
  switch (accessory) {
    case "glasses":
      return (
        <g>
          <circle
            cx="78"
            cy="116"
            r="15"
            style={{
              stroke: "var(--color-mascot-face)",
              fill: "var(--color-snow)",
              fillOpacity: 0.25,
            }}
            strokeWidth="3.5"
          />
          <circle
            cx="122"
            cy="116"
            r="15"
            style={{
              stroke: "var(--color-mascot-face)",
              fill: "var(--color-snow)",
              fillOpacity: 0.25,
            }}
            strokeWidth="3.5"
          />
          <path d="M93 116H107" style={stroke("mascot-face")} strokeWidth="3.5" />
          <path d="M58 113L63 115M137 115L142 113" style={stroke("mascot-face")} strokeWidth="3" />
        </g>
      );
    case "scarf":
      return (
        <g>
          <path d="M44 150Q100 172 156 150Q152 167 100 177Q48 167 44 150Z" style={fill("oops")} />
          <path
            d="M54 157Q100 173 146 157"
            style={stroke("sun")}
            strokeWidth="3.5"
            strokeLinecap="round"
          />
          <path d="M126 164L140 162L146 186L128 189Z" style={fill("oops")} />
          <path d="M130 181L144 179" style={stroke("sun")} strokeWidth="3" />
        </g>
      );
    case "headphones":
      return (
        <g>
          <path
            d="M36 112C36 48 164 48 164 112"
            style={stroke("sun")}
            strokeWidth="8"
            strokeLinecap="round"
          />
          <rect
            x="20"
            y="96"
            width="18"
            height="34"
            rx="9"
            style={{ fill: "var(--color-primary)", stroke: "var(--color-primary-edge)" }}
            strokeWidth="2.5"
          />
          <rect
            x="162"
            y="96"
            width="18"
            height="34"
            rx="9"
            style={{ fill: "var(--color-primary)", stroke: "var(--color-primary-edge)" }}
            strokeWidth="2.5"
          />
        </g>
      );
    case "crown":
      return (
        <g transform="translate(0 -6)">
          <path
            d="M70 58L79 28L100 44L121 28L130 58Z"
            style={{ fill: "var(--color-sun)", stroke: "var(--color-sun-edge)" }}
            strokeWidth="3"
            strokeLinejoin="round"
          />
          <circle cx="79" cy="26" r="4" style={fill("brand-pink")} />
          <circle cx="100" cy="40" r="4.5" style={fill("brand-teal")} />
          <circle cx="121" cy="26" r="4" style={fill("brand-pink")} />
        </g>
      );
    case "default":
      return null;
  }
}

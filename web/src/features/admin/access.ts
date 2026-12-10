// belajar-engine's tenants and API keys as the access page shows them. The server proxies the
// engine; nothing here is stored by this app.
import type { components } from "../../contracts/api.gen";

export type Tenant = components["schemas"]["TenantDto"];
export type EngineKey = components["schemas"]["EngineKeyDto"];
export type IssuedEngineKey = components["schemas"]["IssuedEngineKeyDto"];
export type Capability = components["schemas"]["EngineCapabilityDto"];

export const CAPABILITIES: readonly Capability[] = ["ask", "learn", "practice"];

/** The assistant a key calls, named as the app names it. */
export const CAPABILITY_LABEL: Readonly<Record<Capability, string>> = {
  ask: "Tanya",
  learn: "Belajar",
  practice: "Latihan",
};

export const isCapability = (value: string): value is Capability =>
  (CAPABILITIES as readonly string[]).includes(value);

/** The engine's own rule: lowercase letters, digits and hyphens, at most 64. */
export const SLUG = /^[a-z0-9-]{1,64}$/;

/** "SMP Negeri 1 Sleman" → "smp-negeri-1-sleman": a starting slug the admin may still edit. */
export const slugify = (name: string): string =>
  name
    .normalize("NFKD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64)
    .replace(/-+$/g, "");

/** How a stored key is recognised: its prefix, never the secret. */
export const keyPreview = (prefix: string): string => `bek_${prefix}…`;

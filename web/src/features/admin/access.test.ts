import { describe, expect, test } from "bun:test";
import { CAPABILITY_LABEL, isCapability, keyPreview, SLUG, slugify } from "./access";

describe("engine access", () => {
  test("a school name becomes a slug the engine accepts", () => {
    expect(slugify("SMP Negeri 1 Sleman")).toBe("smp-negeri-1-sleman");
    expect(slugify("  Sekolah Ü — Pusat!! ")).toBe("sekolah-u-pusat");
    expect(slugify("x".repeat(80))).toHaveLength(64);
    expect(SLUG.test(slugify("Mitra Belajar 2026"))).toBe(true);
    expect(SLUG.test("Sekolah A")).toBe(false);
  });

  test("capabilities read as the app's assistants; anything else is not one", () => {
    expect(CAPABILITY_LABEL.practice).toBe("Latihan");
    expect(isCapability("learn")).toBe(true);
    expect(isCapability("admin")).toBe(false);
  });

  test("a stored key shows only its prefix", () => {
    expect(keyPreview("abcdefgh")).toBe("bek_abcdefgh…");
  });
});

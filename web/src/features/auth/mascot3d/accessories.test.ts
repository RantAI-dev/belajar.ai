import { describe, expect, test } from "bun:test";
import { Group } from "three";
import type { MascotAccessory } from "../../../ui";
import { type AccessoryPaint, createAccessoryRig } from "./accessories";

const PAINT: AccessoryPaint = {
  frame: "#14183a",
  lens: "#ffffff",
  scarf: "#e8833a",
  sun: "#ffc83d",
  sunEdge: "#d9a21a",
  primary: "#2a62d8",
  primaryEdge: "#1a439e",
  gemPink: "#ff8fb1",
  gemTeal: "#38c4cf",
};

function setup(initial?: MascotAccessory) {
  const char = new Group();
  const head = new Group();
  const cap = new Group();
  char.add(head, cap);
  const rig = createAccessoryRig({
    char,
    head,
    cap,
    paint: PAINT,
    ...(initial === undefined ? {} : { initial }),
  });
  return { char, head, cap, rig };
}

describe("createAccessoryRig", () => {
  test("shows only the selected accessory and hides the mortarboard only for crown", () => {
    const { char, head, cap, rig } = setup();
    // head has 1 accessory child (glasses); char has head, cap, and 3 accessory children (scarf, headphones, crown).
    const glasses = head.children[0];
    const scarf = char.children[2];
    const headphones = char.children[3];
    const crown = char.children[4];
    expect(glasses).toBeDefined();
    expect(scarf).toBeDefined();
    expect(headphones).toBeDefined();
    expect(crown).toBeDefined();

    // Default keeps cap visible and hides every optional accessory.
    expect(cap.visible).toBe(true);
    expect(glasses?.visible).toBe(false);
    expect(scarf?.visible).toBe(false);
    expect(headphones?.visible).toBe(false);
    expect(crown?.visible).toBe(false);

    rig.apply("glasses");
    expect(cap.visible).toBe(true);
    expect(glasses?.visible).toBe(true);
    expect(scarf?.visible).toBe(false);
    expect(headphones?.visible).toBe(false);
    expect(crown?.visible).toBe(false);

    rig.apply("scarf");
    expect(cap.visible).toBe(true);
    expect(glasses?.visible).toBe(false);
    expect(scarf?.visible).toBe(true);
    expect(headphones?.visible).toBe(false);
    expect(crown?.visible).toBe(false);

    rig.apply("headphones");
    expect(cap.visible).toBe(true);
    expect(glasses?.visible).toBe(false);
    expect(scarf?.visible).toBe(false);
    expect(headphones?.visible).toBe(true);
    expect(crown?.visible).toBe(false);

    rig.apply("crown");
    expect(cap.visible).toBe(false);
    expect(glasses?.visible).toBe(false);
    expect(scarf?.visible).toBe(false);
    expect(headphones?.visible).toBe(false);
    expect(crown?.visible).toBe(true);

    // Switching back from crown restores the mortarboard.
    rig.apply("default");
    expect(cap.visible).toBe(true);
    expect(crown?.visible).toBe(false);
  });

  test("honors initial accessory and animates crown tilt plus scarf sway", () => {
    const { char, cap, rig } = setup("crown");
    const scarf = char.children[2];
    const crown = char.children[4];
    expect(cap.visible).toBe(false);
    expect(crown?.visible).toBe(true);
    expect(rig.hitables.length).toBeGreaterThan(0);

    rig.update(1, 0.25, 0.5);
    expect(crown?.rotation.z).toBeCloseTo(0.25);

    rig.apply("scarf");
    rig.update(1.2, 0.1, 0.6);
    const tail = scarf?.children[3];
    expect(tail?.rotation.z).not.toBe(0);
  });
});

// Procedural 3D wardrobe accessories for the mascot scene, built to match ui/mascot/accessories.tsx
// and using only theme tokens passed in from scene.ts. Loaded lazily alongside scene.ts.
import {
  BoxGeometry,
  CatmullRomCurve3,
  CircleGeometry,
  ConeGeometry,
  CylinderGeometry,
  DoubleSide,
  Group,
  Mesh,
  MeshStandardMaterial,
  type Object3D,
  SphereGeometry,
  TorusGeometry,
  TubeGeometry,
  Vector3,
} from "three";
import type { MascotAccessory } from "../../../ui";

export type AccessoryPaint = {
  readonly frame: string;
  readonly lens: string;
  readonly scarf: string;
  readonly sun: string;
  readonly sunEdge: string;
  readonly primary: string;
  readonly primaryEdge: string;
  readonly gemPink: string;
  readonly gemTeal: string;
};

export type AccessoryRig = {
  /** Applies the equipped wardrobe accessory (crown hides the mortarboard cap). */
  readonly apply: (accessory: MascotAccessory) => void;
  /** Animates dynamic accessory parts (crown tilt, gentle scarf tail sway). */
  readonly update: (t: number, capTiltZ: number, swayAngle: number) => void;
  /** Extra raycast hit targets (e.g. crown when it replaces the mortarboard). */
  readonly hitables: readonly Object3D[];
};

function buildGlasses(paint: AccessoryPaint): Group {
  const group = new Group();
  const frameMat = new MeshStandardMaterial({
    color: paint.frame,
    roughness: 0.35,
    metalness: 0.15,
  });
  const lensMat = new MeshStandardMaterial({
    color: paint.lens,
    transparent: true,
    opacity: 0.24,
    roughness: 0.12,
    metalness: 0.05,
    depthWrite: false,
    side: DoubleSide,
  });
  const rimGeo = new TorusGeometry(0.205, 0.028, 16, 36);
  const lensGeo = new CircleGeometry(0.196, 32);

  for (const side of [-1, 1] as const) {
    const eye = new Group();
    eye.position.set(side * 0.31, 0.055, 1.048);
    eye.rotation.y = side * 0.24;
    eye.add(new Mesh(rimGeo, frameMat), new Mesh(lensGeo, lensMat));
    group.add(eye);

    const curve = new CatmullRomCurve3([
      new Vector3(side * 0.505, 0.065, 0.992),
      new Vector3(side * 0.88, 0.075, 0.72),
      new Vector3(side * 1.045, 0.065, 0.22),
      new Vector3(side * 1.03, 0.01, -0.05),
    ]);
    group.add(new Mesh(new TubeGeometry(curve, 20, 0.022, 10, false), frameMat));
  }

  const bridge = new Mesh(new TorusGeometry(0.125, 0.024, 12, 20, Math.PI * 0.65), frameMat);
  bridge.position.set(0, 0.005, 1.097);
  bridge.rotation.z = Math.PI * 0.175;
  group.add(bridge);
  return group;
}

function buildScarf(paint: AccessoryPaint): { readonly group: Group; readonly tail: Group } {
  const group = new Group();
  const scarfMat = new MeshStandardMaterial({ color: paint.scarf, roughness: 0.78 });
  const stripeMat = new MeshStandardMaterial({ color: paint.sun, roughness: 0.72 });

  const wrap = new Mesh(new TorusGeometry(0.82, 0.135, 18, 48), scarfMat);
  wrap.rotation.x = Math.PI / 2;
  wrap.scale.set(1.03, 1.03, 0.85);
  wrap.position.set(0, -0.63, 0.02);
  group.add(wrap);

  const stripe = new Mesh(new TorusGeometry(0.955, 0.034, 12, 48), stripeMat);
  stripe.rotation.x = Math.PI / 2;
  stripe.position.set(0, -0.63, 0.02);
  group.add(stripe);

  const knot = new Mesh(new SphereGeometry(0.155, 20, 16), scarfMat);
  knot.scale.set(1.1, 0.85, 0.9);
  knot.position.set(0.48, -0.64, 0.8);
  group.add(knot);

  const tail = new Group();
  tail.position.set(0.5, -0.68, 0.82);
  const drape = new Mesh(new BoxGeometry(0.24, 0.44, 0.085), scarfMat);
  drape.position.set(0.05, -0.22, 0.02);
  drape.rotation.set(-0.14, 0, 0.16);
  const hem = new Mesh(new CylinderGeometry(0.042, 0.042, 0.24, 12), scarfMat);
  hem.rotation.z = Math.PI / 2 + 0.16;
  hem.position.set(0.085, -0.435, 0.05);
  const tailStripe = new Mesh(new BoxGeometry(0.248, 0.06, 0.095), stripeMat);
  tailStripe.position.set(0.068, -0.33, 0.036);
  tailStripe.rotation.set(-0.14, 0, 0.16);
  tail.add(drape, hem, tailStripe);
  group.add(tail);

  return { group, tail };
}

function buildHeadphones(paint: AccessoryPaint): Group {
  const group = new Group();
  const bandMat = new MeshStandardMaterial({
    color: paint.sun,
    roughness: 0.35,
    metalness: 0.1,
  });
  const cupMat = new MeshStandardMaterial({
    color: paint.primary,
    roughness: 0.35,
    metalness: 0.12,
  });
  const padMat = new MeshStandardMaterial({ color: paint.primaryEdge, roughness: 0.72 });

  // Arches cleanly across the forehead just below the mortarboard overhang.
  const arch = new CatmullRomCurve3([
    new Vector3(-1.05, 0.16, 0.06),
    new Vector3(-0.96, 0.62, 0.26),
    new Vector3(-0.56, 0.9, 0.54),
    new Vector3(0, 0.97, 0.64),
    new Vector3(0.56, 0.9, 0.54),
    new Vector3(0.96, 0.62, 0.26),
    new Vector3(1.05, 0.16, 0.06),
  ]);
  group.add(new Mesh(new TubeGeometry(arch, 40, 0.068, 16, false), bandMat));

  const padGeo = new TorusGeometry(0.2, 0.075, 16, 28);
  const cupGeo = new CylinderGeometry(0.23, 0.25, 0.15, 28);
  const domeGeo = new SphereGeometry(0.23, 24, 16);
  const badgeGeo = new CylinderGeometry(0.085, 0.085, 0.03, 20);

  for (const side of [-1, 1] as const) {
    const ear = new Group();
    ear.position.set(side * 1.06, 0.14, 0.06);

    const pad = new Mesh(padGeo, padMat);
    pad.rotation.y = Math.PI / 2;
    pad.position.x = -side * 0.06;

    const cup = new Mesh(cupGeo, cupMat);
    cup.rotation.z = side * (Math.PI / 2);
    cup.position.x = side * 0.03;

    const dome = new Mesh(domeGeo, cupMat);
    dome.scale.set(0.42, 1, 1);
    dome.position.x = side * 0.1;

    const badge = new Mesh(badgeGeo, bandMat);
    badge.rotation.z = Math.PI / 2;
    badge.position.x = side * 0.19;

    ear.add(pad, cup, dome, badge);
    group.add(ear);
  }
  return group;
}

function buildCrown(paint: AccessoryPaint): {
  readonly group: Group;
  readonly hitables: readonly Object3D[];
} {
  const group = new Group();
  group.position.set(0, 0.76, -0.02);
  group.rotation.x = -0.12;

  const goldMat = new MeshStandardMaterial({
    color: paint.sun,
    roughness: 0.28,
    metalness: 0.28,
  });
  const goldEdgeMat = new MeshStandardMaterial({
    color: paint.sunEdge,
    roughness: 0.34,
    metalness: 0.24,
  });
  const pinkGemMat = new MeshStandardMaterial({
    color: paint.gemPink,
    roughness: 0.2,
    metalness: 0.15,
  });
  const tealGemMat = new MeshStandardMaterial({
    color: paint.gemTeal,
    roughness: 0.2,
    metalness: 0.15,
  });

  const band = new Mesh(new CylinderGeometry(0.56, 0.51, 0.2, 40), goldMat);
  band.position.y = 0.1;
  const bottomRim = new Mesh(new TorusGeometry(0.52, 0.045, 14, 40), goldEdgeMat);
  bottomRim.rotation.x = Math.PI / 2;
  bottomRim.position.y = 0.02;
  const topRim = new Mesh(new TorusGeometry(0.56, 0.032, 12, 40), goldEdgeMat);
  topRim.rotation.x = Math.PI / 2;
  topRim.position.y = 0.2;
  group.add(band, bottomRim, topRim);

  const hitables: Object3D[] = [band];
  const prongs = [
    { angle: 0, height: 0.42, radius: 0.17, gem: tealGemMat, gemSize: 0.078 },
    { angle: (Math.PI * 2) / 5, height: 0.36, radius: 0.155, gem: pinkGemMat, gemSize: 0.068 },
    { angle: (Math.PI * 4) / 5, height: 0.32, radius: 0.145, gem: tealGemMat, gemSize: 0.062 },
    { angle: -(Math.PI * 4) / 5, height: 0.32, radius: 0.145, gem: tealGemMat, gemSize: 0.062 },
    { angle: -(Math.PI * 2) / 5, height: 0.36, radius: 0.155, gem: pinkGemMat, gemSize: 0.068 },
  ] as const;

  for (const p of prongs) {
    const holder = new Group();
    holder.rotation.y = p.angle;
    const cone = new Mesh(new ConeGeometry(p.radius, p.height, 4), goldMat);
    cone.scale.set(1, 1, 0.52);
    cone.position.set(0, 0.19 + p.height * 0.44, 0.53);
    cone.rotation.x = 0.14;
    const tip = new Mesh(new SphereGeometry(p.gemSize, 16, 12), p.gem);
    tip.position.set(0, 0.21 + p.height * 0.92, 0.57);
    holder.add(cone, tip);
    group.add(holder);
    hitables.push(cone);
  }

  const studs = [
    { angle: 0, mat: tealGemMat, size: 0.056 },
    { angle: 0.58, mat: pinkGemMat, size: 0.048 },
    { angle: -0.58, mat: pinkGemMat, size: 0.048 },
  ] as const;
  for (const s of studs) {
    const stud = new Mesh(new SphereGeometry(s.size, 14, 12), s.mat);
    stud.position.set(Math.sin(s.angle) * 0.555, 0.105, Math.cos(s.angle) * 0.555);
    group.add(stud);
  }

  return { group, hitables };
}

/** Attaches all optional 3D wardrobe accessories to the mascot rig and controls which one shows. */
export function createAccessoryRig({
  char,
  head,
  cap,
  paint,
  initial = "default",
}: {
  readonly char: Group;
  readonly head: Group;
  readonly cap: Group;
  readonly paint: AccessoryPaint;
  readonly initial?: MascotAccessory;
}): AccessoryRig {
  const glasses = buildGlasses(paint);
  const scarf = buildScarf(paint);
  const headphones = buildHeadphones(paint);
  const crown = buildCrown(paint);

  head.add(glasses);
  char.add(scarf.group, headphones, crown.group);

  const apply = (accessory: MascotAccessory) => {
    glasses.visible = accessory === "glasses";
    scarf.group.visible = accessory === "scarf";
    headphones.visible = accessory === "headphones";
    crown.group.visible = accessory === "crown";
    cap.visible = accessory !== "crown";
  };

  apply(initial);

  return {
    apply,
    update: (t, capTiltZ, swayAngle) => {
      if (crown.group.visible) crown.group.rotation.z = capTiltZ;
      if (scarf.group.visible) {
        scarf.tail.rotation.z = swayAngle * 0.22 + Math.sin(t * 2.1) * 0.04;
        scarf.tail.rotation.x = Math.sin(t * 1.4) * 0.04;
      }
    },
    hitables: crown.hitables,
  };
}

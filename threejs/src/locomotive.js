import * as THREE from 'three';

const CRANK = 0.22;

function std(color, metalness, roughness, extra = {}) {
  return new THREE.MeshStandardMaterial({ color, metalness, roughness, ...extra });
}

function alongX(geo) {
  return geo.rotateZ(Math.PI / 2);
}

function buildWheel(spec, mats) {
  const w = spec.drive_wheels;
  const wheel = new THREE.Group();
  const disc = new THREE.Mesh(new THREE.CylinderGeometry(w.radius * 0.9, w.radius * 0.9, 0.08, 28).rotateX(Math.PI / 2), mats.red);
  const tyre = new THREE.Mesh(new THREE.TorusGeometry(w.radius * 0.95, 0.045, 8, 36), mats.rim);
  const hub = new THREE.Mesh(new THREE.CylinderGeometry(0.09, 0.09, 0.16, 12).rotateX(Math.PI / 2), mats.rim);
  const pin = new THREE.Mesh(new THREE.CylinderGeometry(0.045, 0.045, 0.2, 10).rotateX(Math.PI / 2), mats.rim);
  pin.position.x = CRANK;
  wheel.add(disc, tyre, hub, pin);
  for (let i = 0; i < 10; i++) {
    const spoke = new THREE.Mesh(new THREE.BoxGeometry(w.radius * 0.85, 0.035, 0.1), mats.dark);
    spoke.geometry.translate(w.radius * 0.42, 0, 0);
    spoke.rotation.z = (i / 10) * Math.PI * 2;
    wheel.add(spoke);
  }
  return wheel;
}

export function buildLocomotive(spec) {
  const p = spec.locomotive.parts;
  const mats = {
    boiler: std(p.boiler.color, 0.55, 0.32),
    door: std(p.smokebox_door.color, 0.6, 0.4),
    chimney: std(p.chimney.color, 0.5, 0.45),
    dark: std('#141517', 0.5, 0.5),
    red: std(p.footplate.color, 0.3, 0.45),
    rim: std(p.drive_wheels.rim, 0.9, 0.28),
    dome: std(p.steam_dome.color, 0.9, 0.25),
    cab: std(p.cab.color, 0.25, 0.5),
    roof: std(p.cab.roof_color, 0.4, 0.5),
    glow: std('#000000', 0, 1, { emissive: p.cab.window_glow, emissiveIntensity: 3.2 }),
    lamp: std('#000000', 0, 1, { emissive: p.headlamp.color, emissiveIntensity: 9 }),
  };
  const loco = new THREE.Group();
  const add = (geo, mat, x, y, z = 0) => {
    const mesh = new THREE.Mesh(geo, mat);
    mesh.position.set(x, y, z);
    mesh.castShadow = mesh.receiveShadow = true;
    loco.add(mesh);
    return mesh;
  };

  const b = p.boiler;
  const boilerLen = b.x_from - b.x_to;
  const boilerX = (b.x_from + b.x_to) / 2;
  add(alongX(new THREE.CylinderGeometry(b.radius, b.radius, boilerLen, 36)), mats.boiler, boilerX, b.center_height);
  for (const x of [-0.9, -2.6]) add(alongX(new THREE.CylinderGeometry(b.radius + 0.015, b.radius + 0.015, 0.06, 36)), mats.rim, x, b.center_height);
  add(alongX(new THREE.CylinderGeometry(p.smokebox_door.radius, p.smokebox_door.radius, 0.06, 32)), mats.door, p.smokebox_door.x + 0.03, b.center_height);
  add(alongX(new THREE.CylinderGeometry(0.06, 0.06, 0.05, 12)), mats.rim, p.smokebox_door.x + 0.07, b.center_height);

  const ch = p.chimney;
  const stackH = ch.top_height - ch.base_height;
  add(new THREE.CylinderGeometry(ch.radius, ch.radius * 1.15, stackH * 0.8, 20), mats.chimney, ch.x, ch.base_height - 0.1 + stackH * 0.4);
  add(new THREE.CylinderGeometry(ch.top_radius, ch.radius, stackH * 0.3, 20), mats.chimney, ch.x, ch.top_height - stackH * 0.15);

  const sd = p.steam_dome;
  add(new THREE.SphereGeometry(sd.radius, 24, 12, 0, Math.PI * 2, 0, Math.PI / 2), mats.dome, sd.x, b.center_height + b.radius - 0.05);
  add(new THREE.CylinderGeometry(sd.radius, sd.radius, 0.12, 24), mats.dome, sd.x, b.center_height + b.radius - 0.08);

  const cab = p.cab;
  const cabW = cab.x_from - cab.x_to;
  const cabH = cab.height_to - cab.height_from;
  const cabX = (cab.x_from + cab.x_to) / 2;
  add(new THREE.BoxGeometry(cabW, cabH, cab.width), mats.cab, cabX, cab.height_from + cabH / 2);
  add(new THREE.BoxGeometry(cabW + 0.3, 0.1, cab.width + 0.2), mats.roof, cabX, cab.height_to + 0.05);
  for (const z of [-1, 1]) {
    add(new THREE.BoxGeometry(0.55, 0.5, 0.02), mats.glow, cabX + 0.15, 2.0, z * (cab.width / 2 + 0.011));
    add(new THREE.BoxGeometry(0.02, 0.38, 0.4), mats.glow, cab.x_from + 0.011, 2.18, z * 0.45);
  }

  const fp = p.footplate;
  const fpH = fp.height_to - fp.height_from;
  add(new THREE.BoxGeometry(fp.x_from - fp.x_to, fpH, fp.width), mats.red, (fp.x_from + fp.x_to) / 2, fp.height_from + fpH / 2);
  add(new THREE.BoxGeometry(0.12, 0.3, fp.width), mats.red, fp.x_from - 0.06, fp.height_from - 0.1);

  const cc = p.cowcatcher;
  const wedge = new THREE.Shape([new THREE.Vector2(cc.x_to, 0.08), new THREE.Vector2(cc.x_from, 0.08), new THREE.Vector2(cc.x_to, cc.height_to)]);
  const wedgeGeo = new THREE.ExtrudeGeometry(wedge, { depth: 1.3, bevelEnabled: false }).translate(0, 0, -0.65);
  add(wedgeGeo, mats.red, 0, 0);

  const hl = p.headlamp;
  add(alongX(new THREE.CylinderGeometry(0.13, 0.15, 0.22, 16)), mats.dark, hl.x - 0.15, hl.height);
  add(new THREE.SphereGeometry(0.1, 16, 12), mats.lamp, hl.x - 0.04, hl.height);

  const wheels = [];
  const rods = [];
  const dw = p.drive_wheels;
  dw.z.forEach((z, side) => {
    for (const x of dw.x) {
      const wheel = buildWheel(p, mats);
      wheel.position.set(x, dw.radius, z);
      wheel.userData.phase = side * Math.PI / 2;
      wheel.traverse((o) => { o.castShadow = true; });
      loco.add(wheel);
      wheels.push(wheel);
    }
    const rodLen = dw.x[0] - dw.x[dw.x.length - 1] + 0.2;
    const rod = add(new THREE.BoxGeometry(rodLen, 0.07, 0.05), mats.rim, 0, 0, z + Math.sign(z) * 0.12);
    rod.userData = { phase: side * Math.PI / 2, cx: (dw.x[0] + dw.x[dw.x.length - 1]) / 2 };
    rods.push(rod);
  });

  return {
    group: loco,
    update(frontX, wheelAngle) {
      loco.position.set(frontX, 0, 0);
      for (const wheel of wheels) wheel.rotation.z = -wheelAngle + wheel.userData.phase;
      for (const rod of rods) {
        const a = -wheelAngle + rod.userData.phase;
        rod.position.x = rod.userData.cx + CRANK * Math.cos(a);
        rod.position.y = dw.radius + CRANK * Math.sin(a);
      }
    },
  };
}

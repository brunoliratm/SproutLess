// A loaded barrel lives on the same forearm pivot that throws it. The
// animation can fold this group away at release without scaling the hand.
import * as THREE from 'three';
import {mergeGeometries} from 'three/addons/utils/BufferGeometryUtils.js';

const TAU = Math.PI * 2;

export function addHeldKeg(actor) {
  const hand = actor.root.getObjectByName('rightFore');
  if (!hand) throw new Error('Missing Pavio Curto forearm');
  const keg = kegModel();
  keg.name = 'held-keg';
  // Move the back face past the palm's centre while leaving the fingers
  // wrapped around the lower stave. Local +Z is the long axis.
  keg.position.set(-.012, -.23, .255);
  hand.add(keg);
}

// Reuse the very same staves, bands, rivets and wick in flight.
export function kegModel() {
  const keg = new THREE.Group();
  const wood = [], steel = [], sparks = [];
  function sculpt(batch, geometry, paint) {
    geometry.deleteAttribute('uv');
    const tint = new THREE.Color(paint).toArray();
    const colors = new Float32Array(geometry.attributes.position.count * 3);
    for (let i = 0; i < colors.length; i += 3) colors.set(tint, i);
    geometry.setAttribute('color', new THREE.BufferAttribute(colors, 3));
    batch.push(geometry);
  }
  function lathe(profile, sides, start = 0, sweep = TAU) {
    const geometry = new THREE.LatheGeometry(profile.map(p => new THREE.Vector2(...p)), sides, start, sweep);
    geometry.rotateX(Math.PI / 2);
    return geometry;
  }
  function sphere(batch, center, radius, paint) {
    const shape = new THREE.SphereGeometry(radius, 9, 7);
    shape.translate(...center);
    sculpt(batch, shape, paint);
  }

  const stave = [[.09, -.151], [.104, -.132], [.114, -.075], [.118, 0],
    [.114, .075], [.104, .132], [.09, .151]];
  // A darker inner shell shows through the grooves between the twelve
  // tapered staves. The end caps lie slightly behind their wooden rims.
  sculpt(wood, lathe(stave.map(([r, h]) => [r - .004, h]), 24), 0x694136);
  for (let i = 0; i < 12; i++) {
    const paint = [0xa94a40, 0xa34b3d, 0xbd6350, 0x9b493f][i % 4];
    sculpt(wood, lathe(stave, 2, i * TAU / 12 + .013, TAU / 12 - .026), paint);
  }
  for (const sign of [-1, 1]) {
    const cap = new THREE.CylinderGeometry(.092, .092, .013, 24);
    cap.rotateX(Math.PI / 2);
    cap.translate(0, 0, sign * .145);
    sculpt(wood, cap, 0x945042);
    // Riveted steel bands and inset bevels at each shoulder of the keg.
    const z = sign * .113;
    const hoop = [[.105, z - .018], [.115, z - .015], [.118, z - .010],
      [.118, z + .010], [.115, z + .015], [.105, z + .018]];
    sculpt(steel, lathe(hoop, 24), 0x45474d);
    for (let i = 0; i < 8; i++) {
      const a = i * TAU / 8;
      sphere(steel, [.118 * Math.sin(a), .118 * Math.cos(a), z], .007, 0xb48b64);
    }
  }

  // The plug, charred wick and bright ember have the same warm accents as
  // the explosive harness. The ember is geometry, independent of particles.
  const plug = new THREE.CylinderGeometry(.037, .044, .018, 14);
  plug.rotateX(Math.PI / 2);
  plug.translate(0, 0, .153);
  sculpt(steel, plug, 0x785542);
  const fuse = new THREE.CatmullRomCurve3([
    new THREE.Vector3(0, 0, .157), new THREE.Vector3(.012, .018, .185),
    new THREE.Vector3(.040, .039, .186), new THREE.Vector3(.051, .060, .174),
  ]);
  sculpt(wood, new THREE.TubeGeometry(fuse, 9, .008, 7, false), 0x39363a);
  sphere(sparks, [.051, .060, .174], .018, 0xffa247);
  sphere(sparks, [.052, .065, .179], .009, 0xffedab);

  const material = (options = {}) => new THREE.MeshStandardMaterial({
    vertexColors: true, roughness: .74, ...options,
  });
  for (const [batch, surface] of [
    [wood, material()],
    [steel, material({metalness: .42})],
    [sparks, material({emissive: 0xff9a36, emissiveIntensity: .85})],
  ]) {
    keg.add(new THREE.Mesh(mergeGeometries(batch), surface));
    for (const geometry of batch) geometry.dispose();
  }
  return keg;
}

# Blender Export Spec — Bonds 3D Assets

Panduan ekspor aset `.glb` final dari Blender untuk dimuat oleh `VaultCard3D.tsx` (`/models/vault-card.glb`) dan `InvitationPass3D.tsx` (`/models/invitation-pass.glb`).

## Checklist Model & Material

- **Geometri**: `3.000 – 15.000` triangles maksimal, bevel bersih pada sisi chamfer kartu (tanpa subsurf berlebih).
- **Skala & Orientasi**:
  - Origin tepat di tengah bounding box `(0, 0, 0)`.
  - Rasio kartu proporsional `3.37 × 2.12 × 0.08` unit meter (menghadap sumbu `+Z`).
  - Terapkan `Apply Scale & Rotation` (`Ctrl+A`) sebelum ekspor.
- **Shader (Principled BSDF)**:
  - Matte obsidian titanium: `Base Color #16161B`, `Metallic 0.35`, `Roughness 0.52–0.60`.
  - Aksen hairline bezel: `Base Color #3F3F46`, `Metallic 0.75`, `Roughness 0.32`.
  - Hindari node procedural kompleks yang tidak terbaca glTF.
- **Tekstur & Baking**:
  - Resolusi tekstur maksimal `1024px × 1024px` format **WebP**.
  - Bake **Ambient Occlusion (AO)** dan kombinasikan ke slot occlusion/base map.
  - Tanpa environment HDR tertanam (pencahayaan studio ringan ditangani R3F).
- **Kompresi & Ukuran File**:
  - Export **glTF Binary (`.glb`)** dengan **Draco Mesh Compression** aktif (level `6`).
  - Target ukuran file akhir `< 300 KB` (batas atas ketat `< 500 KB`).

## Lokasi Output

- `public/models/vault-card.glb`
- `public/models/invitation-pass.glb`

## Integrasi Typed Component (`gltfjsx`)

Setelah file `.glb` diletakkan di `public/models/`, generate binding TypeScript lalu sambungkan ke komponen di `resources/js/components/three/`:

```bash
npx gltfjsx public/models/vault-card.glb --types --draco
npx gltfjsx public/models/invitation-pass.glb --types --draco
```

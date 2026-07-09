# lego-izer

Wandelt ein 3D-Modell (STL oder OBJ) in eine baubare Lego-Version um:
Teileliste plus Layer-für-Layer-Bauanleitung als SVG. Zero dependencies.

**Browser-Version: https://tsuskov.github.io/lego-izer/** — Modell
reinziehen, 3D-Vorschau mit Baufortschritt-Regler, läuft komplett lokal
(Rust → wasm, handgeschriebene ABI ohne wasm-bindgen, WebGL ohne
Bibliotheken).

![Bauanleitung: Wasserball, Schicht 12 von 24 — hohl, mit Stützpfeilern](assets/beachball_layer_12.png)

*Eine Anleitungsseite aus `examples/beachball.obj` (`--hollow`): 2 Noppen
dicke Schale in den Modellfarben, innen 2x2-Stützpfeiler, die Vorschicht
grau hinterlegt.*

```
cargo run --release -- examples/sphere.stl --height 24 [--hollow] [--out DIR]
cargo run --release -- examples/beachball.obj --height 24 --hollow
```

`--height` ist die Zielhöhe in Steinschichten (Default 20). `--hollow` baut
hohl: 2 Voxel dicke Schale plus 2x2-Stützpfeiler im 6-Noppen-Raster. Ausgabe:
Teileliste auf stdout, ein SVG pro Schicht in `<modell>_instructions/`
(die Vorschicht ist als graue Silhouette hinterlegt).

Farben: STL kennt keine Farben; für farbige Modelle OBJ + MTL verwenden
(`Kd` der Materialien, Texturen werden ignoriert). Jeder Voxel bekommt die
Farbe des nächstgelegenen Dreiecks, gesnappt auf 16 klassische Lego-Farben;
Steine überspannen nie eine Farbgrenze, Teileliste und SVGs sind pro Farbe.
Beide Formate werden mit z als Hochachse interpretiert.

## Wie es funktioniert

1. **Parser** (`stl.rs`, `obj.rs`) — STL binär/ASCII, OBJ mit MTL-Farben.
2. **Voxelisierung** (`voxel.rs`) — pro Rasterspalte ein vertikaler Strahl;
   Innenräume per Even-Odd-Parität der Oberflächen-Schnittpunkte. Voxel sind
   im Lego-Verhältnis 1 : 1 : 1.2 (Noppenraster 8 mm, Steinhöhe 9.6 mm).
   Mit `--hollow` wird der Innenraum per 6-Nachbar-Erosion entfernt.
   Farbzuordnung per exakter Punkt-Dreieck-Distanz (`palette.rs` snappt
   auf die Lego-Palette).
3. **Brick-Placement** (`brick.rs`) — greedy mit Interlock-Scoring:
   Kandidaten (2x4 … 1x1) werden nach `Fläche + 3 · Verzahnung` bewertet,
   wobei Verzahnung = Anzahl verschiedener Untersteine, auf denen der
   Kandidat aufliegt. So kreuzen Steine die Fugen der Vorschicht, statt
   exakt auf einem Unterstein zu stapeln; bei Gleichstand wechselt die
   bevorzugte Orientierung pro Schicht.
4. **SVG-Anleitung** (`svg.rs`) — echte Steinfarben bei farbigen Modellen,
   sonst Farbcodierung nach Steingröße; Noppen als Kreise.
5. **Browser** (`src/wasm.rs`, `web/`) — dieselbe Pipeline als wasm mit
   C-ABI (Layout in `wasm.rs` dokumentiert); `web/gl.js` rendert die
   Steine als Boxen mit Noppen in WebGL. Bauen: `scripts/build-web.sh`,
   Smoke-Test: `node scripts/smoke-wasm.mjs`, Deploy auf gh-pages:
   `scripts/deploy.sh`.

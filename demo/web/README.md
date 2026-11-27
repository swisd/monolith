# Browser demo

The native SDL2 executable remains available with `cargo run -p demo`. To build and serve the browser version from the repository root:

1. Install the WebAssembly target: `rustup target add wasm32-unknown-unknown`.
2. Install the CLI version matching the `wasm-bindgen` crate in `Cargo.lock`: `cargo install wasm-bindgen-cli --version 0.2.130 --locked`.
3. Generate the WebAssembly binary and browser bindings: `powershell -ExecutionPolicy Bypass -File demo/web/build.ps1`.
4. Serve `demo/web` from an HTTP server and open the served page. For example, run `python -m http.server 8000` from that directory and visit `http://localhost:8000`.

The build script generates `demo/web/pkg/demo.js` and `demo/web/pkg/demo_bg.wasm`; these are build outputs and are intentionally not tracked. If the editor reports that `demo.js` cannot be resolved, run the build script first.

GitHub Pages deployment is configured by `.github/workflows/deploy-pages.yml`. Pushes to the repository's default branch build the WebAssembly app and publish `demo/web`; in the repository settings, set Pages' build and deployment source to **GitHub Actions**. The workflow can also be started manually from the Actions tab, using the default branch.

The software renderer defaults to RGB332 and displays its framebuffer on a canvas. Press C to cycle RGB332, RGB565, and RGB888 color modes. Click to capture the pointer; Escape releases it. WASD, Space, E, V, F3, R, T/G, and 1–3 have the same gameplay and debug meanings as in the native demo. E enters or exits the nearby car, or collects a nearby trail cache; R resets collected caches.

The scene includes a camera-responsive gradient sky with sun and clouds, a marked road, rolling elevated hills with terrain-aware movement, procedural ground texture, low-poly trees, collidable boulders, a pond, and collectible trail-cache gems. The F3 overlay reports the active terrain, water, and cache counts.

The software renderer uses scanline triangle filling, a camera-projected sky gradient, and ambient-plus-directional lighting for world surfaces. Ground, texture, and tree draw distances are limited to keep per-frame geometry work bounded.

The demo library exposes `demo::assets` for importing models and textures. Native builds can load an OBJ with `load_obj(path)` or a standalone image with `load_texture(path)`; browser builds can use `load_obj_from_bytes` with a callback that supplies referenced MTL and texture files. OBJ polygon faces are triangulated, MTL diffuse colors and `map_Kd` textures are supported, and image decoding includes PNG, JPEG, and PNM/PPM formats. `Model::draw` renders the imported mesh through the 3D engine with a caller-provided lighting callback. The vehicle uses the bundled `assets/race-car-obj` model and its 2K diffuse texture (CC0); the procedural car remains a fallback if the model cannot be loaded.
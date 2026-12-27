# EqnTide software renderer patch

Based on the crates.io package `hdrshot-egui-backend` 0.2.0, using its
`Cargo.toml.orig` as the manifest. The package SHA-256 is
`088cf499827bfe1ffd6d6c860d1e3c31f52543a7fcc0f1f1734e8d92e79b9319`.
Both upstream license files are included.

Only `src/lib.rs` differs from the upstream source. It exposes changed tile
bounds and selective compositing so the desktop painter can restore the
background under removed and translucent meshes before presenting damage.
The cache invalidates texture replacements, includes the scissor origin in
its key, and tracks draw order inversions without invalidating every mesh
following an insertion or removal.

When updating the dependency, recheck these changes against upstream and run
`cargo test --locked -p eqntide-desktop software_painter`. The damage tests
compare partial presentation against a fresh render.

The compositor records which tiles each primitive touches and whether it
covers every pixel with alpha 255. On each frame it selects the topmost
surviving opaque base per tile, copies that base and blends higher layers
in draw order. Removed layers still invalidate their old tiles. The desktop
skips wallpaper restoration only on tiles with a guaranteed opaque base.

# Interactive WASM Trust-Decay & Semantic Grader Playground

Drag the pinned `--as-of` clock slider, tamper linked CSV source bytes to trigger `SOURCE_DRIFT`, edit OKF frontmatter timestamps, or grade native LookML, dbt, Ossie, Snowflake, and Cube definitions directly in WebAssembly powered by `perishables-core` and `perishables-semantic`.

<p>
  <a href="./playground/index.html" target="_blank" rel="noopener">Open full-screen playground</a>
</p>

<iframe
  src="./playground/index.html"
  title="perishables WASM Trust-Decay and Semantic Grader Playground"
  style="width: 100%; height: 860px; border: 1px solid #30363d; border-radius: 8px; background: #0d1117;">
</iframe>

## Building Locally

```sh
wasm-pack build playground --target web --out-dir pkg --no-opt
bash book/sync-docs.sh
mdbook serve book
```

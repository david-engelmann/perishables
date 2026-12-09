# Interactive WASM Trust & Semantic Grader Workbench

Test six failure scenarios directly in WebAssembly powered by `perishables-core` and `perishables-semantic`:

- **Silent Tier Drop (OKF)**: opens already failing on `LAPSED_VERIFICATION` and `STALE_BUT_STABLE` while YAML/Markdown linters report green. Drag `--as-of` across verification and staleness bounds, click **Re-verify** to restore trust, or tamper CSV bytes in memory.
- **Source Extract Drift (SHA-256)**: mutate one cell in a linked CSV and watch `SOURCE_DRIFT` fire with expected vs actual digests, then run `refresh-hashes`.
- **Multi-File LookML, Snowflake, Apache OSI, and dbt**: grade multi-file LookML projects with line-accurate locations, Snowflake verified-query decay (`--changed-at`), OSI `0.3.0.dev0` metric scope audits, and map-keyed dbt `target/manifest.json` files. Switch output tabs between `Human`, `GitHub PR (::error)`, `SARIF 2.1.0`, and `Raw JSON`.

<p>
  <a href="./playground/index.html" target="_blank" rel="noopener">Open full-screen workbench</a>
</p>

<iframe
  src="./playground/index.html"
  title="perishables WASM Trust and Semantic Grader Workbench"
  style="width: 100%; height: 1080px; border: 1px solid #30363d; border-radius: 8px; background: #0d1117;">
</iframe>

## Building Locally

```sh
wasm-pack build playground --target web --out-dir pkg --release
bash book/sync-docs.sh
mdbook serve book
```

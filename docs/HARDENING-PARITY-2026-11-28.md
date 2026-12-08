# Hardening parity assessment, 2026-11-28

Comparison of perishables against the hardening that landed on verirun (action pinning, verify-published coverage, Windows installer) during the pre-release hardening review. Each item is adopted, adopted in part, or declined with its reason. A note on method first: the first census taken for this assessment read a stale tree state and reported perishables as entirely tag-pinned with a Windows installer present. Both were wrong. The census was re-derived from the clean tree at 16dd189b before any conclusion was drawn; everything below is from that re-derivation.

## State found on perishables at 16dd189b

- Seven action references were already pinned to full SHAs (actions/cache, actions/configure-pages, actions/deploy-pages, actions/upload-pages-artifact, Swatinem/rust-cache, taiki-e/install-action, peaceiris/actions-mdbook), at the same SHAs verirun carries.
- Eight references still floated on tags or branches: actions/checkout (v7.0.1, 11 uses), actions/download-artifact (v8), actions/upload-artifact (v7), actions/attest-build-provenance (v2), actions/setup-python (v6), PyO3/maturin-action (v1), pypa/gh-action-pypi-publish (release/v1, a moving branch), and rust-lang/crates-io-auth-action (v1, also a branch).
- verify-published.yml runs three weekly stranger proofs (crates.io libraries, crates.io CLI, PyPI package) but never exercises the GitHub release install path. clean-install.yml exercises install.sh on release, on a clean machine, but only for the shell installer.
- There is no Windows installer. install.sh serves the Unix archives; release.yml ships a Windows zip with no installer script, where verirun ships install.ps1 beside install.sh.

## Adopted

1. Action pinning (this slice, branch workflow-action-pinning-1). All eight floating references are pinned to full commit SHAs with version comments, at the versions already in use. Every SHA was resolved from the action repository's own refs (peeled tag or branch head) and, where the fleet overlaps, cross-checked against verirun's pins: checkout, download-artifact, upload-artifact, maturin-action, gh-action-pypi-publish, and crates-io-auth-action match verirun exactly. No version changed, so no workflow behavior changes.
2. Windows installer parity (slice B, follows). An install.ps1 mirroring install.sh's contract: fetch the release archive for the Windows target, verify it against the release SHA256SUMS before installing, fail closed on any mismatch. Plus a Windows leg in clean-install and an install-script job pair in verify-published modelled on verirun's, so the release install path joins the weekly stranger proof.

## Declined

1. Verirun's stress workflow. Verirun runs long deterministic-replay stress; perishables has no comparable long-running surface. Its adversarial load is the planted-defect corpus gate and the standalone fuzz targets, both already in CI. A stress workflow would duplicate the corpus gate at higher cost and lower signal.
2. Version upgrades bundled with pinning. Verirun pins some actions at newer majors than perishables runs (for example cache v6.1.0, already shared). Upgrading the remaining actions is a behavior change and belongs in its own slice with its own verification, not inside a pinning pass whose contract is no behavior change.
3. Verirun's verify-published default-version convention is already perishables' own (the workflow carries the same dispatch input plus scheduled default, restated in env). No change needed; the v0.1.4 preparation keeps the two in step.

# AI-Native Black-Box E2E Suite

Four-layer black-box verification for `hugegraph-toolchain` driven strictly from rendered UI, CLI help output, user manuals, and public REST readback:

1. **Web Flows (`web/tests/hubble.e2e.ts`)**: Multi-step Hubble journeys via `e2e-inc/e2e` with read-write action caching.
2. **Visual & G6 Canvas (`web/midscene.mjs`)**: Atomic `Midscene.js` checks and screenshots across `1440x900` and `1280x800`.
3. **CLI & REST Readback (`cli/run.mjs`)**: `hugegraph-loader` and `hugegraph-tools` black-box workflows plus full-help vs manual drift audit.
4. **Summary Report (`report.mjs`)**: Aggregates logs, JSON results, and LLM audit notes into `out/ai-e2e-summary.md` (and `$GITHUB_STEP_SUMMARY` in CI).

## Local Usage

```bash
export DEEPSEEK_API_KEY=...
export HUBBLE_URL=http://127.0.0.1:18088
export HG_SERVER_URL=http://127.0.0.1:18080
export HG_LOADER_HOME=/path/to/apache-hugegraph-loader-1.8.0
export HG_TOOLS_HOME=/path/to/apache-hugegraph-tools-1.8.0

npm install
npx playwright install chromium
npm run test:web:e2e
npm run test:web:visual
npm run test:cli
npm run report
```

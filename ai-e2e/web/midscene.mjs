import { chromium } from 'playwright';
import { PlaywrightAgent } from '@midscene/web/playwright';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const HUBBLE_URL = process.env.HUBBLE_URL || 'http://127.0.0.1:8088';
const OUT_DIR = path.resolve(process.env.OUT_DIR || path.join(__dirname, '../out'));
const SCREENSHOT_DIR = path.join(OUT_DIR, 'screenshots');
fs.mkdirSync(SCREENSHOT_DIR, { recursive: true });

const DEEPSEEK_API_KEY = (process.env.DEEPSEEK_API_KEY ?? '')
  .replace(/^\uFEFF/, '')
  .replace(/[^\x21-\x7E]/g, '')
  .trim();
if (!/^sk-[A-Za-z0-9_-]+$/.test(DEEPSEEK_API_KEY)) {
  console.error(`DEEPSEEK_API_KEY missing or invalid format (len=${DEEPSEEK_API_KEY.length})`);
  process.exit(2);
}

const report = {
  framework: 'Midscene.js 1.20.1',
  model: process.env.DEEPSEEK_MODEL || 'deepseek-flash',
  url: HUBBLE_URL,
  timestamp: new Date().toISOString(),
  steps: [],
  consoleErrors: [],
  pageErrors: [],
  networkErrors: [],
};

async function runStep(name, fn) {
  const t0 = Date.now();
  try {
    const data = await fn();
    report.steps.push({ name, ok: true, ms: Date.now() - t0, ...data });
    console.log(`[PASS] ${name} (${Date.now() - t0}ms)`);
  } catch (err) {
    const msg = String(err?.message || err).slice(0, 320);
    report.steps.push({ name, ok: false, ms: Date.now() - t0, error: msg });
    console.log(`[FAIL] ${name} (${Date.now() - t0}ms): ${msg}`);
  }
}

const browser = await chromium.launch({ headless: true });
try {
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 } });
  const page = await ctx.newPage();
  page.on('console', msg => {
    if (msg.type() === 'error') report.consoleErrors.push(msg.text().slice(0, 300));
  });
  page.on('pageerror', err => report.pageErrors.push(String(err).slice(0, 300)));
  page.on('response', res => {
    if (res.status() >= 500) {
      report.networkErrors.push(`${res.status()} ${res.request().method()} ${res.url()}`);
    }
  });

  await page.goto(HUBBLE_URL, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await page.getByText('Start working').waitFor({ state: 'visible', timeout: 30000 });
  await page.waitForTimeout(1500);

  const agent = new PlaywrightAgent(page, {
    cache: { id: 'hubble-ai-e2e-visual-v1', strategy: 'read-write' },
    modelConfig: {
      MIDSCENE_MODEL_FAMILY: 'deepseek',
      MIDSCENE_MODEL_NAME: process.env.DEEPSEEK_MODEL || 'deepseek-flash',
      MIDSCENE_MODEL_BASE_URL: process.env.DEEPSEEK_BASE_URL || 'https://api.deepseek.com/v1',
      MIDSCENE_MODEL_API_KEY: DEEPSEEK_API_KEY,
    },
  });

  await runStep('landing_1440x900', async () => {
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-01-landing.png'), fullPage: true });
    const findings = await agent.aiQuery(
      'string, describe the Hubble Home page layout and specifically call out any truncated labels (with "..."), double punctuation, overlapping elements, or error alerts'
    );
    await agent.aiAssert('The navigation sidebar, top bar, and main content cards are readable with no blank white screen or fatal error dialog');
    return { findings };
  });

  await runStep('schema_templates_visual', async () => {
    await agent.aiTap('the "Schema templates" item in the left sidebar');
    await page.waitForTimeout(1800);
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-02-schema-templates.png'), fullPage: true });
    const findings = await agent.aiQuery(
      'string, describe the Schema templates cards and report whether any Groovy code lines are horizontally clipped or unreadable'
    );
    return { findings };
  });

  await runStep('gql_populated_g6_canvas', async () => {
    await agent.aiTap('the "GQL Traversal" item in the left sidebar');
    await page.waitForTimeout(1800);
    await agent.aiTap('the Gremlin query code editor area below "Query statement"');
    await page.keyboard.press('Control+a');
    await page.keyboard.press('Backspace');
    await page.keyboard.type('g.V().bothE().otherV().path().limit(20)');
    await agent.aiTap('the blue "Run Query" button');
    await page.waitForTimeout(3500);
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-03-g6-populated.png'), fullPage: true });
    const findings = await agent.aiQuery(
      'string, describe the G6 graph visualization canvas after running the path query: exact Nodes and Edges counters shown, whether nodes/edges/labels are legible and non-overlapping, whether any error banner or Vermeer alert appears, and whether any input placeholders are truncated'
    );
    await agent.aiAssert('No HTTP 500 error dialog or uncaught crash screen is displayed');
    return { findings };
  });

  await runStep('gql_table_view', async () => {
    await agent.aiTap('the "Table" tab on the left side of the query result panel');
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-04-table.png'), fullPage: true });
    const findings = await agent.aiQuery('string, describe whether the Table view shows query result rows cleanly or an empty state');
    return { findings };
  });

  await runStep('gql_json_view', async () => {
    await agent.aiTap('the "JSON" tab on the left side of the query result panel');
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-05-json.png'), fullPage: true });
    const findings = await agent.aiQuery('string, describe whether the JSON view renders formatted JSON cleanly or an empty state');
    return { findings };
  });

  await runStep('compact_1280x800_landing', async () => {
    await page.setViewportSize({ width: 1280, height: 800 });
    await page.goto(HUBBLE_URL, { waitUntil: 'domcontentloaded', timeout: 60000 });
    await page.getByText('Start working').waitFor({ state: 'visible', timeout: 30000 });
    await page.waitForTimeout(1500);
    await page.screenshot({ path: path.join(SCREENSHOT_DIR, 'hubble-06-compact.png'), fullPage: true });
    await agent.aiAssert('At 1280x800 width the sidebar, header, and main cards remain readable without severe overlap or horizontal cutoff');
    return {};
  });

  for (const cand of [path.join(process.cwd(), 'midscene_run', 'report'), path.join(__dirname, 'midscene_run', 'report')]) {
    if (fs.existsSync(cand)) {
      fs.cpSync(cand, path.join(OUT_DIR, 'midscene-report'), { recursive: true });
      break;
    }
  }
} finally {
  await browser.close();
  fs.writeFileSync(path.join(OUT_DIR, 'midscene-results.json'), JSON.stringify(report, null, 2), 'utf-8');
}

const passed = report.steps.filter(s => s.ok).length;
console.log(`MIDSCENE_SUMMARY=${passed}/${report.steps.length} consoleErrors=${report.consoleErrors.length} pageErrors=${report.pageErrors.length} network5xx=${report.networkErrors.length}`);
if (passed < report.steps.length || report.pageErrors.length > 0 || report.networkErrors.length > 0) {
  process.exit(1);
}

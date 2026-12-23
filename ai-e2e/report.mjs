import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const OUT_DIR = path.resolve(process.env.OUT_DIR || path.join(__dirname, 'out'));
fs.mkdirSync(OUT_DIR, { recursive: true });

function readJson(p) {
  try {
    return JSON.parse(fs.readFileSync(p, 'utf-8'));
  } catch {
    return null;
  }
}

function readText(p) {
  try {
    return fs.readFileSync(p, 'utf-8');
  } catch {
    return '';
  }
}

const ms = readJson(path.join(OUT_DIR, 'midscene-results.json'));
const cli = readJson(path.join(OUT_DIR, 'cli-results.json'));
const stripAnsi = s => s.replace(/\x1b\[[0-9;]*m/g, '');
const e2eCold = stripAnsi(readText(path.join(OUT_DIR, 'e2e-inc-cold.log')));
const e2eCached = stripAnsi(readText(path.join(OUT_DIR, 'e2e-inc-cached.log')));

const lines = [];
lines.push('# HugeGraph Toolchain AI 原生黑盒 E2E 汇总报告');
lines.push('');

lines.push('## Web 交互流程（`e2e-inc/e2e`）');
lines.push('');
if (e2eCold) {
  const coldTail = e2eCold.split('\n').filter(l => /Tests |Duration |AI |Cache |✓|×/.test(l)).slice(-14);
  lines.push('冷跑摘要：');
  lines.push('```text');
  lines.push(...coldTail);
  lines.push('```');
} else {
  lines.push('未找到冷跑日志 `e2e-inc-cold.log`。');
}
if (e2eCached) {
  const cachedTail = e2eCached.split('\n').filter(l => /Tests |Duration |AI |Cache |✓|×/.test(l)).slice(-14);
  lines.push('');
  lines.push('缓存回放摘要：');
  lines.push('```text');
  lines.push(...cachedTail);
  lines.push('```');
}
lines.push('');

lines.push('## 视觉与 G6 画布巡检（`Midscene.js`）');
lines.push('');
if (ms) {
  lines.push(`控制台报错：\`${ms.consoleErrors.length}\`；未捕获异常：\`${ms.pageErrors.length}\`；5xx 响应：\`${ms.networkErrors.length}\``);
  lines.push('');
  lines.push('| 步骤 | 结果 | 耗时 | 观察摘要 |');
  lines.push('| :---: | :---: | :---: | :---: |');
  for (const s of ms.steps) {
    const note = String(s.findings || s.error || '通过').replace(/\|/g, '\\|').replace(/\s+/g, ' ').slice(0, 220);
    lines.push(`| \`${s.name}\` | ${s.ok ? 'PASS' : 'FAIL'} | \`${s.ms}ms\` | ${note} |`);
  }
} else {
  lines.push('未找到 `midscene-results.json`。');
}
lines.push('');

lines.push('## CLI 黑盒与 REST 读回');
lines.push('');
if (cli) {
  const passed = cli.cases.filter(c => c.pass).length;
  const known = cli.cases.filter(c => !c.pass && c.knownUpstreamIssue).length;
  const hard = cli.cases.filter(c => !c.pass && !c.knownUpstreamIssue).length;
  lines.push(`通过：\`${passed}/${cli.cases.length}\`；已知上游问题：\`${known}\`；新增失败：\`${hard}\``);
  lines.push('');
  lines.push('| 工具 | 用例 | 结果 | 耗时 |');
  lines.push('| :---: | :---: | :---: | :---: |');
  for (const c of cli.cases) {
    const status = c.pass ? 'PASS' : (c.knownUpstreamIssue ? 'KNOWN_ISSUE' : 'FAIL');
    lines.push(`| \`${c.tool}\` | \`${c.name}\` | ${status} | \`${c.ms}ms\` |`);
  }
  if (cli.llmAudit) {
    lines.push('');
    lines.push('### 全量 Help 与用户手册漂移审计');
    lines.push('');
    for (const [k, v] of Object.entries(cli.llmAudit)) {
      lines.push(`- **${k}**（清晰度：\`${v?.clarityScore ?? 'N/A'}/5\`）：`);
      if (Array.isArray(v?.discrepancies)) {
        for (const d of v.discrepancies.slice(0, 6)) lines.push(`  - 偏差：${d}`);
      }
      if (Array.isArray(v?.usabilityIssues)) {
        for (const u of v.usabilityIssues.slice(0, 4)) lines.push(`  - 体验：${u}`);
      }
    }
  }
} else {
  lines.push('未找到 `cli-results.json`。');
}

const md = lines.join('\n') + '\n';
const outFile = path.join(OUT_DIR, 'ai-e2e-summary.md');
fs.writeFileSync(outFile, md, 'utf-8');
if (process.env.GITHUB_STEP_SUMMARY) {
  fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, md, 'utf-8');
}
console.log(`WROTE_SUMMARY=${outFile}`);

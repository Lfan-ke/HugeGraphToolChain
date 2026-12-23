import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const SERVER_URL = process.env.HG_SERVER_URL || 'http://127.0.0.1:8080';
const u = new URL(SERVER_URL);
const GRAPH = process.env.HG_GRAPH || 'hugegraph';
const LOADER_HOME = process.env.HG_LOADER_HOME;
const TOOLS_HOME = process.env.HG_TOOLS_HOME;
const WORK_ROOT = process.env.HG_CLI_WORKDIR || path.join(__dirname, '../out/cli-work');
const OUT_DIR = path.resolve(process.env.OUT_DIR || path.join(__dirname, '../out'));
const REPORT_OUT = process.env.HG_CLI_REPORT || path.join(OUT_DIR, 'cli-results.json');
const DOC_DIR = process.env.HG_DOC_DIR || '';
const SENTINEL_SECRET = 'S3cr3t!Probe_Sentinel_9f8a';

if (!LOADER_HOME || !TOOLS_HOME) {
  console.error('HG_LOADER_HOME and HG_TOOLS_HOME must be set');
  process.exit(2);
}

fs.rmSync(WORK_ROOT, { recursive: true, force: true });
fs.mkdirSync(WORK_ROOT, { recursive: true });
fs.mkdirSync(path.dirname(REPORT_OUT), { recursive: true });

const results = {
  timestamp: new Date().toISOString(),
  serverUrl: SERVER_URL,
  graph: GRAPH,
  cases: [],
  llmAudit: null,
};

function runCmd(cmd, args, opts = {}) {
  const t0 = Date.now();
  const res = spawnSync(cmd, args, {
    cwd: opts.cwd || WORK_ROOT,
    env: {
      ...process.env,
      ...(process.env.JAVA_HOME ? { JAVA_HOME: process.env.JAVA_HOME } : {}),
      ...(opts.env || {}),
    },
    input: opts.input ?? '',
    encoding: 'utf-8',
    timeout: opts.timeout || 60000,
    maxBuffer: 8 * 1024 * 1024,
  });
  return {
    rc: res.status ?? -1,
    signal: res.signal,
    ms: Date.now() - t0,
    stdout: res.stdout || '',
    stderr: res.stderr || '',
    error: res.error ? String(res.error) : null,
  };
}

function redactCheck(label, text) {
  return { label, leaked: text.includes(SENTINEL_SECRET) };
}

async function apiGet(apiPath) {
  const doFetch = () => fetch(`${SERVER_URL}${apiPath}`, { headers: { Connection: 'close' } });
  const res = await doFetch().catch(async () => {
    await new Promise(r => setTimeout(r, 500));
    return doFetch();
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {}
  return { status: res.status, text, json };
}

function record(name, tool, pass, ms, details, opts = {}) {
  const knownUpstreamIssue = Boolean(opts.knownUpstreamIssue);
  results.cases.push({ name, tool, pass, knownUpstreamIssue, ms, details });
  const tag = pass ? 'PASS' : (knownUpstreamIssue ? 'KNOWN_ISSUE' : 'FAIL');
  console.log(`[${tag}] (${tool}) ${name} (${ms}ms)`);
}

function loaderBin() {
  return path.join(LOADER_HOME, 'bin', 'hugegraph-loader.sh');
}

function toolsBin() {
  return path.join(TOOLS_HOME, 'bin', 'hugegraph');
}

function readLogsUnder(dir) {
  const chunks = [];
  if (!fs.existsSync(dir)) return '';
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, entry.name);
    if (entry.isDirectory()) chunks.push(readLogsUnder(p));
    else if (entry.isFile() && fs.statSync(p).size < 2 * 1024 * 1024) {
      chunks.push(fs.readFileSync(p, 'utf-8'));
    }
  }
  return chunks.join('\n');
}

async function loadDoc(filename) {
  if (DOC_DIR) {
    const local = path.join(DOC_DIR, filename);
    if (fs.existsSync(local)) return fs.readFileSync(local, 'utf-8');
  }
  try {
    const url = `https://raw.githubusercontent.com/apache/hugegraph-doc/master/content/en/docs/quickstart/toolchain/${filename}`;
    const res = await fetch(url, { signal: AbortSignal.timeout(15000) });
    if (res.ok) return await res.text();
  } catch {}
  return '';
}

function stripJsonFences(text) {
  const trimmed = String(text ?? '').trim();
  const match = trimmed.match(/^```(?:json)?\s*([\s\S]*?)\s*```$/i);
  return match ? match[1].trim() : trimmed;
}

async function evalHelpWithLLM(tool, helpText, docText) {
  const key = (process.env.DEEPSEEK_API_KEY ?? '').replace(/^\uFEFF/, '').replace(/[^\x21-\x7E]/g, '').trim();
  if (!key) return { skipped: true, reason: 'DEEPSEEK_API_KEY not set' };
  const prompt = [
    `You are a black-box CLI reviewer auditing ${tool} strictly from user-visible output.`,
    `Compare the FULL live help output (up to 24k chars) against the official user manual.`,
    `Return ONLY valid RFC-8259 JSON with no markdown code fences and properly escaped double quotes inside strings.`,
    `Required keys: clarityScore (1-5 integer), discrepancies (string[]), usabilityIssues (string[]). Keep each item concise and factual.`,
    `--- FULL LIVE HELP (${helpText.length} chars) ---`,
    helpText.slice(0, 24000),
    `--- USER MANUAL EXCERPT (${docText.length} chars) ---`,
    docText.slice(0, 16000),
  ].join('\n');
  let lastError = 'unknown error';
  for (let attempt = 1; attempt <= 2; attempt++) {
    try {
      const res = await fetch(`${process.env.DEEPSEEK_BASE_URL || 'https://api.deepseek.com/v1'}/chat/completions`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${key}` },
        body: JSON.stringify({
          model: process.env.DEEPSEEK_MODEL || 'deepseek-flash',
          messages: [{ role: 'user', content: prompt }],
          response_format: { type: 'json_object' },
          temperature: 0.1,
        }),
        signal: AbortSignal.timeout(60000),
      });
      if (!res.ok) {
        lastError = `HTTP ${res.status}`;
        if (res.status >= 500 && attempt < 2) {
          await new Promise(r => setTimeout(r, 1500));
          continue;
        }
        return { error: lastError };
      }
      const data = await res.json();
      const choice = data?.choices?.[0];
      const rawContent = String(choice?.message?.content ?? '');
      if (!rawContent.trim()) {
        throw new Error(`Empty content (finish_reason=${choice?.finish_reason ?? 'unknown'})`);
      }
      const parsed = JSON.parse(stripJsonFences(rawContent));
      if (typeof parsed?.clarityScore !== 'number' || !Array.isArray(parsed?.discrepancies)) {
        throw new Error('Missing required JSON keys (clarityScore/discrepancies)');
      }
      return parsed;
    } catch (err) {
      lastError = String(err).slice(0, 200);
      if (attempt < 2) {
        await new Promise(r => setTimeout(r, 1500));
        continue;
      }
    }
  }
  return { error: lastError };
}

async function main() {
  // 1. Loader --help (capture full output for doc-drift audit)
  const loaderHelp = runCmd(loaderBin(), ['--help']);
  const loaderHelpText = loaderHelp.stdout + (loaderHelp.stderr ? '\n' + loaderHelp.stderr : '');
  record(
    'loader_help',
    'hugegraph-loader',
    loaderHelp.rc === 0 && loaderHelpText.includes('--file'),
    loaderHelp.ms,
    { rc: loaderHelp.rc, chars: loaderHelpText.length, snippet: loaderHelpText.slice(0, 400) },
  );

  // 2. Loader invalid flag
  const loaderBad = runCmd(loaderBin(), ['--nonexistent-blackbox-flag']);
  record(
    'loader_invalid_flag_exit_nonzero',
    'hugegraph-loader',
    loaderBad.rc !== 0 && (loaderBad.stdout + loaderBad.stderr).length > 0,
    loaderBad.ms,
    { rc: loaderBad.rc, stderr: (loaderBad.stderr || loaderBad.stdout).slice(0, 300) },
  );

  // 3. Loader minimal CSV import + REST readback
  const demoDir = path.join(WORK_ROOT, 'demo-loader');
  fs.mkdirSync(demoDir, { recursive: true });
  fs.writeFileSync(path.join(demoDir, 'people.csv'), 'docs-smoke-alice,29\ndocs-smoke-bob,31\n', 'utf-8');
  fs.writeFileSync(path.join(demoDir, 'knows.csv'), 'docs-smoke-alice,docs-smoke-bob\n', 'utf-8');
  fs.writeFileSync(
    path.join(demoDir, 'schema.groovy'),
    [
      'schema.propertyKey("docs_name").asText().ifNotExist().create()',
      'schema.propertyKey("docs_age").asInt().ifNotExist().create()',
      'schema.vertexLabel("docs_smoke_person").properties("docs_name", "docs_age").primaryKeys("docs_name").ifNotExist().create()',
      'schema.edgeLabel("docs_smoke_knows").sourceLabel("docs_smoke_person").targetLabel("docs_smoke_person").ifNotExist().create()',
    ].join('\n') + '\n',
    'utf-8',
  );
  fs.writeFileSync(
    path.join(demoDir, 'struct.json'),
    JSON.stringify(
      {
        version: '2.0',
        structs: [
          {
            id: 'people',
            input: { type: 'FILE', path: 'demo-loader/people.csv', format: 'CSV', header: ['docs_name', 'docs_age'] },
            vertices: [{ label: 'docs_smoke_person' }],
          },
          {
            id: 'knows',
            input: { type: 'FILE', path: 'demo-loader/knows.csv', format: 'CSV', header: ['source_name', 'target_name'] },
            edges: [
              {
                label: 'docs_smoke_knows',
                source: ['source_name'],
                target: ['target_name'],
                field_mapping: { source_name: 'docs_name', target_name: 'docs_name' },
              },
            ],
          },
        ],
      },
      null,
      2,
    ),
    'utf-8',
  );

  const loadRun = runCmd(loaderBin(), [
    '--graphspace', 'DEFAULT',
    '--graph', GRAPH,
    '--file', 'demo-loader/struct.json',
    '--schema', 'demo-loader/schema.groovy',
    '--host', u.hostname,
    '--port', u.port || '80',
  ]);
  const vCheck = await apiGet(`/graphs/${GRAPH}/graph/vertices?label=docs_smoke_person`);
  const eCheck = await apiGet(`/graphs/${GRAPH}/graph/edges?label=docs_smoke_knows`);
  const vNames = (vCheck.json?.vertices || []).map(v => v.properties?.docs_name);
  const vCount = vNames.length;
  const eCount = eCheck.json?.edges?.length ?? -1;
  record(
    'loader_minimal_csv_import_readback',
    'hugegraph-loader',
    loadRun.rc === 0 && vCount >= 2 && eCount >= 1 && vNames.includes('docs-smoke-alice') && vNames.includes('docs-smoke-bob'),
    loadRun.ms,
    { rc: loadRun.rc, restVertices: vCount, restEdges: eCount, names: vNames, stderrTail: loadRun.stderr.slice(-300) },
  );

  // 4. Loader spaces & UTF-8 Chinese path
  const cnDir = path.join(WORK_ROOT, '导入 测试');
  fs.mkdirSync(cnDir, { recursive: true });
  const cnCsv = path.join(cnDir, '人员 数据.csv');
  fs.writeFileSync(cnCsv, '张伟_测试,27\n李娜_测试,33\n', 'utf-8');
  const cnStruct = path.join(cnDir, '映射 配置.json');
  fs.writeFileSync(
    cnStruct,
    JSON.stringify(
      {
        version: '2.0',
        structs: [
          {
            id: 'cn_people',
            input: { type: 'FILE', path: cnCsv, format: 'CSV', charset: 'UTF-8', header: ['docs_name', 'docs_age'] },
            vertices: [{ label: 'docs_smoke_person' }],
          },
        ],
      },
      null,
      2,
    ),
    'utf-8',
  );
  const cnRun = runCmd(loaderBin(), [
    '--graphspace', 'DEFAULT', '--graph', GRAPH, '--file', cnStruct,
    '--host', u.hostname, '--port', u.port || '80',
  ]);
  const vAfterCn = await apiGet(`/graphs/${GRAPH}/graph/vertices?label=docs_smoke_person`);
  const vNamesCn = (vAfterCn.json?.vertices || []).map(v => v.properties?.docs_name);
  const vCountCn = vNamesCn.length;
  record(
    'loader_utf8_chinese_space_path',
    'hugegraph-loader',
    cnRun.rc === 0 && vCountCn >= 4 && vNamesCn.includes('张伟_测试') && vNamesCn.includes('李娜_测试'),
    cnRun.ms,
    { rc: cnRun.rc, restVertices: vCountCn, names: vNamesCn },
  );

  // 5. Loader malformed CSV row diagnostics
  const badDir = path.join(WORK_ROOT, 'bad-row');
  fs.mkdirSync(badDir, { recursive: true });
  const badCsv = path.join(badDir, 'bad.csv');
  fs.writeFileSync(badCsv, 'docs-good-carol,40\ndocs-bad-dave,not_an_int\n', 'utf-8');
  const badStruct = path.join(badDir, 'struct.json');
  fs.writeFileSync(
    badStruct,
    JSON.stringify(
      {
        version: '2.0',
        structs: [
          {
            id: 'bad_people',
            input: { type: 'FILE', path: badCsv, format: 'CSV', header: ['docs_name', 'docs_age'] },
            vertices: [{ label: 'docs_smoke_person' }],
          },
        ],
      },
      null,
      2,
    ),
    'utf-8',
  );
  const badRun = runCmd(
    loaderBin(),
    ['--graphspace', 'DEFAULT', '--graph', GRAPH, '--file', badStruct, '--host', u.hostname, '--port', u.port || '80', '--max-parse-errors', '10'],
    { cwd: badDir },
  );
  const badLogs = readLogsUnder(path.join(badDir, 'logs'));
  const hasParseErrArtifact = badLogs.includes('not_an_int') || badLogs.includes('docs-bad-dave');
  const vAfterBad = await apiGet(`/graphs/${GRAPH}/graph/vertices?label=docs_smoke_person`);
  const namesAfterBad = (vAfterBad.json?.vertices || []).map(v => v.properties?.docs_name);
  record(
    'loader_malformed_row_diagnostics',
    'hugegraph-loader',
    namesAfterBad.includes('docs-good-carol') && !namesAfterBad.includes('docs-bad-dave') && hasParseErrArtifact,
    badRun.ms,
    { rc: badRun.rc, goodInserted: namesAfterBad.includes('docs-good-carol'), badRejected: !namesAfterBad.includes('docs-bad-dave'), failureLogContainsBadRow: hasParseErrArtifact },
  );

  // 6. Loader secret redaction
  const secRun = runCmd(loaderBin(), [
    '--graphspace', 'DEFAULT', '--graph', GRAPH, '--file', 'demo-loader/struct.json',
    '--host', u.hostname, '--port', u.port || '80',
    '--username', 'blackbox_probe', '--password', SENTINEL_SECRET,
  ]);
  const loaderChecks = [
    redactCheck('stdout', secRun.stdout),
    redactCheck('stderr', secRun.stderr),
    redactCheck('logs', readLogsUnder(path.join(WORK_ROOT, 'logs'))),
  ];
  record('loader_secret_redaction', 'hugegraph-loader', loaderChecks.every(c => !c.leaked), secRun.ms, { rc: secRun.rc, checks: loaderChecks });

  // 7a. Tools --help UX probe (known upstream issue: rejects --help & prompts stdin)
  const toolsDashHelp = runCmd(toolsBin(), ['--help'], { timeout: 15000 });
  record(
    'tools_dash_dash_help_flag',
    'hugegraph-tools',
    toolsDashHelp.rc === 0 && (toolsDashHelp.stdout + toolsDashHelp.stderr).includes('backup'),
    toolsDashHelp.ms,
    { rc: toolsDashHelp.rc, out: (toolsDashHelp.stdout + toolsDashHelp.stderr).slice(0, 400) },
    { knownUpstreamIssue: true },
  );

  // 7b. Tools help subcommand (capture FULL output)
  const toolsHelp = runCmd(toolsBin(), ['help'], { timeout: 15000 });
  const toolsHelpText = toolsHelp.stdout + (toolsHelp.stderr ? '\n' + toolsHelp.stderr : '');
  record(
    'tools_help_subcommand',
    'hugegraph-tools',
    toolsHelp.rc === 0 && toolsHelpText.includes('backup') && toolsHelpText.includes('restore'),
    toolsHelp.ms,
    { rc: toolsHelp.rc, chars: toolsHelpText.length, snippet: toolsHelpText.slice(0, 400) },
  );

  // 8. Tools invalid command
  const toolsBad = runCmd(toolsBin(), ['--url', SERVER_URL, 'unknown-blackbox-cmd'], { timeout: 15000 });
  record(
    'tools_invalid_cmd_exit_nonzero',
    'hugegraph-tools',
    toolsBad.rc !== 0 && (toolsBad.stdout + toolsBad.stderr).length > 0,
    toolsBad.ms,
    { rc: toolsBad.rc, stderr: (toolsBad.stderr || toolsBad.stdout).slice(0, 300) },
  );

  // 9. Tools graph-list, graph-get, gremlin-execute (label-scoped so demo graph data does not interfere)
  const gList = runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'graph-list']);
  const gGet = runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'graph-get']);
  const gExec = runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'gremlin-execute', '--script', "g.V().hasLabel('docs_smoke_person').count()"]);
  record(
    'tools_graph_list_get_gremlin',
    'hugegraph-tools',
    gList.rc === 0 && gList.stdout.includes(GRAPH) && gGet.rc === 0 && gExec.rc === 0 && /\b5\b/.test(gExec.stdout),
    gList.ms + gGet.ms + gExec.ms,
    { graphListRc: gList.rc, graphGetRc: gGet.rc, gremlinRc: gExec.rc, gremlinOut: gExec.stdout.trim().slice(0, 200) },
  );

  // 10. Tools backup -> clear -> RESTORING -> restore -> NONE round-trip
  const preBackupV = await apiGet(`/graphs/${GRAPH}/graph/vertices?label=docs_smoke_person`);
  const preBackupE = await apiGet(`/graphs/${GRAPH}/graph/edges?label=docs_smoke_knows`);
  const expectedV = preBackupV.json?.vertices?.length ?? -1;
  const expectedE = preBackupE.json?.edges?.length ?? -1;
  const backupDir = path.join(WORK_ROOT, 'backup-rt');
  const bkRun = runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'backup', '-t', 'all', '-d', backupDir, '--compress', 'true']);
  const clearRun = bkRun.rc === 0
    ? runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'graph-clear', '-c', "I'm sure to delete all data"])
    : { rc: -1, ms: 0, stdout: '', stderr: 'skipped' };
  const afterClear = await apiGet(`/graphs/${GRAPH}/graph/vertices`);
  const clearedCount = afterClear.json?.vertices?.length ?? -1;
  const setRestoring = clearRun.rc === 0
    ? runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'graph-mode-set', '-m', 'RESTORING'])
    : { rc: -1, ms: 0, stdout: '', stderr: 'skipped' };
  const rsRun = setRestoring.rc === 0
    ? runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'restore', '-t', 'all', '-d', backupDir])
    : { rc: -1, ms: 0, stdout: '', stderr: 'skipped' };
  const setNone = rsRun.rc === 0
    ? runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, 'graph-mode-set', '-m', 'NONE'])
    : { rc: -1, ms: 0, stdout: '', stderr: 'skipped' };
  const afterRestoreV = await apiGet(`/graphs/${GRAPH}/graph/vertices?label=docs_smoke_person`);
  const afterRestoreE = await apiGet(`/graphs/${GRAPH}/graph/edges?label=docs_smoke_knows`);
  const rvCount = afterRestoreV.json?.vertices?.length ?? -1;
  const reCount = afterRestoreE.json?.edges?.length ?? -1;
  record(
    'tools_backup_clear_restore_roundtrip',
    'hugegraph-tools',
    bkRun.rc === 0 && clearRun.rc === 0 && clearedCount === 0 && setRestoring.rc === 0 && rsRun.rc === 0 && setNone.rc === 0 && expectedV >= 4 && rvCount === expectedV && reCount === expectedE,
    bkRun.ms + clearRun.ms + setRestoring.ms + rsRun.ms + setNone.ms,
    { backupRc: bkRun.rc, clearRc: clearRun.rc, clearedCount, setRestoringRc: setRestoring.rc, restoreRc: rsRun.rc, setNoneRc: setNone.rc, expectedVertices: expectedV, restoredVertices: rvCount, expectedEdges: expectedE, restoredEdges: reCount },
  );

  // 11. Tools @file args
  const argFile = path.join(WORK_ROOT, 'tools.args');
  fs.writeFileSync(argFile, `--url\n${SERVER_URL}\n--graph\n${GRAPH}\ngraph-list\n`, 'utf-8');
  const atRun = runCmd(toolsBin(), [`@${argFile}`]);
  record('tools_at_file_args', 'hugegraph-tools', atRun.rc === 0 && atRun.stdout.includes(GRAPH), atRun.ms, { rc: atRun.rc, stdout: atRun.stdout.trim().slice(0, 200) });

  // 12. Tools secret redaction
  const toolsSec = runCmd(toolsBin(), ['--url', SERVER_URL, '--graph', GRAPH, '--user', 'blackbox_probe', '--password', SENTINEL_SECRET, 'graph-list']);
  const toolsSecChecks = [redactCheck('stdout', toolsSec.stdout), redactCheck('stderr', toolsSec.stderr)];
  record('tools_secret_redaction', 'hugegraph-tools', toolsSecChecks.every(c => !c.leaked), toolsSec.ms, { rc: toolsSec.rc, checks: toolsSecChecks });

  // 13. Full help-vs-manual drift audit
  const [loaderDoc, toolsDoc] = await Promise.all([loadDoc('hugegraph-loader.md'), loadDoc('hugegraph-tools.md')]);
  results.llmAudit = {
    loader: await evalHelpWithLLM('hugegraph-loader', loaderHelpText, loaderDoc),
    tools: await evalHelpWithLLM('hugegraph-tools', toolsHelpText, toolsDoc),
  };

  fs.writeFileSync(REPORT_OUT, JSON.stringify(results, null, 2), 'utf-8');
  const hardFailures = results.cases.filter(c => !c.pass && !c.knownUpstreamIssue);
  const knownIssues = results.cases.filter(c => !c.pass && c.knownUpstreamIssue);
  const passed = results.cases.filter(c => c.pass).length;
  console.log(`CLI_E2E_SUMMARY=${passed}/${results.cases.length} hardFailures=${hardFailures.length} knownIssues=${knownIssues.length} report=${REPORT_OUT}`);
  if (hardFailures.length > 0) process.exit(1);
}

main().catch(err => {
  console.error(err);
  process.exit(1);
});


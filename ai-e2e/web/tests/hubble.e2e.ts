import { describe, test, expect } from 'e2e';

describe('HugeGraph Hubble Black-Box E2E', () => {
  test('overview loads hugegraph and imports sample demo graph', async ({ app, screen, agent }) => {
    await app.open('/');
    await expect(screen.getByText('Start working')).toBeVisible();
    await agent.act(
      'Click "View GraphSpaces and graphs" or "Graph overview" in the sidebar. Confirm the graph named "hugegraph" is listed. If it appears empty or has no demo data yet, open its More actions menu (or "...") and load the "People & Software" / demo sample graph, confirming any dialog that appears.'
    );
    await agent.assert(
      'The Graph Overview page is visible with graph "hugegraph" present and no fatal error dialog or crash banner shown'
    );
  });

  test('schema configuration displays graph metadata', async ({ app, screen, agent }) => {
    await app.open('/');
    await expect(screen.getByText('Start working')).toBeVisible();
    await agent.act(
      'Click "GQL Traversal" in the left sidebar, confirm "hugegraph" is selected in the top bar, then click the "Schema Config" button above the query editor to open the graph schema view (do not open the read-only Schema templates page or /detail).'
    );
    await agent.assert(
      'The schema management view for "hugegraph" is rendered cleanly showing defined vertex/edge labels (such as person/software/created) or schema creation controls with no 404 or server error banner'
    );
  });

  test('gql traversal runs gremlin query and switches result views', async ({ app, screen, agent }) => {
    await app.open('/');
    await expect(screen.getByText('Start working')).toBeVisible();
    await agent.act(
      'Open "GQL Traversal" from the left sidebar, confirm "hugegraph" is selected in the top bar, enter "g.V().limit(10).valueMap()" into the query editor, and click "Run Query". Wait until execution completes.'
    );
    await agent.assert(
      'The query execution finishes without an HTTP 500 or connection timeout error, showing Execution Records with a non-failed status and result tabs (Graph, Table, JSON) available'
    );
    await agent.act('Click the "Table" tab in the result panel, wait briefly, then click the "JSON" tab.');
    await agent.assert('The JSON result view is rendered cleanly without any crash or blank screen');
  });

  test('async tasks, operations node details, and i18n toggle work cleanly', async ({ app, screen, agent }) => {
    await app.open('/');
    await expect(screen.getByText('Start working')).toBeVisible();
    await agent.act('Click "Async Tasks" in the left sidebar.');
    await agent.assert('The Async Tasks view renders a task table or empty state cleanly without errors');
    await agent.act('Click "Node details" under System & Operations in the left sidebar.');
    await agent.assert('The Node details view renders cleanly without crashing or blanking out');
    await agent.act('Click the language switcher "EN" in the top bar to switch to Chinese, verify Chinese navigation text is visible, then switch back to English.');
    await agent.assert('The UI text is back in English with no layout crash');
  });
});

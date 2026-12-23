import { defineConfig } from 'e2e';
import { web } from '@e2e-dev/web';
import { createOpenAICompatible } from '@ai-sdk/openai-compatible';

const deepseek = createOpenAICompatible({
  name: 'deepseek',
  baseURL: process.env.DEEPSEEK_BASE_URL || 'https://api.deepseek.com/v1',
  apiKey: (process.env.DEEPSEEK_API_KEY ?? '').replace(/^\uFEFF/, '').replace(/[^\x21-\x7E]/g, '').trim(),
});

export default defineConfig({
  targets: [
    {
      engine: web(),
      app: { url: process.env.HUBBLE_URL || 'http://127.0.0.1:8088' },
    },
  ],
  agents: {
    default: {
      model: deepseek(process.env.DEEPSEEK_MODEL || 'deepseek-flash'),
    },
  },
  cache: 'read-write',
});

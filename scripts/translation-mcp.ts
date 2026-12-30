import { readFile } from 'node:fs/promises';

import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';

import { getTranslationContext, lintTranslation } from './translation-rules.ts';

/** Location of the guide, independent of the directory the server is started from. */
const guidelinesUrl = new URL('../TRANSLATION.md', import.meta.url);

/**
 * Read TRANSLATION.md. It is read on every call, so edits apply without a restart.
 *
 * @returns Content of the guide.
 * @throws {Error} If the file cannot be read.
 */
const readGuidelines = () => readFile(guidelinesUrl, 'utf-8');

/** MCP server that gives AI agents the translation rules and checks their translations. */
const server = new McpServer({ name: 'translation-guard', version: '0.1.0' });

server.registerResource(
  'guidelines',
  'translation://guidelines',
  { description: 'The complete TRANSLATION.md', mimeType: 'text/markdown' },
  async uri => ({
    contents: [{ uri: uri.href, mimeType: 'text/markdown', text: await readGuidelines() }]
  })
);

server.registerTool(
  'get_translation_context',
  {
    description:
      'Get the translation rules of this repository and the entries for the terms that occur in the source text. Call this before translating.',
    inputSchema: { sourceText: z.string().describe('Source text to be translated') },
    annotations: { readOnlyHint: true }
  },
  async ({ sourceText }) => ({
    content: [{ type: 'text', text: getTranslationContext(await readGuidelines(), sourceText) }]
  })
);

server.registerTool(
  'lint_translation',
  {
    description:
      'Check that a translation keeps the placeholders, inline code, links and Markdown structure of the source, and follows the Japanese spacing and punctuation rules. It does not check the meaning.',
    inputSchema: {
      sourceText: z.string().describe('Original UI text or Markdown'),
      translatedText: z.string().describe('Translation of the same text')
    },
    annotations: { readOnlyHint: true }
  },
  ({ sourceText, translatedText }) => {
    const errors = lintTranslation(sourceText, translatedText);
    const text =
      errors.length === 0 ? 'OK: passed the mechanical checks.' : `NG:\n- ${errors.join('\n- ')}`;
    return { content: [{ type: 'text', text }] };
  }
);

await server.connect(new StdioServerTransport());

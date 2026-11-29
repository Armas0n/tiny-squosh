import { test as base, expect } from '@playwright/test';
import { spawn, type ChildProcess } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

interface LocalApp {
  url: string;
  dataDir: string;
  restart: (signal?: 'SIGKILL' | 'SIGINT') => Promise<string>;
}

export const test = base.extend<{ app: LocalApp }>({
  app: async ({}, use) => {
    const dataDir = await mkdtemp(join(tmpdir(), 'tinysquosh-e2e-'));
    let child: ChildProcess;
    async function start() {
      const binary = resolve(
        'target/debug',
        process.platform === 'win32' ? 'tinysquosh-service.exe' : 'tinysquosh-service',
      );
      child = spawn(
        binary,
        ['serve', '--data-dir', dataDir, '--port', '0', '--mcp-port', '0', '--static-dir', resolve('dist')],
        { stdio: ['ignore', 'pipe', 'pipe'] },
      );
      return new Promise<string>((resolve, reject) => {
        let output = '';
        let errors = '';
        const timer = setTimeout(() => reject(new Error('Local Rust backend did not start.')), 15_000);
        child.stderr?.on('data', (chunk) => {
          errors += chunk.toString();
        });
        child.stdout?.on('data', (chunk) => {
          output += chunk.toString();
          const match = output.match(/TinySquosh: (http:\/\/127\.0\.0\.1:\d+)/);
          if (match) {
            clearTimeout(timer);
            resolve(match[1]);
          }
        });
        child.once('error', reject);
        child.once('exit', (code) => {
          clearTimeout(timer);
          reject(new Error(`Local backend exited (${code}): ${errors}`));
        });
      });
    }
    async function stop(signal: 'SIGKILL' | 'SIGINT' = 'SIGKILL') {
      if (!child || child.exitCode !== null || child.signalCode !== null) return;
      const exited = once(child, 'exit', { signal: AbortSignal.timeout(10_000) });
      child.kill(signal);
      const [code] = await exited;
      if (signal === 'SIGINT' && process.platform !== 'win32') expect(code).toBe(0);
    }
    const app: LocalApp = {
      url: await start(),
      dataDir,
      restart: async (signal) => {
        await stop(signal);
        app.url = await start();
        return app.url;
      },
    };
    try {
      await use(app);
    } finally {
      await stop();
      await rm(dataDir, { recursive: true, force: true });
    }
  },
});
export { expect };
export const fixture = (name: string) => resolve('tests/fixtures', name);

export {};

for (const cmd of [
  ['bun', 'run', 'build'],
  ['cargo', 'run', '-p', 'tinysquosh-core', '--example', 'fixtures'],
  ['cargo', 'build', '-p', 'tinysquosh-core', '--bin', 'tinysquosh-service'],
  ['bunx', 'playwright', 'test', ...process.argv.slice(2)],
]) {
  const child = Bun.spawn(cmd, { stdout: 'inherit', stderr: 'inherit' });
  if ((await child.exited) !== 0) process.exit(1);
}

export {};

const commands = [
  ['bun', 'run', 'build'],
  ['cargo', 'fmt', '--all', '--', '--check'],
  ['cargo', 'test', '-p', 'tinysquosh-core'],
  ['bun', 'test', 'tests/unit'],
  ['cargo', 'clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'],
  ['cargo', 'run', '-p', 'tinysquosh-core', '--example', 'fixtures'],
  ['cargo', 'build', '-p', 'tinysquosh-core', '--bin', 'tinysquosh-service'],
  ['bunx', 'playwright', 'test', ...process.argv.slice(2)],
];
for (const cmd of commands) {
  console.log(`\n› ${cmd.join(' ')}`);
  const child = Bun.spawn(cmd, { stdout: 'inherit', stderr: 'inherit' });
  if ((await child.exited) !== 0) process.exit(1);
}

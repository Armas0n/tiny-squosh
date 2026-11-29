export {};

const build = Bun.spawn(['bun', 'run', 'build'], { stdout: 'inherit', stderr: 'inherit' });
if ((await build.exited) !== 0) process.exit(1);
const args = process.argv.slice(2);
if (args[0] === '--') args.shift();
const service = Bun.spawn(
  ['cargo', 'run', '-p', 'tinysquosh-core', '--bin', 'tinysquosh-service', '--', 'serve', ...args],
  { stdout: 'inherit', stderr: 'inherit' },
);
const stop = () => service.kill('SIGINT');
process.on('SIGINT', stop);
process.on('SIGTERM', stop);
process.exit(await service.exited);

import { execFileSync } from 'node:child_process';

const rawPort = process.argv[2];
const port = Number.parseInt(rawPort ?? '', 10);

if (!Number.isInteger(port) || port <= 0) {
  console.error('Usage: node ./scripts/kill-port.mjs <port>');
  process.exit(1);
}

function run(command, args) {
  return execFileSync(command, args, {
    encoding: 'utf8',
    stdio: ['ignore', 'pipe', 'pipe'],
    windowsHide: true,
  });
}

function findPidsOnPort(targetPort) {
  try {
    const output = run('netstat', ['-ano', '-p', 'tcp']);
    const matches = output
      .split(/\r?\n/)
      .map((line) => line.trim())
      .filter(Boolean)
      .filter((line) => line.includes(`:${targetPort}`))
      .filter((line) => line.includes('LISTENING'));

    const pids = new Set();

    for (const line of matches) {
      const parts = line.split(/\s+/);
      const pid = parts.at(-1);
      if (pid && /^\d+$/.test(pid)) {
        pids.add(pid);
      }
    }

    return [...pids];
  } catch {
    return [];
  }
}

function killPid(pid) {
  try {
    run('taskkill', ['/PID', pid, '/F']);
    return true;
  } catch {
    return false;
  }
}

const pids = findPidsOnPort(port);

if (pids.length === 0) {
  process.exit(0);
}

for (const pid of pids) {
  killPid(pid);
}

process.exit(0);

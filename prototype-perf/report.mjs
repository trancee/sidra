// Print results/report-*.json written by the browser runs.
import { readdirSync, readFileSync } from 'node:fs';
const dir = new URL('./results/', import.meta.url);
for (const f of readdirSync(dir).filter((f) => f.endsWith('.json')).sort()) {
  const r = JSON.parse(readFileSync(new URL(f, dir)));
  console.log(f, r.error || '', r.clock || '', 'build', r.buildMs, 'ms', r.ua?.match(/Chrome\/[\d.]+/)?.[0] ?? '');
  for (const x of r.results || []) {
    console.log(`  code=${x.code}${x.reps ? ' reps=' + x.reps : ''}: mean ${x.mean.toFixed(4)} ms/quantum headroom ${x.headroom.toFixed(1)}x`
      + (x.underrunDelta != null ? ` underruns+${x.underrunDelta}` : '')
      + (x.audioVsWall != null ? ` audio/wall ${x.audioVsWall.toFixed(3)}` : '')
      + (x.overBudget != null ? ` overBudget ${x.overBudget}` : ''));
  }
}

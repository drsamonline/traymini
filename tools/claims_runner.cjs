// gate-kit claims runner: run cargo test and print one "N passed" line.
const { execSync } = require("node:child_process");
const cmd = process.env.CLAIMS_CMD || "cargo test";
let out;
try {
  out = execSync(cmd, { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] });
} catch (e) {
  console.error((e.stdout || "") + (e.stderr || ""));
  process.exit(1);
}
let n = 0;
for (const line of out.split(/\r?\n/)) {
  if (line.startsWith("test result:")) {
    const m = line.match(/(\d+) passed/);
    if (m) n += Number(m[1]);
  }
}
console.log(n + " passed");

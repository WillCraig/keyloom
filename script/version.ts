/**
 * Version logic for keyloom. See AGENTS.md "Versioning (hard rule)".
 *
 * MAJOR.MINOR and the baseline commit live in Cargo.toml:
 *   [workspace.package] version = "0.1.0"
 *   [workspace.metadata.keyloom]
 *   baseline_commit = "..."
 *   starting_patch = 1
 * PATCH and the Apple build number are computed from git at build time:
 *   PATCH(c) = starting PATCH + count(c) - count(B)
 * where count() is `git rev-list --first-parent --count` and B is the
 * baseline commit. A side branch (or PR merge ref) gets the version it
 * will have on landing: merge-base count + 1.
 *
 * Usage (Bun, never Node):
 *   bun script/version.ts --print                compute MARKETING_VERSION
 *   bun script/version.ts --print-build-number   compute CURRENT_PROJECT_VERSION
 *   bun script/version.ts --check [--check-built]
 *                                                validate + PR-bump gate (CI step)
 *   bun script/version.ts --check-built <binary|App.app|Info.plist>
 *                                                check one built product standalone
 *                                                (also runs under --check --check-built);
 *                                                exits non-zero when it is missing or
 *                                                disagrees with the computed version
 *   bun script/version.ts --help                 show this help
 *
 * Tests: bun test script/version.test.ts
 */

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { dirname, join } from "node:path";

export interface VersionBaselineInfo {
  /** MAJOR.MINOR line, e.g. "0.1" (from Cargo.toml workspace version). */
  majorMinor: string;
  /** Full checked-in Cargo.toml version string, e.g. "0.1.0". */
  packageVersion: string;
  /** Baseline commit SHA where the MAJOR.MINOR line started. */
  baselineCommit: string;
  /** PATCH value of the baseline commit. */
  startingPatch: number;
}

export interface ResolveOptions {
  commit?: string;
  mainRef?: string;
  cwd?: string;
}

const VERSION_RE = /^\d+\.\d+\.\d+$/;
const MAJOR_MINOR_RE = /^\d+\.\d+$/;
const COMMIT_RE = /^[0-9a-f]{40}$/;

export function isValidVersion(version: string): boolean {
  return VERSION_RE.test(version);
}

export function parseMajorMinor(version: string): string {
  if (!isValidVersion(version)) {
    throw new Error(`Invalid version "${version}": expected MAJOR.MINOR.PATCH`);
  }
  const parts = version.split(".");
  return `${parts[0]}.${parts[1]}`;
}

export function computePatch(startingPatch: number, countC: number, countB: number): number {
  return startingPatch + countC - countB;
}

export function computeVersion(majorMinor: string, startingPatch: number, countC: number, countB: number): string {
  const patch = computePatch(startingPatch, countC, countB);
  return `${majorMinor}.${patch}`;
}

/** PATCH the side branch will have when it lands: merge-base count + 1. */
export function computeLandingPatch(startingPatch: number, countMergeBase: number, countB: number): number {
  return computePatch(startingPatch, countMergeBase + 1, countB);
}

function git(args: string[], cwd?: string): string {
  return execFileSync("git", args, { encoding: "utf8", cwd, stdio: ["ignore", "pipe", "pipe"] }).trim();
}

export function firstParentCount(commit: string, cwd?: string): number {
  const out = git(["rev-list", "--first-parent", "--count", commit], cwd);
  const n = Number(out);
  if (!Number.isInteger(n) || n < 0) {
    throw new Error(`Unexpected first-parent count for ${commit}: "${out}"`);
  }
  return n;
}

export function mergeBase(a: string, b: string, cwd?: string): string {
  return git(["merge-base", a, b], cwd);
}

/** Prefer origin/main, fall back to local main. */
export function resolveMainRef(cwd?: string): string {
  for (const ref of ["origin/main", "main"]) {
    try {
      git(["rev-parse", "--verify", ref], cwd);
      return ref;
    } catch {
      continue;
    }
  }
  return "main";
}

/**
 * True when the commit sits on the first-parent chain of the default
 * branch (`git rev-list --first-parent <mainRef>`), regardless of the
 * checked-out branch name. GitHub Actions `actions/checkout` always
 * leaves HEAD detached, so the branch name cannot decide this.
 */
export function isCommitOnMainChain(opts: ResolveOptions = {}): boolean {
  const commit = opts.commit ?? "HEAD";
  const mainRef = opts.mainRef ?? resolveMainRef(opts.cwd);
  let commitSha: string;
  try {
    commitSha = git(["rev-parse", commit], opts.cwd);
  } catch {
    return false;
  }
  let chain: string;
  try {
    chain = git(["rev-list", "--first-parent", mainRef], opts.cwd);
  } catch {
    return false;
  }
  return chain.split("\n").some((line) => line.trim() === commitSha);
}

function sectionText(text: string, header: string): string | null {
  const lines = text.split(/\r?\n/);
  let inSection = false;
  const out: string[] = [];
  for (const line of lines) {
    const trimmed = line.trim();
    if (trimmed.startsWith("[")) {
      if (trimmed === header) {
        inSection = true;
        continue;
      }
      if (inSection) break;
    }
    if (inSection) out.push(line);
  }
  if (!inSection) return null;
  return out.join("\n");
}

function tomlString(section: string, key: string): string | undefined {
  const re = new RegExp(`^\\s*${key}\\s*=\\s*"([^"]+)"`, "m");
  const m = section.match(re);
  return m ? m[1] : undefined;
}

function tomlInt(section: string, key: string): number | undefined {
  const re = new RegExp(`^\\s*${key}\\s*=\\s*(\\d+)`, "m");
  const m = section.match(re);
  return m ? Number(m[1]) : undefined;
}

export function parseBaselineCargoToml(text: string): VersionBaselineInfo {
  const pkg = sectionText(text, "[workspace.package]");
  if (pkg === null) {
    throw new Error(`Cargo.toml is missing [workspace.package]`);
  }
  const packageVersion = tomlString(pkg, "version");
  if (packageVersion === undefined || !isValidVersion(packageVersion)) {
    throw new Error(`Cargo.toml [workspace.package] version must be MAJOR.MINOR.PATCH, got "${String(packageVersion)}"`);
  }
  const majorMinor = parseMajorMinor(packageVersion);
  if (!MAJOR_MINOR_RE.test(majorMinor)) {
    throw new Error(`Derived MAJOR.MINOR must be MAJOR.MINOR, got "${majorMinor}"`);
  }
  const meta = sectionText(text, "[workspace.metadata.keyloom]");
  if (meta === null) {
    throw new Error(`Cargo.toml is missing [workspace.metadata.keyloom] with baseline_commit and starting_patch`);
  }
  const baselineCommit = tomlString(meta, "baseline_commit");
  if (baselineCommit === undefined || !COMMIT_RE.test(baselineCommit)) {
    throw new Error(`[workspace.metadata.keyloom] baseline_commit must be a 40-char commit SHA, got "${String(baselineCommit)}"`);
  }
  const startingPatch = tomlInt(meta, "starting_patch");
  if (startingPatch === undefined || !Number.isInteger(startingPatch) || startingPatch < 0) {
    throw new Error(`[workspace.metadata.keyloom] starting_patch must be a non-negative integer, got "${String(startingPatch)}"`);
  }
  return { majorMinor, packageVersion, baselineCommit, startingPatch };
}

export function findRepoRoot(cwd?: string): string {
  let dir = cwd ?? process.cwd();
  for (let i = 0; i < 8; i++) {
    const candidate = join(dir, "Cargo.toml");
    if (existsSync(candidate)) {
      try {
        parseBaselineCargoToml(readFileSync(candidate, "utf8"));
        return dir;
      } catch {
        // Keep walking: this Cargo.toml may not be the workspace root.
      }
    }
    const parent = dirname(dir);
    if (parent === dir) return cwd ?? process.cwd();
    dir = parent;
  }
  return cwd ?? process.cwd();
}

export function readBaseline(cwd?: string): VersionBaselineInfo {
  const root = findRepoRoot(cwd);
  const path = join(root, "Cargo.toml");
  let text: string;
  try {
    text = readFileSync(path, "utf8");
  } catch {
    throw new Error(`Missing checked-in version file ${path} (expected Cargo.toml)`);
  }
  return parseBaselineCargoToml(text);
}

/** Version of the given commit itself (correct when on main). */
export function resolveHeadVersion(opts: ResolveOptions = {}): string {
  const info = readBaseline(opts.cwd);
  const countB = firstParentCount(info.baselineCommit, opts.cwd);
  const countC = firstParentCount(opts.commit ?? "HEAD", opts.cwd);
  return computeVersion(info.majorMinor, info.startingPatch, countC, countB);
}

/** Version the current HEAD will have once merged onto main. */
export function resolveLandingVersion(opts: ResolveOptions = {}): string {
  const info = readBaseline(opts.cwd);
  const countB = firstParentCount(info.baselineCommit, opts.cwd);
  const mainRef = opts.mainRef ?? resolveMainRef(opts.cwd);
  const base = mergeBase(opts.commit ?? "HEAD", mainRef, opts.cwd);
  const countBase = firstParentCount(base, opts.cwd);
  const patch = computeLandingPatch(info.startingPatch, countBase, countB);
  return `${info.majorMinor}.${patch}`;
}

/** Apple build number: first-parent commit count of the commit being built. */
export function resolveBuildNumber(opts: ResolveOptions = {}): number {
  return firstParentCount(opts.commit ?? "HEAD", opts.cwd);
}

const FALLBACK_SUFFIX = "+unknown";

/**
 * Runtime fallback so `--version` never crashes without git history
 * (zip download, shallow clone). The strict `--check` path never uses
 * this; it throws instead and fails loudly.
 */
export function fallbackVersion(majorMinor: string): string {
  return `${majorMinor}.0${FALLBACK_SUFFIX}`;
}

export function resolveVersionOrFallback(opts: ResolveOptions = {}): string {
  try {
    return resolveVersion(opts);
  } catch {
    try {
      const info = readBaseline(opts.cwd);
      return fallbackVersion(info.majorMinor);
    } catch {
      return "0.0.0+unknown";
    }
  }
}

/**
 * App version for the current checkout: HEAD's version when HEAD is on
 * the default branch's first-parent chain, otherwise the landing
 * version (merge-base + 1) for a side branch (see rule point 2).
 * Branch names are not used: checkout is detached in CI.
 */
export function resolveVersion(opts: ResolveOptions = {}): string {
  const mainRef = opts.mainRef ?? resolveMainRef(opts.cwd);
  const commit = opts.commit ?? "HEAD";
  if (commit !== "HEAD") {
    return resolveHeadVersion({ ...opts, mainRef, commit });
  }
  if (isCommitOnMainChain({ commit, mainRef, cwd: opts.cwd })) {
    return resolveHeadVersion({ ...opts, mainRef, commit });
  }
  return resolveLandingVersion({ ...opts, mainRef, commit });
}

/** Alias used by build scripts. */
export function getAppVersion(): string {
  return resolveVersion();
}

export function findHardcodedVersionStrings(cwd?: string): string[] {
  const root = findRepoRoot(cwd);
  const hits: string[] = [];
  const spans: Array<[string, string]> = [
    [join(root, "crates"), ".rs"],
    [join(root, "apps"), ".swift"],
  ];
  const pattern = /(?:\bv\d+\.\d+(?:\.\d+)?\b|"\d+\.\d+\.\d+")/;
  const walk = (dir: string, ext: string): void => {
    if (!existsSync(dir)) return;
    const stack: string[] = [dir];
    while (stack.length > 0) {
      const current = stack.pop() as string;
      for (const entry of readdirSync(current)) {
        const full = join(current, entry);
        const st = statSync(full);
        if (st.isDirectory()) {
          stack.push(full);
        } else if (full.endsWith(ext)) {
          if (pattern.test(readFileSync(full, "utf8"))) hits.push(full);
        }
      }
    }
  };
  for (const [dir, ext] of spans) walk(dir, ext);
  return hits;
}

/**
 * Checked-in Apple fallbacks, or `null` when this branch has no Apple app.
 * The Apple project was removed from main (it lives on the paused
 * swiftui-apple branch), so absence is valid; where the file exists its
 * fallbacks must stay obviously unstamped (see --check).
 */
export function readProjectFallbacks(cwd?: string): { marketingVersion: string; buildNumber: string } | null {
  const root = findRepoRoot(cwd);
  const path = join(root, "apps", "keyloom-apple", "project.yml");
  if (!existsSync(path)) {
    return null;
  }
  const text = readFileSync(path, "utf8");
  const marketing = text.match(/MARKETING_VERSION:\s*"([^"]+)"/)?.[1];
  const build = text.match(/CURRENT_PROJECT_VERSION:\s*"([^"]+)"/)?.[1];
  if (marketing === undefined || build === undefined) {
    throw new Error(`apps/keyloom-apple/project.yml must declare MARKETING_VERSION and CURRENT_PROJECT_VERSION fallbacks`);
  }
  return { marketingVersion: marketing, buildNumber: build };
}

function readPlistString(plistText: string, key: string): string | null {
  const pattern = new RegExp(`<key>${key}</key>\\s*<string>([^<]*)</string>`);
  const match = plistText.match(pattern);
  return match ? match[1] : null;
}

/** Built Info.plists are binary; convert to XML so values can be read. */
function readPlistXml(plistPath: string): string {
  try {
    return execFileSync("plutil", ["-convert", "xml1", "-o", "-", plistPath], {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  } catch {
    return readFileSync(plistPath, "utf8");
  }
}

/** Compare a built .app (or its Info.plist) against the computed version. */
export function checkBuiltApp(appPath: string, cwd?: string): { marketingVersion: string; buildNumber: string } {
  const plistPath = appPath.endsWith("Info.plist") ? appPath : join(appPath, "Info.plist");
  if (!existsSync(plistPath)) {
    // macOS apps nest Info.plist under Contents/.
    const nested = join(appPath, "Contents", "Info.plist");
    if (!existsSync(nested)) {
      throw new Error(`No Info.plist found at ${plistPath} for --check-built`);
    }
    return checkBuiltAppPlist(nested, cwd);
  }
  return checkBuiltAppPlist(plistPath, cwd);
}

function checkBuiltAppPlist(plistPath: string, cwd?: string): { marketingVersion: string; buildNumber: string } {
  const text = readPlistXml(plistPath);
  const marketing = readPlistString(text, "CFBundleShortVersionString");
  const build = readPlistString(text, "CFBundleVersion");
  if (marketing === null) {
    throw new Error(`CFBundleShortVersionString missing from ${plistPath}`);
  }
  if (build === null) {
    throw new Error(`CFBundleVersion missing from ${plistPath}`);
  }
  const expectedVersion = resolveVersion({ cwd });
  const expectedBuild = String(resolveBuildNumber({ cwd }));
  if (marketing !== expectedVersion) {
    throw new Error(`Built CFBundleShortVersionString "${marketing}" does not match computed version "${expectedVersion}"`);
  }
  if (build !== expectedBuild) {
    throw new Error(`Built CFBundleVersion "${build}" does not match computed build number "${expectedBuild}"`);
  }
  return { marketingVersion: marketing, buildNumber: build };
}

/** Run a built Rust binary `--version` and compare to the computed version. */
export function checkBuiltBinary(binaryPath: string, cwd?: string): string {
  if (!existsSync(binaryPath)) {
    throw new Error(`No built binary found at ${binaryPath} for --check-built`);
  }
  let out: string;
  try {
    out = execFileSync(binaryPath, ["--version"], { encoding: "utf8", stdio: ["ignore", "pipe", "pipe"] }).trim();
  } catch (err) {
    const msg = err instanceof Error ? err.message : String(err);
    throw new Error(`Built binary ${binaryPath} failed --version: ${msg}`);
  }
  // `--version` prints "keyloom X.Y.Z" (or with a "(<short-sha>)" suffix,
  // or the "keyloom X.Y.Z+unknown" fallback without git history).
  const m = out.match(/(\d+\.\d+\.\d+(?:\+unknown)?)/);
  if (m === null) {
    throw new Error(`Built binary version "${out}" is not MAJOR.MINOR.PATCH`);
  }
  const reported = m[1];
  const expected = resolveVersion({ cwd });
  if (reported !== expected) {
    throw new Error(`Built binary version "${reported}" does not match computed version "${expected}"`);
  }
  return reported;
}

export function defaultBuiltBinaryCandidates(cwd?: string): string[] {
  const root = findRepoRoot(cwd);
  const exe = process.platform === "win32" ? ".exe" : "";
  return [
    join(root, "target", "ci", `keyloom${exe}`),
    join(root, "target", "release", `keyloom${exe}`),
    join(root, "target", "debug", `keyloom${exe}`),
  ].filter((p) => existsSync(p));
}

function readBaselineFromGit(ref: string, cwd?: string): VersionBaselineInfo | null {
  // Fail closed: an unresolvable base ref is an error, never a silent
  // pass. Only a resolvable ref whose Cargo.toml is absent or lacks
  // [workspace.metadata.keyloom] counts as establishing the first
  // baseline (returns null); present-but-invalid metadata throws in
  // parseBaselineCargoToml.
  try {
    git(["rev-parse", "--verify", `${ref}^{commit}`], cwd);
  } catch {
    throw new Error(`Cannot resolve base ref "${ref}" for the version-bump gate`);
  }
  let text: string;
  try {
    text = git(["show", `${ref}:Cargo.toml`], cwd);
  } catch {
    // The ref exists but predates Cargo.toml: first-baseline setup.
    return null;
  }
  if (sectionText(text, "[workspace.metadata.keyloom]") === null) {
    return null;
  }
  return parseBaselineCargoToml(text);
}

export function checkIntentionalBump(input: {
  baseRef: string;
  labels: string[];
  body: string;
  cwd?: string;
}): { changed: boolean; declared: boolean } {
  const cwd = input.cwd;
  const base = readBaselineFromGit(input.baseRef, cwd);
  if (base === null) {
    // Establishing the first baseline (a readable base without
    // baseline metadata) is setup, not a bump. An unreadable base ref
    // throws in readBaselineFromGit instead of reaching here.
    return { changed: false, declared: true };
  }
  const head = readBaseline(cwd);
  const changed =
    base.majorMinor !== head.majorMinor ||
    base.baselineCommit !== head.baselineCommit ||
    base.startingPatch !== head.startingPatch;
  if (!changed) return { changed: false, declared: true };
  const hasLabel = input.labels.some((label) => label.toLowerCase() === "version-bump");
  const bodyDeclares = /version-bump/i.test(input.body);
  return { changed: true, declared: hasLabel || bodyDeclares };
}

/**
 * Verify a built product against the computed version. An explicit
 * `.app`/`Info.plist` path checks the app plist; any other explicit
 * path is run as a binary's `--version`. With no explicit path, the
 * first built keyloom binary found is checked (throws when none
 * exists). Throws on a missing or mismatched product.
 */
function checkBuiltProduct(builtValue: string | undefined): void {
  if (builtValue !== undefined) {
    if (builtValue.endsWith(".app") || builtValue.endsWith("Info.plist")) {
      const built = checkBuiltApp(builtValue);
      console.log(`Built product: CFBundleShortVersionString=${built.marketingVersion} CFBundleVersion=${built.buildNumber}`);
    } else {
      const reported = checkBuiltBinary(builtValue);
      console.log(`Built product: keyloom ${reported}`);
    }
    return;
  }
  const candidates = defaultBuiltBinaryCandidates();
  if (candidates.length === 0) {
    throw new Error("No built keyloom binary found for --check-built (build first, e.g. cargo build --profile ci -p keyloom)");
  }
  const reported = checkBuiltBinary(candidates[0]!);
  console.log(`Built product: keyloom ${reported}`);
}

function printUsage(): void {
  console.log([
    'Version logic for keyloom (Bun, never Node). See AGENTS.md "Versioning (hard rule)".',
    "",
    "  --print                 print MARKETING_VERSION for the current checkout",
    "  --print-build-number    print CURRENT_PROJECT_VERSION (first-parent count of HEAD)",
    "  --check [--check-built]",
    "                          validate version + PR-bump gate (the CI step)",
    "                            --check-built alone auto-checks a built binary if one exists",
    "                            --check-built=<binary-or-app> checks that explicit product",
    "  --check-built <product> check a built binary/app standalone (no --check);",
    "                          exits non-zero when the product is missing or mismatched",
    "  --base-ref=REF          base ref for the PR-bump gate (default: $BASE_REF or origin/main)",
    "  --help                  show this help",
    "",
    "Tests: bun test script/version.test.ts",
  ].join("\n"));
}

function main(): void {
  const args = process.argv.slice(2);
  const hasCheck = args.includes("--check");
  const builtFlag = args.find((a) => a.startsWith("--check-built="));
  const builtIndex = args.indexOf("--check-built");
  const builtValue = builtFlag
    ? builtFlag.slice("--check-built=".length)
    : builtIndex >= 0
      ? args[builtIndex + 1] && !args[builtIndex + 1]!.startsWith("-")
        ? args[builtIndex + 1]
        : undefined
      : undefined;
  const baseRefFlag = args.find((a) => a.startsWith("--base-ref="));

  if (args.includes("--help")) {
    printUsage();
    return;
  }
  if (!hasCheck && args.includes("--print-build-number")) {
    try {
      console.log(resolveBuildNumber());
    } catch {
      console.log("0");
    }
    return;
  }
  if (!hasCheck && args.includes("--print")) {
    try {
      console.log(resolveVersion());
    } catch {
      // Build-stamping context (Apple Run Script): fall back to an
      // obviously unstamped value so the build still compiles.
      // `--check` still fails loudly on the same error.
      console.log("0.0.0");
    }
    return;
  }
  if (!hasCheck && (builtFlag !== undefined || builtIndex >= 0)) {
    // Standalone --check-built: verify the built product and exit
    // non-zero on a missing or mismatched one. Never fall through to
    // printing the computed version.
    try {
      checkBuiltProduct(builtValue);
    } catch (err) {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    }
    return;
  }
  if (hasCheck) {
    let version: string;
    try {
      version = resolveVersion();
    } catch (err) {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    }
    if (!isValidVersion(version)) {
      console.error(`Computed version "${version}" is not MAJOR.MINOR.PATCH`);
      process.exit(1);
    }
    const info = readBaseline();
    if (!version.startsWith(`${info.majorMinor}.`)) {
      console.error(`Computed version "${version}" does not start with MAJOR.MINOR "${info.majorMinor}" from Cargo.toml`);
      process.exit(1);
    }
    if (!isValidVersion(info.packageVersion)) {
      console.error(`Checked-in version "${info.packageVersion}" is not MAJOR.MINOR.PATCH`);
      process.exit(1);
    }
    // project.yml fallbacks must stay obviously unstamped so a
    // hand-typed real version can never drift there. The Apple app was
    // removed from main (paused swiftui-apple branch), so absence of
    // the file skips this check.
    try {
      const fallbacks = readProjectFallbacks();
      if (fallbacks !== null && (fallbacks.marketingVersion !== "0.0.0" || fallbacks.buildNumber !== "0")) {
        console.error(
          `apps/keyloom-apple/project.yml fallbacks must be 0.0.0 / 0 (got ${fallbacks.marketingVersion} / ${fallbacks.buildNumber}); PATCH is computed from git, never typed`,
        );
        process.exit(1);
      }
    } catch (err) {
      console.error(err instanceof Error ? err.message : String(err));
      process.exit(1);
    }
    const hardcoded = findHardcodedVersionStrings();
    if (hardcoded.length > 0) {
      console.error(`Hardcoded version strings found (use the computed version): ${hardcoded.join(", ")}`);
      process.exit(1);
    }
    // Path-deps must pin the workspace version literally (deny forbids
    // wildcards) and must agree with Cargo.toml; only Cargo.toml carries
    // the baseline, the deps just mirror its version.
    {
      const root = findRepoRoot();
      const check = (file: string): void => {
        if (!existsSync(file)) return;
        const text = readFileSync(file, "utf8");
        const m = text.match(/keyloom-keymap\s*=\s*\{[^}]*version\s*=\s*"([^"]+)"/);
        if (m === null) {
          console.error(`${file} must pin keyloom-keymap with an explicit version (cargo-deny forbids wildcards)`);
          process.exit(1);
        }
        if (m[1] !== info.packageVersion) {
          console.error(`${file} pins keyloom-keymap ${m[1]}, expected ${info.packageVersion} from Cargo.toml [workspace.package]`);
          process.exit(1);
        }
      };
      check(join(root, "crates", "keyloom", "Cargo.toml"));
      check(join(root, "crates", "keyloom-ffi", "Cargo.toml"));
    }
    if (builtValue !== undefined || builtIndex >= 0) {
      try {
        checkBuiltProduct(builtValue);
      } catch (err) {
        console.error(err instanceof Error ? err.message : String(err));
        process.exit(1);
      }
    } else {
      // If a binary happens to exist (lint after clippy), it must agree.
      const candidates = defaultBuiltBinaryCandidates();
      if (candidates.length > 0) {
        try {
          const reported = checkBuiltBinary(candidates[0]!);
          console.log(`Built product: keyloom ${reported}`);
        } catch (err) {
          console.error(err instanceof Error ? err.message : String(err));
          process.exit(1);
        }
      }
    }
    const eventName = process.env["GITHUB_EVENT_NAME"] ?? "";
    const baseRef = baseRefFlag ? baseRefFlag.slice("--base-ref=".length) : (process.env["BASE_REF"] ?? "origin/main");
    const isPR = eventName === "pull_request" || baseRefFlag !== undefined;
    if (isPR) {
      let labels: string[] = [];
      try {
        const parsed: unknown = JSON.parse(process.env["PR_LABELS"] ?? "[]");
        labels = Array.isArray(parsed) ? (parsed as string[]) : [];
      } catch {
        labels = [];
      }
      const body = process.env["PR_BODY"] ?? "";
      let result: ReturnType<typeof checkIntentionalBump>;
      try {
        result = checkIntentionalBump({ baseRef, labels, body });
      } catch (err) {
        // Fail closed: an unreadable base ref must never pass the gate.
        console.error(err instanceof Error ? err.message : String(err));
        process.exit(1);
      }
      if (result.changed && !result.declared) {
        console.error(
          `MAJOR.MINOR or baseline changed vs ${baseRef} without a deliberate bump (add the "version-bump" label or mention version-bump in the PR body)`,
        );
        process.exit(1);
      }
    }
    console.log(version);
    return;
  }
  // Default: print the app version.
  console.log(resolveVersion());
}

const invokedAsScript = process.argv[1] !== undefined && process.argv[1].endsWith("version.ts");
if (invokedAsScript) {
  main();
}

import { describe, expect, it } from "bun:test";
import { execFileSync, execSync, spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import {
  checkBuiltApp,
  checkIntentionalBump,
  computeLandingPatch,
  computePatch,
  computeVersion,
  fallbackVersion,
  findHardcodedVersionStrings,
  findRepoRoot,
  firstParentCount,
  isCommitOnMainChain,
  isValidVersion,
  parseBaselineCargoToml,
  parseMajorMinor,
  readBaseline,
  readProjectFallbacks,
  resolveBuildNumber,
  resolveHeadVersion,
  resolveLandingVersion,
  resolveVersion,
  resolveVersionOrFallback,
} from "./version";

describe("version format", () => {
  it("accepts only MAJOR.MINOR.PATCH", () => {
    expect(isValidVersion("1.0.11")).toBe(true);
    expect(isValidVersion("1.2.62")).toBe(true);
    expect(isValidVersion("1.0")).toBe(false);
    expect(isValidVersion("1.0.0")).toBe(true);
    expect(isValidVersion("v1.0.11")).toBe(false);
    expect(isValidVersion("1.0.11-foo")).toBe(false);
  });

  it("extracts MAJOR.MINOR for the checked-in line", () => {
    expect(parseMajorMinor("1.0.11")).toBe("1.0");
    expect(parseMajorMinor("1.2.62")).toBe("1.2");
  });

  it("rejects a two-part version", () => {
    expect(() => parseMajorMinor("1.0")).toThrow();
  });

  it("rejects a bad Cargo.toml baseline", () => {
    expect(() =>
      parseBaselineCargoToml(
        [
          "[workspace.package]",
          'version = "1.0.0"',
          "[workspace.metadata.keyloom]",
          'baseline_commit = "abc"',
          "starting_patch = 1",
        ].join("\n"),
      ),
    ).toThrow();
    expect(() =>
      parseBaselineCargoToml(
        [
          "[workspace.package]",
          'version = "1.0.0"',
          "[workspace.metadata.keyloom]",
          'baseline_commit = "144b94416d5c6dfd435694789aca9de45aed9e99"',
          "starting_patch = -1",
        ].join("\n"),
      ),
    ).toThrow();
    expect(() =>
      parseBaselineCargoToml(
        [
          "[workspace.package]",
          'version = "1.0"',
          "[workspace.metadata.keyloom]",
          'baseline_commit = "144b94416d5c6dfd435694789aca9de45aed9e99"',
          "starting_patch = 1",
        ].join("\n"),
      ),
    ).toThrow();
  });
});

describe("version calculation", () => {
  it("gives the root commit MAJOR.MINOR.1", () => {
    // count(root) == count(B), so PATCH == starting PATCH.
    expect(computePatch(1, 1, 1)).toBe(1);
    expect(computeVersion("1.0", 1, 1, 1)).toBe("1.0.1");
  });

  it("climbs one PATCH per first-parent commit on main", () => {
    expect(computePatch(1, 11, 1)).toBe(11);
    expect(computeVersion("1.0", 1, 11, 1)).toBe("1.0.11");
    expect(computeVersion("1.0", 1, 12, 1)).toBe("1.0.12");
  });

  it("never resets PATCH within the same MAJOR.MINOR line", () => {
    expect(computePatch(1, 2, 1)).toBe(2);
    expect(computePatch(1, 100, 1)).toBe(100);
  });

  it("landing version is merge-base count plus one", () => {
    // Side-branch commits do not count until they land: even a branch
    // with several commits only advances PATCH by one on arrival.
    // Here the merge-base is the main tip (11), so landing is 12.
    expect(computeLandingPatch(1, 11, 1)).toBe(12);
    expect(computeLandingPatch(1, 1, 1)).toBe(2);
  });

  it("respects a non-1 starting PATCH after a deliberate bump", () => {
    // New baseline at count 14 with starting PATCH 0: that commit is 2.0.0.
    expect(computeVersion("2.0", 0, 14, 14)).toBe("2.0.0");
    expect(computeVersion("2.0", 0, 15, 14)).toBe("2.0.1");
  });

  it("marks the missing-git fallback clearly", () => {
    expect(fallbackVersion("0.1")).toBe("0.1.0+unknown");
    expect(fallbackVersion("1.2")).toBe("1.2.0+unknown");
  });
});

describe("version calculation in this repo", () => {
  it("reads the checked-in baseline from Cargo.toml", () => {
    const info = readBaseline();
    expect(info.majorMinor).toBe("0.1");
    expect(info.packageVersion).toBe("0.1.0");
    expect(info.startingPatch).toBe(1);
    expect(info.baselineCommit).toMatch(/^[0-9a-f]{40}$/);
  });

  it("keeps the Apple fallbacks obviously unstamped (never a plausible version)", () => {
    // The Apple app was removed from main (it lives on the paused
    // swiftui-apple branch), so the fallback file may be absent here:
    // absence is valid and there is nothing to validate. Where the
    // file exists, its fallbacks must stay obviously unstamped — the
    // Stamp phase writes the real version into the built plist in the
    // same build, so the fallback can only mean "git was unavailable".
    const fallbacks = readProjectFallbacks();
    if (fallbacks === null) {
      expect(existsSync(join(findRepoRoot(), "apps", "keyloom-apple", "project.yml"))).toBe(false);
      return;
    }
    expect(fallbacks.marketingVersion).toBe("0.0.0");
    expect(fallbacks.buildNumber).toBe("0");
  });

  it("pins the baseline to the root commit of main", () => {
    const info = readBaseline();
    const root = execSync("git rev-list --max-parents=0 origin/main", {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
    expect(info.baselineCommit).toBe(root);
    expect(firstParentCount(info.baselineCommit)).toBe(1);
  });

  it("gives the root commit 0.1.1", () => {
    const info = readBaseline();
    expect(resolveHeadVersion({ commit: info.baselineCommit })).toBe("0.1.1");
  });

  it("gives HEAD its first-parent version on main", () => {
    const info = readBaseline();
    const countB = firstParentCount(info.baselineCommit);
    const countHead = firstParentCount("HEAD");
    expect(resolveHeadVersion()).toBe(computeVersion(info.majorMinor, info.startingPatch, countHead, countB));
  });

  it("gives the side branch the landing version (merge-base plus one)", () => {
    const info = readBaseline();
    const countB = firstParentCount(info.baselineCommit);
    const base = execSync("git merge-base HEAD origin/main", {
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    }).trim();
    const countBase = firstParentCount(base);
    expect(resolveLandingVersion()).toBe(computeVersion(info.majorMinor, info.startingPatch, countBase + 1, countB));
  });

  it("resolves the app version through the same path the build uses", () => {
    const version = resolveVersion();
    expect(isValidVersion(version)).toBe(true);
    expect(version.startsWith("0.1.")).toBe(true);
    // HEAD is on main or a side branch -> head or landing, never neither.
    expect(version).toBe(isCommitOnMainChain() ? resolveHeadVersion() : resolveLandingVersion());
  });

  it("computes the build number as the first-parent count of HEAD", () => {
    expect(resolveBuildNumber()).toBe(firstParentCount("HEAD"));
    expect(resolveBuildNumber()).toBeGreaterThan(0);
  });

  it("falls back without crashing when git history is missing", () => {
    // A zip download or shallow clone has no origin/main; the runtime
    // fallback must not crash. The strict resolveVersion throws there;
    // resolveVersionOrFallback returns the marked fallback.
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      // Baseline file exists but there is no git history at all.
      writeFileSync(
        join(dir, "Cargo.toml"),
        [
          "[workspace.package]",
          'version = "0.1.0"',
          "[workspace.metadata.keyloom]",
          'baseline_commit = "4c70bb0016e4bd3497456909bb449826387c5722"',
          "starting_patch = 1",
          "",
        ].join("\n"),
      );
      expect(resolveVersionOrFallback({ cwd: dir })).toBe("0.1.0+unknown");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("has no hardcoded version strings in Rust or Swift sources", () => {
    expect(findHardcodedVersionStrings()).toEqual([]);
  });
});

function git(cwd: string, args: string): string {
  return execSync(`git ${args}`, { encoding: "utf8", cwd, stdio: ["ignore", "pipe", "pipe"] }).trim();
}

function commitFile(cwd: string, name: string, msg: string): void {
  writeFileSync(join(cwd, name), msg);
  git(cwd, "add .");
  git(cwd, `commit -m "${msg}"`);
}

function writeBaseline(cwd: string, majorMinor: string, root: string, startingPatch: number): void {
  writeFileSync(
    join(cwd, "Cargo.toml"),
    [
      "[workspace.package]",
      `version = "${majorMinor}.0"`,
      "[workspace.metadata.keyloom]",
      `baseline_commit = "${root}"`,
      `starting_patch = ${startingPatch}`,
      "",
    ].join("\n"),
  );
}

// Main holds root + baseline file (count 2). Baseline is the root.
function setupVersionedRepo(dir: string): string {
  git(dir, "init -b main");
  git(dir, "config user.email test@example.com");
  git(dir, "config user.name Test");
  commitFile(dir, "a.txt", "root");
  const root = git(dir, "rev-parse HEAD");
  writeBaseline(dir, "0.1", root, 1);
  git(dir, "add Cargo.toml");
  git(dir, 'commit -m "baseline"');
  return root;
}

describe("detached HEAD version", () => {
  it("uses HEAD's version for a detached checkout at the tip of main", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      const tip = git(dir, "rev-parse HEAD");
      git(dir, `checkout --detach ${tip}`);
      expect(isCommitOnMainChain({ cwd: dir, mainRef: "main" })).toBe(true);
      // Count is 2, so PATCH is 2 (not the landing +1 = 3).
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe("0.1.2");
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe(
        resolveHeadVersion({ cwd: dir, mainRef: "main" }),
      );
      expect(resolveBuildNumber({ cwd: dir })).toBe(2);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("uses the landing version for a detached PR merge ref", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      git(dir, "checkout -b feature");
      commitFile(dir, "b.txt", "feature");
      const featureTip = git(dir, "rev-parse HEAD");
      // Keep main behind and detach at the would-be merge commit.
      git(dir, "checkout --detach main");
      git(dir, `merge --no-ff ${featureTip} -m merge`);
      // The merge commit is not on main's first-parent chain.
      expect(isCommitOnMainChain({ cwd: dir, mainRef: "main" })).toBe(false);
      // Merge-base is the main tip (count 2), so landing is 0.1.3.
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe("0.1.3");
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe(
        resolveLandingVersion({ cwd: dir, mainRef: "main" }),
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("gives the same version after the merge lands on main", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      git(dir, "checkout -b feature");
      commitFile(dir, "b.txt", "feature");
      const featureTip = git(dir, "rev-parse HEAD");
      git(dir, "checkout --detach main");
      git(dir, `merge --no-ff ${featureTip} -m merge`);
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe("0.1.3");
      // Land it: point main at the merge commit. HEAD (the merge ref)
      // moves onto main's first-parent chain with the same version.
      const merge = git(dir, "rev-parse HEAD");
      git(dir, `update-ref refs/heads/main ${merge}`);
      expect(isCommitOnMainChain({ cwd: dir, mainRef: "main" })).toBe(true);
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe("0.1.3");
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe(
        resolveHeadVersion({ cwd: dir, mainRef: "main" }),
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("uses the landing version for a detached side-branch commit", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      git(dir, "checkout -b feature");
      commitFile(dir, "b.txt", "feature1");
      commitFile(dir, "c.txt", "feature2");
      const featureTip = git(dir, "rev-parse HEAD");
      git(dir, `checkout --detach ${featureTip}`);
      expect(isCommitOnMainChain({ cwd: dir, mainRef: "main" })).toBe(false);
      // Two side commits still land as a single +1 from the main tip.
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe("0.1.3");
      expect(resolveVersion({ cwd: dir, mainRef: "main" })).toBe(
        resolveLandingVersion({ cwd: dir, mainRef: "main" }),
      );
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("first-parent counts in a scratch repo", () => {
  it("ignores side-branch commits until the merge lands", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      git(dir, "init -b main");
      git(dir, "config user.email test@example.com");
      git(dir, "config user.name Test");
      commitFile(dir, "a.txt", "root");
      const root = git(dir, "rev-parse HEAD");
      expect(firstParentCount(root, dir)).toBe(1);

      // Side branch with two commits.
      git(dir, "checkout -b feature");
      commitFile(dir, "b.txt", "feature1");
      commitFile(dir, "c.txt", "feature2");
      expect(firstParentCount("HEAD", dir)).toBe(3);

      git(dir, "checkout main");
      commitFile(dir, "d.txt", "main1");
      expect(firstParentCount("HEAD", dir)).toBe(2);

      // Merge the feature branch: main's first-parent chain is
      // root -> main1 -> merge, so the count is 3, not 5.
      git(dir, "merge --no-ff feature -m merge");
      const countAfterMerge = firstParentCount("HEAD", dir);
      expect(countAfterMerge).toBe(3);
      // Neither feature commit adds a separate PATCH on main.
      expect(computeVersion("0.1", 1, countAfterMerge, 1)).toBe("0.1.3");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

const hasPlutil = (): boolean => {
  try {
    execFileSync("plutil", ["-help"], { stdio: ["ignore", "pipe", "pipe"] });
    return true;
  } catch {
    return false;
  }
};

function writeBinaryInfoPlist(appDir: string, marketing: string, build: string): string {
  mkdirSync(appDir, { recursive: true });
  const plistPath = join(appDir, "Info.plist");
  writeFileSync(
    plistPath,
    [
      '<?xml version="1.0" encoding="UTF-8"?>',
      '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">',
      '<plist version="1.0">',
      "<dict>",
      "\t<key>CFBundleShortVersionString</key>",
      `\t<string>${marketing}</string>`,
      "\t<key>CFBundleVersion</key>",
      `\t<string>${build}</string>`,
      "</dict>",
      "</plist>",
      "",
    ].join("\n"),
  );
  execFileSync("plutil", ["-convert", "binary1", plistPath]);
  return plistPath;
}

describe.if(hasPlutil())("built Info.plist check", () => {
  it("accepts a built app whose plist matches the computed version", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      // Main holds root + baseline (count 2): version 0.1.2, build 2.
      const appDir = join(dir, "Keyloom.app");
      writeBinaryInfoPlist(appDir, "0.1.2", "2");
      expect(checkBuiltApp(appDir, dir)).toEqual({ marketingVersion: "0.1.2", buildNumber: "2" });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("rejects a built app whose plist disagrees", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      const appDir = join(dir, "Keyloom.app");
      writeBinaryInfoPlist(appDir, "9.9.9", "99");
      expect(() => checkBuiltApp(appDir, dir)).toThrow(/does not match/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("deliberate-bump gate", () => {
  it("allows establishing the first baseline (base has no version file)", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      git(dir, "init -b main");
      git(dir, "config user.email test@example.com");
      git(dir, "config user.name Test");
      commitFile(dir, "a.txt", "root");
      const root = git(dir, "rev-parse HEAD");
      writeBaseline(dir, "0.1", root, 1);
      // Working tree has the baseline; base commit does not.
      expect(checkIntentionalBump({ baseRef: root, labels: [], body: "", cwd: dir })).toEqual({
        changed: false,
        declared: true,
      });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("fails a MINOR change without a version-bump declaration", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      const base = git(dir, "rev-parse HEAD");
      writeBaseline(dir, "0.2", git(dir, "rev-parse main~1"), 0);
      expect(checkIntentionalBump({ baseRef: base, labels: [], body: "", cwd: dir })).toEqual({
        changed: true,
        declared: false,
      });
      expect(checkIntentionalBump({ baseRef: base, labels: ["version-bump"], body: "", cwd: dir })).toEqual({
        changed: true,
        declared: true,
      });
      expect(
        checkIntentionalBump({ baseRef: base, labels: [], body: "Deliberate version-bump", cwd: dir }),
      ).toEqual({ changed: true, declared: true });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("passes when nothing changed", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      const base = git(dir, "rev-parse HEAD");
      expect(checkIntentionalBump({ baseRef: base, labels: [], body: "", cwd: dir })).toEqual({
        changed: false,
        declared: true,
      });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("fails closed when the base ref cannot be resolved", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      setupVersionedRepo(dir);
      expect(() =>
        checkIntentionalBump({ baseRef: "origin/does-not-exist-xyz", labels: [], body: "", cwd: dir }),
      ).toThrow(/Cannot resolve base ref/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("allows a readable base Cargo.toml without baseline metadata (first baseline)", () => {
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-"));
    try {
      git(dir, "init -b main");
      git(dir, "config user.email test@example.com");
      git(dir, "config user.name Test");
      commitFile(dir, "a.txt", "root");
      const root = git(dir, "rev-parse HEAD");
      // Base Cargo.toml predates the baseline metadata section.
      writeFileSync(join(dir, "Cargo.toml"), '[workspace.package]\nversion = "0.1.0"\n');
      git(dir, "add Cargo.toml");
      git(dir, 'commit -m "package only"');
      const base = git(dir, "rev-parse HEAD");
      writeBaseline(dir, "0.1", root, 1);
      expect(checkIntentionalBump({ baseRef: base, labels: [], body: "", cwd: dir })).toEqual({
        changed: false,
        declared: true,
      });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

describe("standalone --check-built", () => {
  const script = join(findRepoRoot(), "script", "version.ts");
  const missing = join(tmpdir(), "keyloom-version-missing", "keyloom");

  it("exits non-zero for a nonexistent binary (--check-built= form)", () => {
    const res = spawnSync("bun", ["run", script, `--check-built=${missing}`], {
      cwd: findRepoRoot(),
      encoding: "utf8",
    });
    expect(res.status).not.toBe(0);
    expect(`${res.stdout}${res.stderr}`).toContain("No built binary found");
  });

  it("exits non-zero for a nonexistent binary (separate-arg form)", () => {
    const res = spawnSync("bun", ["run", script, "--check-built", missing], {
      cwd: findRepoRoot(),
      encoding: "utf8",
    });
    expect(res.status).not.toBe(0);
    expect(`${res.stdout}${res.stderr}`).toContain("No built binary found");
  });
});

describe.if(process.platform !== "win32")("standalone --check-built positive case", () => {
  it("accepts a built binary that reports the computed version", () => {
    const script = join(findRepoRoot(), "script", "version.ts");
    const dir = mkdtempSync(join(tmpdir(), "keyloom-version-bin-"));
    try {
      const bin = join(dir, "keyloom");
      writeFileSync(bin, `#!/bin/sh\necho "keyloom ${resolveVersion()}"\n`, { mode: 0o755 });
      const res = spawnSync("bun", ["run", script, `--check-built=${bin}`], {
        cwd: findRepoRoot(),
        encoding: "utf8",
      });
      expect(res.status).toBe(0);
      expect(res.stdout).toContain(`Built product: keyloom ${resolveVersion()}`);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});

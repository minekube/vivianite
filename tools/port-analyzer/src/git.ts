/**
 * Reads commits of the submodules without checking them out
 */

import { Data, Effect } from "effect";

export class GitError extends Data.TaggedError("GitError")<{ command: string; message: string }> {}

const run = (repository: string, args: string[], input?: string) =>
  Effect.tryPromise({
    try: async () => {
      const child = Bun.spawn(["git", "-C", repository, ...args], {
        stdin: input === undefined ? "ignore" : new Blob([input]),
        stdout: "pipe",
        stderr: "pipe",
      });
      const [output, error, code] = await Promise.all([
        new Response(child.stdout).bytes(), new Response(child.stderr).text(), child.exited,
      ]);
      if (code !== 0) throw new Error(error.trim() || `exit code ${code}`);
      return output;
    },
    catch: (error) => new GitError({ command: `git -C ${repository} ${args.join(" ")}`, message: String(error) }),
  });

export const git = (repository: string, ...args: string[]) =>
  run(repository, args).pipe(Effect.map((it) => new TextDecoder().decode(it).trimEnd()));

/** Path -> id of its content. Submodules in the commit have the id of their commit. */
export const listFiles = Effect.fn("listFiles")(function* (repository: string, commit: string, paths: string[] = []) {
  const output = yield* git(repository, "ls-tree", "-r", "-z", "--full-tree", commit, "--", ...paths);
  return new Map(output.split("\0").filter(Boolean).map((line) => {
    const [info, path] = line.split("\t") as [string, string];
    return [path, info.split(" ")[2]!] as const;
  }));
});

/** The contents of several files at once */
export const readBlobs = Effect.fn("readBlobs")(function* (repository: string, ids: Iterable<string>) {
  const wanted = [...new Set(ids)];
  if (wanted.length === 0) return new Map<string, Uint8Array>();
  const output = yield* run(repository, ["cat-file", "--batch"], `${wanted.join("\n")}\n`);
  const contents = new Map<string, Uint8Array>();
  const decoder = new TextDecoder();
  for (let at = 0; at < output.length; ) {
    const lineEnd = output.indexOf(10, at);
    const [id, type, size] = decoder.decode(output.subarray(at, lineEnd)).split(" ") as [string, string, string];
    at = lineEnd + 1;
    if (type === "missing") continue;
    contents.set(id, output.subarray(at, at + Number(size)));
    at += Number(size) + 1;
  }
  return contents;
});

/** Path -> text of the files of a commit whose path fits */
export const readTexts = Effect.fn("readTexts")(function* (
  repository: string, commit: string, fits: (path: string) => boolean, paths: string[] = [],
) {
  const files = [...(yield* listFiles(repository, commit, paths))].filter(([path]) => fits(path));
  const contents = yield* readBlobs(repository, files.map(([, id]) => id));
  const decoder = new TextDecoder();
  return new Map(files.flatMap(([path, id]) => (contents.has(id) ? [[path, decoder.decode(contents.get(id))] as const] : [])));
});

export interface ChangedFile {
  path: string;
  status: "added" | "deleted" | "changed";
  added: number;
  removed: number;
}

/** What is different between two commits, whatever happened in between. A renamed file is deleted and added. */
export const listChanges = Effect.fn("listChanges")(function* (repository: string, from: string, to: string, paths: string[] = []) {
  const range = ["--no-renames", "-z", from, to, "--", ...paths];
  const [statuses, counts] = yield* Effect.all([
    git(repository, "diff", "--name-status", ...range), git(repository, "diff", "--numstat", ...range),
  ], { concurrency: 2 });
  const lines = new Map(counts.split("\0").filter(Boolean).map((it) => {
    const [added, removed, path] = it.split("\t") as [string, string, string];
    return [path, { added: Number(added) || 0, removed: Number(removed) || 0 }] as const;
  }));
  const fields = statuses.split("\0").filter(Boolean);
  const changes: ChangedFile[] = [];
  for (let i = 0; i + 1 < fields.length; i += 2) {
    const path = fields[i + 1]!;
    const status = fields[i] === "A" ? "added" : fields[i] === "D" ? "deleted" : "changed";
    changes.push({ path, status, ...(lines.get(path) ?? { added: 0, removed: 0 }) });
  }
  return changes;
});

export interface Commit {
  id: string;
  date: string;
  subject: string;
  /** Path with the ids of its content, null where the file doesn't exist */
  files: { path: string; before: string | null; after: string | null }[];
}

const NO_CONTENT = /^0+$/;

/** The commits after `from` up to `to`, newest first. What a merge brings in counts as one commit. */
export const listCommits = Effect.fn("listCommits")(function* (repository: string, from: string, to: string) {
  const output = yield* git(repository, "-c", "core.quotePath=false", "log", "--first-parent", "--diff-merges=first-parent", "--raw", "--no-abbrev", "--no-renames",
    "--format=%x01%H%x09%cs%x09%s", `${from}..${to}`);
  return output.split("\x01").slice(1).map((text): Commit => {
    const [head, ...lines] = text.split("\n").filter(Boolean) as [string, ...string[]];
    const [id, date, ...subject] = head.split("\t") as [string, string, ...string[]];
    const files = lines.map((line) => {
      const [info, path] = line.split("\t") as [string, string];
      const [, , before, after] = info.split(" ") as [string, string, string, string];
      return { path, before: NO_CONTENT.test(before) ? null : before, after: NO_CONTENT.test(after) ? null : after };
    });
    return { id, date, subject: subject.join("\t"), files };
  });
});

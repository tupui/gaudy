/**
 * The notices of the software by others that the site ships, as one page,
 * legal/licences.html, which build.ts writes: the Rust crates compiled into
 * the module, the npm packages that put bytes into a bundle, and the fonts.
 *
 * Each part's own licence file is copied as it is, one copy for each distinct
 * text. Where a part offers a choice of licences, the first of PREFER is used.
 * A part whose licence is missing or outside PREFER is left out. A part that
 * ships no licence file gets the standard text, marked as such: MIT's with its
 * author as holder, or Apache-2.0's as another part brings it; any other fails
 * the build.
 */
import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** The licences the notices use, in the order one is chosen from an OR. */
const PREFER = ['MIT', 'BSD-3-Clause', 'BSD-1-Clause', 'ISC', '0BSD', 'Unlicense', 'Apache-2.0', 'Unicode-3.0', 'OFL-1.1'];

/** The word in a licence file's name that says which licence it holds. */
const MARK: Record<string, string> = {
  MIT: 'MIT',
  'BSD-3-Clause': 'BSD',
  'BSD-1-Clause': 'BSD',
  ISC: 'ISC',
  '0BSD': '0BSD',
  Unlicense: 'UNLICENSE',
  'Apache-2.0': 'APACHE',
  'Unicode-3.0': 'UNICODE',
};

const LICENCE_FILE = /^(licen[cs]e|copying|unlicense)([-._]|$)/i;
const PLAIN_FILE = /^(licen[cs]e|copying)(\.(md|txt))?$/i;

export type Part = {
  name: string;
  version: string;
  dir: string;
  /** An SPDX expression. */
  license: string;
  author?: string;
  /** The licence file, when the directory holds several parts. */
  file?: string;
};

/** The licences used from `expression`, one for each AND, or null if one is outside PREFER. */
function choose(expression: string): string[] | null {
  const chosen = [];
  for (const term of expression.split(/\s+AND\s+/)) {
    const options = term.replace(/[()]/g, '').split(/\s+OR\s+/).map((s) => s.trim());
    const pick = PREFER.find((id) => options.includes(id));
    if (!pick) return null;
    chosen.push(pick);
  }
  return chosen;
}

/** The file in `dir` that holds licence `id`: the one named for it, else the plain LICENSE. */
function licenceFile(dir: string, id: string): string | undefined {
  const files = readdirSync(dir).filter((f) => LICENCE_FILE.test(f));
  return files.find((f) => MARK[id] && f.toUpperCase().includes(MARK[id])) ?? files.find((f) => PLAIN_FILE.test(f));
}

/** The standard MIT text, for a package that names the licence and ships no file. */
function mit(holder: string): string {
  return `MIT License

Copyright (c) ${holder}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.`;
}

/**
 * The crates compiled into the module, as `make wasm` builds it (target and
 * features), without the proc-macros and build scripts, which run at build
 * time only. The workspace's own crates are left out.
 */
export function crates(root: string): Part[] {
  const cargo = (...args: string[]) => {
    const run = Bun.spawnSync(['cargo', ...args], { cwd: root, stderr: 'pipe' });
    if (run.exitCode !== 0) throw new Error(`cargo ${args[0]}: ${run.stderr.toString()}`);
    return run.stdout.toString();
  };
  const tree = cargo('tree', '-p', 'gaudy-web', '--target', 'wasm32-unknown-unknown', '-F', 'field32', '-e', 'normal,no-proc-macro', '--prefix', 'none', '-f', '{p}');
  const shipped = new Set(
    tree
      .split('\n')
      .map((line) => line.replace(/ \(\*\)$/, '').trim())
      .filter((line) => line && !line.includes('(/'))
      .map((line) => line.replace(' v', '@')),
  );
  const metadata = JSON.parse(cargo('metadata', '--format-version', '1', '--filter-platform', 'wasm32-unknown-unknown'));
  const parts: Part[] = metadata.packages
    .filter((p: { name: string; version: string }) => shipped.delete(`${p.name}@${p.version}`))
    .map((p: { name: string; version: string; manifest_path: string; license: string | null; authors: string[] }) => ({
      name: p.name,
      version: p.version,
      dir: dirname(p.manifest_path),
      license: p.license ?? '',
      author: p.authors[0]?.replace(/\s*<.*$/, ''),
    }));
  if (shipped.size) throw new Error(`cargo metadata misses ${[...shipped].join(', ')}`);
  return parts;
}

/** The npm packages in `dirs`, from their package.json. */
export function packages(dirs: Iterable<string>): Part[] {
  return [...dirs].map((dir) => {
    const p = JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8'));
    const license = typeof p.license === 'string' ? p.license : (p.licenses ?? []).map((l: { type: string }) => l.type).join(' OR ');
    const author = typeof p.author === 'string' ? p.author.replace(/\s*[<(].*$/, '') : p.author?.name;
    return { name: p.name, version: p.version, dir, license, author };
  });
}

/** The fonts in `dir`, each beside its OFL-<name>.txt. */
export function fonts(dir: string): Part[] {
  return readdirSync(dir)
    .filter((f) => /^OFL-.+\.txt$/.test(f))
    .map((file) => ({
      name: file.slice(4, -4).split('-').map((w) => w[0].toUpperCase() + w.slice(1)).join(' '),
      version: '',
      dir,
      license: 'OFL-1.1',
      file,
    }));
}

const escape = (s: string) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;');

/** The notices page, its sections in order, each part listed with the licences used. */
export function noticesPage(sections: [string, Part[]][]): string {
  const texts = new Map<string, string[]>();
  const apacheless: string[] = [];
  let apache: string | undefined;
  const lists: string[] = [];

  for (const [title, parts] of sections) {
    const items: string[] = [];
    for (const part of [...parts].sort((a, b) => a.name.localeCompare(b.name))) {
      const ids = choose(part.license);
      if (!ids) continue;
      const label = part.version ? `${part.name} ${part.version}` : part.name;
      items.push(`<li>${escape(label)} <span class="small">${ids.join(' and ')}</span></li>`);
      for (const id of ids) {
        const file = part.file ?? licenceFile(part.dir, id);
        let text: string;
        let as = label;
        if (file) text = readFileSync(join(part.dir, file), 'utf8').trim();
        else if (id === 'MIT' && part.author) {
          text = mit(part.author);
          as = `${label} (standard text, the package ships none)`;
        } else if (id === 'Apache-2.0') {
          apacheless.push(`${label} (the package ships no text)`);
          continue;
        } else throw new Error(`${label}: no ${id} text to copy from ${part.dir}`);
        if (id === 'Apache-2.0') apache ??= text;
        texts.set(text, [...(texts.get(text) ?? []), as]);
      }
      if (ids.includes('Apache-2.0')) {
        for (const notice of readdirSync(part.dir).filter((f) => /^notice/i.test(f))) {
          const text = readFileSync(join(part.dir, notice), 'utf8').trim();
          texts.set(text, [...(texts.get(text) ?? []), label]);
        }
      }
    }
    lists.push(`  <h2>${escape(title)}</h2>\n  <ul>\n    ${items.join('\n    ')}\n  </ul>`);
  }
  if (apacheless.length) {
    if (!apache) throw new Error(`${apacheless.join(', ')}: no Apache-2.0 text to copy`);
    texts.get(apache)!.push(...apacheless);
  }

  const copies = [...texts].map(
    ([text, labels]) => `  <h3>${escape(labels.join(', '))}</h3>\n  <pre>${escape(text)}</pre>`,
  );
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Licences · GAUDY</title>
<link rel="icon" type="image/svg+xml" href="../assets/icon.svg">
<link rel="stylesheet" href="./legal.css">
</head>
<body>
<main>
  <header>
    <a href="../"><img src="../assets/gaudy.svg" alt="GAUDY" height="32"></a>
    <nav>
      <a href="./impressum.html">Impressum</a>
      <a href="./privacy.html">Privacy</a>
      <a href="./terms.html">Terms</a>
    </nav>
  </header>

  <h1>Licences</h1>
  <p>
    GAUDY ships software by others: Rust crates compiled into its WebAssembly module,
    JavaScript packages bundled into its scripts, and its fonts. Each keeps its copyright and
    licence, copied below from its own files; where a package ships none, the standard text of
    its licence stands in, marked as such. Where a part offers a choice of licences, GAUDY uses
    the one named beside it.
  </p>

${lists.join('\n\n')}

  <h2>Texts</h2>
${copies.join('\n\n')}
</main>
</body>
</html>
`;
}

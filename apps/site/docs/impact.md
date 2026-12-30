# Moving files

## Before you move: `sugomi impact`

```sh
sugomi impact src/domain/order/total.ts --to src/app/billing/total.ts
sugomi impact 'src/*/shared' --to ../calcs --apply
```

An editor moves a file and rewrites its imports. It says nothing about whether the architecture
lets the file be there, and it cannot rewrite an import written by package name or by alias.
`sugomi impact` reports:

- the rules that would start and stop applying to what moves;
- the files that import it, and which imports would newly cross a boundary;
- the imports to rewrite;
- the files that import a module named only at runtime (`import(name)`), which may be one of
  these: check them by hand.

A spec beside a file goes with it, renamed as it is. A folder, or a glob of folders, moves with
everything under it. For a folder, a `--to` that starts with `.` is a step from each folder
it matches.

`--apply` carries the move out: `git mv`, then every import of what moved is rewritten, those
written by package name or by alias included, and the folders it empties are removed. It
changes nothing when it refuses:

- the working tree has changes;
- a file would land on another;
- an import cannot be rewritten;
- some files import a module named only at runtime (`--force` to move anyway).

## Does this folder have a reason to exist? `sugomi orphans`

```sh
sugomi orphans                         # every folder
sugomi orphans 'src/**/shared/**'
sugomi orphans src/order --by-file
```

For each source it reports who imports it: files of its own module, files outside it, both,
or nobody. The results are grouped by folder. A folder that is all one kind gets a verdict:

- **only used from outside** its module: it belongs to its callers, so its boundary is drawn
  elsewhere;
- **only used from inside**: it could be private;
- **nobody**: dead, or reached only through a dynamic import.

A module is the deepest folder the `roots` of a conventions rule hold, else the layer of
`layers.order` that holds the file. Specs never get a row. A file's own spec never counts as an
importer. Another file's spec is counted apart (`specs-only`), and it withholds the "drawn
elsewhere" verdict when it sits in the same module.

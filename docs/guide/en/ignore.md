# Ignoring in code

For an export that is public API on purpose (used by whoever installs the package, loaded by name
by a plugin system), mark it in the code itself:

```js
// sugomi-ignore-next-line
export const register = () => {};

/**
 * Part of the public API.
 * @public
 */
export function createClient() {}

module.exports = {
  // sugomi-ignore-next-line: called by the scheduler
  hook() {},
};
```

- `// sugomi-ignore-next-line` (or `/* ... */`, with a reason after it, if you want) ignores the
  exports made on the next line: an `export` declaration, an `exports.x =`, a key of
  `module.exports = { ... }` or a static method.
- The `@public` tag in a JSDoc comment does the same for the export it documents.
- `/* sugomi-ignore-file */` anywhere in the file keeps it out of `unused-file` and
  `unused-export`.

An ignore comment that prevents no finding is `unused-ignore`, so they do not pile up: the export
is used again, the comment is not before an export, or the ignored file has nothing to hide. The
`@public` tag is documentation and is never reported.

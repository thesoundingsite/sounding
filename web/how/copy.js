// The page's copy: the catalog's how-* entries (web-rs/copy/i18n/en.ftl),
// generated into copy.en.js by the copy crate's emit bin. English only for
// now, like the rest of the served site; another language is another
// generated module chosen here.

import en from "./copy.en.js";

/**
 * The entry `id`, its { $name } placeholders filled from `args`. An id the
 * catalog lacks, or a placeholder with no argument, throws: a missing
 * string is a bug to see, not a blank to ship.
 */
export function t(id, args = {}) {
  const pattern = en[id];
  if (pattern === undefined) throw new Error(`no copy entry ${id}`);
  return pattern.replace(/\{ \$([a-z_]+) \}/g, (_, name) => {
    if (!(name in args)) throw new Error(`${id} needs ${name}`);
    return String(args[name]);
  });
}

/**
 * Sets the shell's catalog text: each element's [data-copy] id as its text,
 * [data-copy-aria] as its aria-label. The shell carries the English already
 * (pinned to the catalog by the copy crate's tests); this is where another
 * language would replace it.
 */
export function fillShell(root = document) {
  for (const node of root.querySelectorAll("[data-copy]")) node.textContent = t(node.dataset.copy);
  for (const node of root.querySelectorAll("[data-copy-aria]")) node.setAttribute("aria-label", t(node.dataset.copyAria));
}

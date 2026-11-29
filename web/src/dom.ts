/** Tiny DOM helpers shared by the UI modules. */

export type Child = Node | string | number | null | false | undefined;
export type Attrs = Record<string, string | number | boolean | ((e: Event) => void) | undefined>;

/** Creates an element. `onclick`-style attributes are event listeners; `false`/`undefined` are skipped. */
export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Attrs = {},
  ...children: Child[]
): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value === undefined || value === false) continue;
    if (typeof value === 'function') {
      node.addEventListener(key.replace(/^on/, ''), value);
    } else if (key === 'style') {
      // `style-src 'self'` forbids inline style *attributes*; the CSSOM is allowed.
      node.style.cssText = String(value);
    } else if (value === true) {
      node.setAttribute(key, '');
    } else {
      node.setAttribute(key, String(value));
    }
  }
  for (const c of children) {
    if (c === null || c === false || c === undefined) continue;
    node.append(typeof c === 'number' ? String(c) : c);
  }
  return node;
}

const SVG_NS = 'http://www.w3.org/2000/svg';

export function svg(
  tag: 'svg' | 'polygon' | 'circle' | 'rect' | 'line' | 'path',
  attrs: Record<string, string>,
  ...children: SVGElement[]
): SVGElement {
  const node = document.createElementNS(SVG_NS, tag);
  for (const [k, v] of Object.entries(attrs)) node.setAttribute(k, v);
  node.append(...children);
  return node;
}

export function byId<T extends HTMLElement>(id: string): T {
  const found = document.getElementById(id);
  if (!found) throw new Error(`missing element #${id}`);
  return found as T;
}

/** Replaces the children of `parent`, skipping `false`/`null`/`undefined` entries. */
export function put(parent: HTMLElement, ...children: Child[]): void {
  parent.replaceChildren(
    ...children
      .filter((c): c is Node | string | number => c !== null && c !== false && c !== undefined)
      .map((c) => (typeof c === 'number' ? String(c) : c)),
  );
}
